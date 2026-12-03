mod common;

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use chrono::{DateTime, Duration, Utc};
use common::{setup_user_token, test_config};
use kuutar::{app, domains::users::models::Role};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

async fn request(
    app: &Router,
    method: &str,
    uri: &str,
    auth: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(auth) = auth {
        builder = builder.header(header::AUTHORIZATION, auth);
    }
    let body = match body {
        Some(json) => {
            builder = builder.header(header::CONTENT_TYPE, "application/json");
            Body::from(json.to_string())
        }
        None => Body::empty(),
    };
    let response = app
        .clone()
        .oneshot(builder.body(body).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

fn reservation(resource_id: Uuid, start: DateTime<Utc>) -> Value {
    json!({
        "title": "Booking",
        "occurrences": [{
            "resource_id": resource_id,
            "start_time": start,
            "end_time": start + Duration::hours(1),
        }]
    })
}

async fn insert_resource(pool: &PgPool) -> Uuid {
    let collection: Uuid =
        sqlx::query_scalar("INSERT INTO collections (name) VALUES ($1) RETURNING id")
            .bind(format!("Windows {}", Uuid::new_v4()))
            .fetch_one(pool)
            .await
            .unwrap();
    sqlx::query_scalar("INSERT INTO resources (collection_id, name) VALUES ($1, $2) RETURNING id")
        .bind(collection)
        .bind(format!("Room {}", Uuid::new_v4()))
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn set_default(app: &Router, admin: &str, rule: Value) -> (StatusCode, Value) {
    request(
        app,
        "PUT",
        "/settings/booking",
        Some(admin),
        Some(json!({ "booking_window": rule })),
    )
    .await
}

#[sqlx::test]
async fn default_window_settings_are_public_and_admin_editable(pool: PgPool) {
    let (user, _, _) = setup_user_token(&pool, Role::User).await;
    let (admin, _, _) = setup_user_token(&pool, Role::Admin).await;
    let app = app(pool, test_config());

    // Starts with no limit, so nothing changes until an admin sets a window
    let (status, json) = request(&app, "GET", "/settings/booking", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["booking_window"], json!({ "type": "none" }));
    assert!(json["booking_window_state"]["reservable_before"].is_null());

    let rule = json!({ "type": "steps", "months": 2, "open_day": 1, "open_time": "09:00" });
    let (status, _) = set_default(&app, &user, rule.clone()).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, json) = set_default(&app, &admin, rule).await;
    assert_eq!(status, StatusCode::OK, "{json}");
    assert_eq!(json["booking_window"]["type"], "steps");
    assert_eq!(json["booking_window"]["open_time"], "09:00:00");
    assert!(json["booking_window_state"]["next_opens_at"].is_string());

    // Out-of-range numbers and `default` are refused
    for bad in [
        json!({ "type": "rolling", "days": 0 }),
        json!({ "type": "steps", "months": 2, "open_day": 31, "open_time": "09:00" }),
        json!({ "type": "default" }),
    ] {
        let (status, _) = set_default(&app, &admin, bad.clone()).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}");
    }
}

#[sqlx::test]
async fn users_book_only_inside_the_default_window(pool: PgPool) {
    let (user, _, _) = setup_user_token(&pool, Role::User).await;
    let (admin, _, _) = setup_user_token(&pool, Role::Admin).await;
    let room = insert_resource(&pool).await;
    let app = app(pool, test_config());
    set_default(&app, &admin, json!({ "type": "rolling", "days": 14 })).await;

    let soon = Utc::now() + Duration::days(3);
    let (status, json) = request(
        &app,
        "POST",
        "/reservations",
        Some(&user),
        Some(reservation(room, soon)),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{json}");

    let later = Utc::now() + Duration::days(20);
    let (status, json) = request(
        &app,
        "POST",
        "/reservations",
        Some(&user),
        Some(reservation(room, later)),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        json["error"]
            .as_str()
            .unwrap_or_default()
            .contains("voi tällä hetkellä varata vain"),
        "{json}"
    );

    // Admins are never limited
    let (status, json) = request(
        &app,
        "POST",
        "/reservations",
        Some(&admin),
        Some(reservation(room, later)),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{json}");

    // The resource reports where its window stands
    let (_, json) = request(&app, "GET", &format!("/resources/{room}"), None, None).await;
    assert_eq!(json["booking_window"], json!({ "type": "default" }));
    assert!(
        json["booking_window_state"]["reservable_before"].is_string(),
        "{json}"
    );
}

#[sqlx::test]
async fn a_resource_can_override_the_default(pool: PgPool) {
    let (user, _, _) = setup_user_token(&pool, Role::User).await;
    let (admin, _, _) = setup_user_token(&pool, Role::Admin).await;
    let open_room = insert_resource(&pool).await;
    let tight_room = insert_resource(&pool).await;
    let app = app(pool, test_config());
    set_default(&app, &admin, json!({ "type": "rolling", "days": 14 })).await;

    // No limit on one room, a shorter one on the other
    for (room, rule) in [
        (open_room, json!({ "type": "none" })),
        (tight_room, json!({ "type": "rolling", "days": 2 })),
    ] {
        let (status, json) = request(
            &app,
            "PATCH",
            &format!("/resources/{room}"),
            Some(&admin),
            Some(json!({ "booking_window": rule })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{json}");
        assert_eq!(json["booking_window"], rule);
    }

    let in_twenty_days = Utc::now() + Duration::days(20);
    let (status, json) = request(
        &app,
        "POST",
        "/reservations",
        Some(&user),
        Some(reservation(open_room, in_twenty_days)),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{json}");

    let in_five_days = Utc::now() + Duration::days(5);
    let (status, _) = request(
        &app,
        "POST",
        "/reservations",
        Some(&user),
        Some(reservation(tight_room, in_five_days)),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Back to the default: a partial update without `booking_window` keeps the override
    let (_, json) = request(
        &app,
        "PATCH",
        &format!("/resources/{tight_room}"),
        Some(&admin),
        Some(json!({ "name": "Renamed room" })),
    )
    .await;
    assert_eq!(
        json["booking_window"],
        json!({ "type": "rolling", "days": 2 })
    );
}

#[sqlx::test]
async fn a_stepped_window_tells_when_the_next_month_opens(pool: PgPool) {
    let (user, _, _) = setup_user_token(&pool, Role::User).await;
    let (admin, _, _) = setup_user_token(&pool, Role::Admin).await;
    let room = insert_resource(&pool).await;
    let app = app(pool, test_config());
    // One month, opening at the very start of each month: only the current month is open
    set_default(
        &app,
        &admin,
        json!({ "type": "steps", "months": 1, "open_day": 1, "open_time": "00:00" }),
    )
    .await;

    let next_month = Utc::now() + Duration::days(45);
    let (status, json) = request(
        &app,
        "POST",
        "/reservations",
        Some(&user),
        Some(reservation(room, next_month)),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        json["error"]
            .as_str()
            .unwrap_or_default()
            .contains("Seuraavat ajat avautuvat"),
        "{json}"
    );
}

#[sqlx::test]
async fn a_last_date_allows_the_whole_day(pool: PgPool) {
    let (user, _, _) = setup_user_token(&pool, Role::User).await;
    let (admin, _, _) = setup_user_token(&pool, Role::Admin).await;
    let room = insert_resource(&pool).await;
    let app = app(pool, test_config());

    let last_day = (Utc::now() + Duration::days(10)).date_naive();
    let (status, json) = request(
        &app,
        "PATCH",
        &format!("/resources/{room}"),
        Some(&admin),
        Some(json!({ "booking_window": { "type": "until", "date": last_day } })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    assert_eq!(json["booking_window"]["date"], last_day.to_string());

    // Noon on the last day (Helsinki is UTC+2 or +3, so 09:00 UTC is still that day)
    let on_last_day = last_day.and_hms_opt(9, 0, 0).unwrap().and_utc();
    let (status, json) = request(
        &app,
        "POST",
        "/reservations",
        Some(&user),
        Some(reservation(room, on_last_day)),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{json}");

    let (status, _) = request(
        &app,
        "POST",
        "/reservations",
        Some(&user),
        Some(reservation(room, on_last_day + Duration::days(1))),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}
