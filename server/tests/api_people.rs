mod common;

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use chrono::{DateTime, Duration, Utc};
use common::{setup_admin_token, setup_user_token, test_config};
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

async fn resource(pool: &PgPool, name: &str) -> Uuid {
    let collection_id: Uuid =
        sqlx::query_scalar("INSERT INTO collections (name) VALUES ($1) RETURNING id")
            .bind(format!("Collection {}", Uuid::new_v4()))
            .fetch_one(pool)
            .await
            .unwrap();
    sqlx::query_scalar("INSERT INTO resources (collection_id, name) VALUES ($1, $2) RETURNING id")
        .bind(collection_id)
        .bind(name)
        .fetch_one(pool)
        .await
        .unwrap()
}

/// A reservation of `user_id` with one booking per `(start, end)`, on every resource
async fn reservation(
    pool: &PgPool,
    user_id: Uuid,
    status: &str,
    source: &str,
    resources: &[Uuid],
    bookings: &[(DateTime<Utc>, DateTime<Utc>)],
) -> Uuid {
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO reservations (user_id, title, status, source) \
         VALUES ($1, 'Club night', $2::reservation_status, $3) RETURNING id",
    )
    .bind(user_id)
    .bind(status)
    .bind(source)
    .fetch_one(pool)
    .await
    .unwrap();
    for (start, end) in bookings {
        for resource_id in resources {
            sqlx::query(
                "INSERT INTO occurrences (reservation_id, resource_id, start_time, end_time) \
                 VALUES ($1, $2, $3, $4)",
            )
            .bind(id)
            .bind(resource_id)
            .bind(start)
            .bind(end)
            .execute(pool)
            .await
            .unwrap();
        }
    }
    id
}

async fn name(pool: &PgPool, user_id: Uuid, name: &str) {
    sqlx::query("UPDATE users SET name = $2, default_contact_phone = '040 123' WHERE id = $1")
        .bind(user_id)
        .bind(name)
        .execute(pool)
        .await
        .unwrap();
}

async fn hide(pool: &PgPool, resource_id: Uuid) {
    sqlx::query("UPDATE resources SET is_public = false WHERE id = $1")
        .bind(resource_id)
        .execute(pool)
        .await
        .unwrap();
}

fn names(people: &Value) -> Vec<&str> {
    people
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect()
}

#[sqlx::test]
async fn people_with_visible_bookings_are_found_by_name(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let admin = setup_admin_token(&pool).await;
    let (member, _, _) = setup_user_token(&pool, Role::User).await;
    let room = resource(&pool, "Room").await;
    let secret = resource(&pool, "Secret room").await;
    hide(&pool, secret).await;
    let now = Utc::now();
    let soon = (
        now + Duration::days(2),
        now + Duration::days(2) + Duration::hours(2),
    );
    let long_ago = (
        now - Duration::days(500),
        now - Duration::days(500) + Duration::hours(2),
    );

    let (_, maija, _) = setup_user_token(&pool, Role::User).await;
    name(&pool, maija, "Maija Meikäläinen").await;
    reservation(&pool, maija, "confirmed", "kuutar", &[room], &[soon]).await;
    // Only on a hidden resource, only pending, only long ago, or nothing: not found
    let (_, hidden, _) = setup_user_token(&pool, Role::User).await;
    name(&pool, hidden, "Maija Piilossa").await;
    reservation(&pool, hidden, "confirmed", "kuutar", &[secret], &[soon]).await;
    let (_, pending, _) = setup_user_token(&pool, Role::User).await;
    name(&pool, pending, "Maija Odottaa").await;
    reservation(&pool, pending, "pending", "kuutar", &[room], &[soon]).await;
    let (_, old, _) = setup_user_token(&pool, Role::User).await;
    name(&pool, old, "Maija Vanha").await;
    reservation(&pool, old, "confirmed", "kuutar", &[room], &[long_ago]).await;
    let (_, none, _) = setup_user_token(&pool, Role::User).await;
    name(&pool, none, "Maija Ei-varauksia").await;

    let (status, people) = request(&app, "GET", "/people?q=maija", Some(&member), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(names(&people), ["Maija Meikäläinen"]);
    // Names only: no email, phone or anything else
    assert_eq!(people[0].as_object().unwrap().len(), 2);
    assert_eq!(people[0]["id"], json!(maija));

    // Admins also find people whose bookings are on hidden resources
    let (_, people) = request(&app, "GET", "/people?q=maija", Some(&admin), None).await;
    assert_eq!(names(&people), ["Maija Meikäläinen", "Maija Piilossa"]);

    // LIKE wildcards are taken literally
    let (_, people) = request(&app, "GET", "/people?q=%25%25", Some(&member), None).await;
    assert_eq!(people, json!([]));
    let (status, _) = request(&app, "GET", "/people?q=m", Some(&member), None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = request(&app, "GET", "/people?q=maija", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // The person page needs a visible booking too
    let (status, person) = request(
        &app,
        "GET",
        &format!("/people/{maija}"),
        Some(&member),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(person, json!({ "id": maija, "name": "Maija Meikäläinen" }));
    for id in [hidden, pending, old, none, Uuid::new_v4()] {
        let (status, _) = request(&app, "GET", &format!("/people/{id}"), Some(&member), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let (status, _) = request(
            &app,
            "GET",
            &format!("/people/{id}/reservations"),
            Some(&member),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }
    let (status, _) = request(&app, "GET", &format!("/people/{maija}"), None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn a_persons_upcoming_visible_bookings_are_listed(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let (member, _, _) = setup_user_token(&pool, Role::User).await;
    let room = resource(&pool, "Room").await;
    let secret = resource(&pool, "Secret room").await;
    hide(&pool, secret).await;
    let (_, maija, _) = setup_user_token(&pool, Role::User).await;
    name(&pool, maija, "Maija Meikäläinen").await;
    let (_, other, _) = setup_user_token(&pool, Role::User).await;
    let now = Utc::now();
    let at = |days: i64| {
        (
            now + Duration::days(days),
            now + Duration::days(days) + Duration::hours(2),
        )
    };

    let later = reservation(&pool, maija, "confirmed", "kuutar", &[room], &[at(9)]).await;
    let sooner = reservation(&pool, maija, "confirmed", "kuutar", &[room], &[at(3)]).await;
    sqlx::query(
        "UPDATE reservations SET contact_person = 'Maija', contact_email = 'maija@example.test', \
         contact_phone = '040 123', admin_notes = 'Key', message_to_admins = 'Hi' WHERE id = $1",
    )
    .bind(sooner)
    .execute(&pool)
    .await
    .unwrap();
    reservation(&pool, maija, "confirmed", "kuutar", &[room], &[at(-3)]).await;
    reservation(&pool, maija, "pending", "kuutar", &[room], &[at(4)]).await;
    reservation(&pool, maija, "cancelled", "kuutar", &[room], &[at(5)]).await;
    reservation(&pool, maija, "confirmed", "kuutar", &[secret], &[at(6)]).await;
    reservation(&pool, other, "confirmed", "kuutar", &[room], &[at(7)]).await;

    let (status, list) = request(
        &app,
        "GET",
        &format!("/people/{maija}/reservations"),
        Some(&member),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let ids: Vec<&Value> = list.as_array().unwrap().iter().map(|r| &r["id"]).collect();
    assert_eq!(ids, [&json!(sooner), &json!(later)]);
    // Nothing that is not in the calendar: no email or contact details, no notes
    let first = &list[0];
    for field in [
        "user_email",
        "contact_person",
        "contact_email",
        "contact_phone",
        "admin_notes",
        "message_to_admins",
    ] {
        assert!(first[field].is_null(), "{field} leaked: {first}");
    }
    assert_eq!(first["user_name"], "Maija Meikäläinen");
}

#[sqlx::test]
async fn searching_is_rate_limited(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let (member, member_id, _) = setup_user_token(&pool, Role::User).await;
    sqlx::query(
        "INSERT INTO auth_attempts (action, key) \
         SELECT 'people_search', $1 FROM generate_series(1, 60)",
    )
    .bind(member_id.to_string())
    .execute(&pool)
    .await
    .unwrap();
    let (status, _) = request(&app, "GET", "/people?q=maija", Some(&member), None).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
}
