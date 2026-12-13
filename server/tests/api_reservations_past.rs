mod common;

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use chrono::{DateTime, Duration, Utc};
use common::{setup_user_token, test_config};
use kuutar::{
    app,
    domains::{feedback::reservation::scheduler::create_requests, users::models::Role},
};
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

async fn enable(pool: &PgPool, started_at: DateTime<Utc>) {
    sqlx::query(
        "UPDATE feedback_settings SET reservation_feedback_enabled = true, \
         reservation_feedback_started_at = $1",
    )
    .bind(started_at)
    .execute(pool)
    .await
    .unwrap();
}

async fn request_id(pool: &PgPool, reservation_id: Uuid, start: DateTime<Utc>) -> Uuid {
    sqlx::query_scalar(
        "SELECT id FROM reservation_feedback WHERE reservation_id = $1 AND start_time = $2",
    )
    .bind(reservation_id)
    .bind(start)
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test]
async fn past_bookings_are_listed_per_booking_with_their_feedback(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let (user, user_id, _) = setup_user_token(&pool, Role::User).await;
    let (_, other_id, _) = setup_user_token(&pool, Role::User).await;
    let room = resource(&pool, "Room").await;
    let sauna = resource(&pool, "Sauna").await;
    let now = Utc::now();
    let hours = |h: i64| now + Duration::hours(h);

    // A weekly series on two resources: three past bookings, one upcoming
    let series = reservation(
        &pool,
        user_id,
        "confirmed",
        "kuutar",
        &[room, sauna],
        &[
            (hours(-24 * 21), hours(-24 * 21 + 2)),
            (hours(-24 * 14), hours(-24 * 14 + 2)),
            (hours(-24 * 7), hours(-24 * 7 + 2)),
            (hours(24 * 7), hours(24 * 7 + 2)),
        ],
    )
    .await;
    // Ongoing, cancelled, someone else's: not listed
    reservation(
        &pool,
        user_id,
        "confirmed",
        "kuutar",
        &[room],
        &[(hours(-1), hours(1))],
    )
    .await;
    reservation(
        &pool,
        user_id,
        "cancelled",
        "kuutar",
        &[room],
        &[(hours(-5), hours(-4))],
    )
    .await;
    reservation(
        &pool,
        other_id,
        "confirmed",
        "kuutar",
        &[sauna],
        &[(hours(-5), hours(-4))],
    )
    .await;

    // Feedback was switched on two weeks ago: the oldest booking was never asked about
    let launched = hours(-24 * 15);
    enable(&pool, launched).await;
    for at in [hours(-24 * 14 + 3), hours(-24 * 7 + 3)] {
        create_requests(&pool, at, launched).await.unwrap();
    }
    let older = request_id(&pool, series, hours(-24 * 14)).await;
    let newest = request_id(&pool, series, hours(-24 * 7)).await;
    let (status, _) = request(
        &app,
        "POST",
        &format!("/feedback/reservation-requests/{older}"),
        Some(&user),
        Some(json!({ "rating": 4, "attendee_count": 9, "had_damage": true, "damage_description": "Mug" })),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    sqlx::query(
        "UPDATE reservation_feedback SET admin_notes = 'Billed', handled_at = now() WHERE id = $1",
    )
    .bind(older)
    .execute(&pool)
    .await
    .unwrap();

    let (status, page) = request(&app, "GET", "/reservations/me/past", Some(&user), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(page["total"], 3);
    let items = page["items"].as_array().unwrap();
    assert_eq!(items.len(), 3);
    // Newest first, one row per booking with both resources
    assert_eq!(items[0]["feedback"]["id"], json!(newest));
    assert_eq!(items[0]["feedback"]["state"], "open");
    assert_eq!(items[0]["resources"].as_array().unwrap().len(), 2);
    assert_eq!(items[1]["feedback"]["state"], "answered");
    assert_eq!(items[1]["feedback"]["rating"], 4);
    assert_eq!(items[2]["feedback"], Value::Null);

    // Paging
    let (_, page) = request(
        &app,
        "GET",
        "/reservations/me/past?limit=2&offset=2",
        Some(&user),
        None,
    )
    .await;
    assert_eq!(page["total"], 3);
    assert_eq!(page["items"].as_array().unwrap().len(), 1);

    // The owner sees their own answer, but nothing staff noted about it
    let (_, own) = request(
        &app,
        "GET",
        &format!("/feedback/reservation-requests/{older}"),
        Some(&user),
        None,
    )
    .await;
    assert_eq!(own["answer"]["rating"], 4);
    assert_eq!(own["answer"]["damage_description"], "Mug");
    assert_eq!(own["answer"]["attendee_count"], 9);
    let text = own.to_string();
    assert!(
        !text.contains("Billed") && !text.contains("handled"),
        "{text}"
    );
    let (_, open) = request(
        &app,
        "GET",
        &format!("/feedback/reservation-requests/{newest}"),
        Some(&user),
        None,
    )
    .await;
    assert_eq!(open["answer"], Value::Null);
}

#[sqlx::test]
async fn old_and_dismissed_requests_can_still_be_answered(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let (user, user_id, _) = setup_user_token(&pool, Role::User).await;
    let room = resource(&pool, "Room").await;
    let now = Utc::now();
    let start = now - Duration::days(40);
    let id = reservation(
        &pool,
        user_id,
        "confirmed",
        "kuutar",
        &[room],
        &[(start, start + Duration::hours(2))],
    )
    .await;
    enable(&pool, start - Duration::days(1)).await;
    create_requests(&pool, start + Duration::hours(3), start - Duration::days(1))
        .await
        .unwrap();
    let request_id = request_id(&pool, id, start).await;
    sqlx::query("UPDATE reservation_feedback SET dismissed_at = now() WHERE id = $1")
        .bind(request_id)
        .execute(&pool)
        .await
        .unwrap();

    // Gone from the home page, but answerable from the past bookings
    let (_, pending) = request(
        &app,
        "GET",
        "/feedback/reservation-requests",
        Some(&user),
        None,
    )
    .await;
    assert_eq!(pending, json!([]));
    let (_, page) = request(&app, "GET", "/reservations/me/past", Some(&user), None).await;
    assert_eq!(page["items"][0]["feedback"]["state"], "dismissed");
    let (status, _) = request(
        &app,
        "POST",
        &format!("/feedback/reservation-requests/{request_id}"),
        Some(&user),
        Some(json!({ "rating": 3 })),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, page) = request(&app, "GET", "/reservations/me/past", Some(&user), None).await;
    assert_eq!(page["items"][0]["feedback"]["state"], "answered");
}

#[sqlx::test]
async fn guests_have_no_past_bookings(pool: PgPool) {
    let app = app(pool, test_config());
    let (status, _) = request(&app, "GET", "/reservations/me/past", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}
