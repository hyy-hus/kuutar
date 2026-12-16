mod common;

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use chrono::{DateTime, Duration, Utc};
use common::{setup_user_token, test_config};
use kuutar::{app, domains::users::models::Role};
use serde_json::Value;
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

/// Status, content type and body text of a request
async fn request(
    app: &Router,
    method: &str,
    uri: &str,
    auth: Option<&str>,
) -> (StatusCode, String, String) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(auth) = auth {
        builder = builder.header(header::AUTHORIZATION, auth);
    }
    let response = app
        .clone()
        .oneshot(builder.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .map(|v| v.to_str().unwrap().to_string())
        .unwrap_or_default();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (
        status,
        content_type,
        String::from_utf8(bytes.to_vec()).unwrap(),
    )
}

async fn token(app: &Router, method: &str, path: &str, auth: &str) -> String {
    let (status, _, body) = request(app, method, path, Some(auth)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let json: Value = serde_json::from_str(&body).unwrap();
    json["token"].as_str().unwrap().to_string()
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
    title: &str,
    status: &str,
    resources: &[Uuid],
    bookings: &[(DateTime<Utc>, DateTime<Utc>)],
) -> Uuid {
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO reservations (user_id, title, status) \
         VALUES ($1, $2, $3::reservation_status) RETURNING id",
    )
    .bind(user_id)
    .bind(title)
    .bind(status)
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

/// The body with folded lines joined back
fn unfold(ics: &str) -> String {
    ics.replace("\r\n ", "")
}

#[sqlx::test]
async fn test_feed_lists_own_confirmed_and_pending_bookings(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let (auth, user_id, _) = setup_user_token(&pool, Role::User).await;
    let (_, other_id, _) = setup_user_token(&pool, Role::User).await;
    let room = resource(&pool, "Kokoushuone").await;
    let projector = resource(&pool, "Projektori").await;

    let now = Utc::now();
    let soon = (
        now + Duration::days(3),
        now + Duration::days(3) + Duration::hours(2),
    );
    let later = (
        now + Duration::days(10),
        now + Duration::days(10) + Duration::hours(2),
    );
    let long_ago = (
        now - Duration::days(200),
        now - Duration::days(200) + Duration::hours(2),
    );
    reservation(
        &pool,
        user_id,
        "Hallitus",
        "confirmed",
        &[room, projector],
        &[soon, later],
    )
    .await;
    reservation(&pool, user_id, "Sitsit", "pending", &[room], &[later]).await;
    reservation(&pool, user_id, "Peruttu", "cancelled", &[room], &[soon]).await;
    reservation(&pool, user_id, "Vanha", "confirmed", &[room], &[long_ago]).await;
    reservation(&pool, other_id, "Muiden", "confirmed", &[room], &[soon]).await;

    // The token is created once and kept
    let first = token(&app, "GET", "/calendar/feed", &auth).await;
    assert_eq!(token(&app, "GET", "/calendar/feed", &auth).await, first);

    let (status, content_type, body) =
        request(&app, "GET", &format!("/calendar/feeds/{first}.ics"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(content_type.starts_with("text/calendar"));
    let ics = unfold(&body);
    // Two Hallitus bookings (both resources in one event) and one pending Sitsit
    assert_eq!(ics.matches("BEGIN:VEVENT").count(), 3, "{ics}");
    assert_eq!(ics.matches("SUMMARY:Hallitus").count(), 2);
    assert!(ics.contains("LOCATION:Kokoushuone\\, Projektori"));
    assert!(ics.contains("SUMMARY:Sitsit (odottaa)"));
    assert!(ics.contains("STATUS:TENTATIVE"));
    for left_out in ["Peruttu", "Vanha", "Muiden"] {
        assert!(!ics.contains(left_out), "{left_out} is in the feed");
    }

    let fetched: Option<DateTime<Utc>> =
        sqlx::query_scalar("SELECT last_fetched_at FROM calendar_feeds WHERE user_id = $1")
            .bind(user_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(fetched.is_some());

    // Resetting ends the old link
    let second = token(&app, "POST", "/calendar/feed/reset", &auth).await;
    assert_ne!(second, first);
    let (status, _, _) = request(&app, "GET", &format!("/calendar/feeds/{first}.ics"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _, _) = request(&app, "GET", &format!("/calendar/feeds/{second}.ics"), None).await;
    assert_eq!(status, StatusCode::OK);

    // A deleted account's link stops working
    sqlx::query("UPDATE users SET deleted_at = now() WHERE id = $1")
        .bind(user_id)
        .execute(&pool)
        .await
        .unwrap();
    let (status, _, _) = request(&app, "GET", &format!("/calendar/feeds/{second}.ics"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn test_feed_needs_a_known_token_and_a_signed_in_owner(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let (status, _, _) = request(&app, "GET", "/calendar/feeds/nope.ics", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _, _) = request(&app, "GET", "/calendar/feed", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn test_reservation_download(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let (_, user_id, _) = setup_user_token(&pool, Role::User).await;
    let room = resource(&pool, "Juhlatila").await;
    let now = Utc::now();
    let weekly: Vec<_> = (1..=3)
        .map(|w| {
            let start = now + Duration::weeks(w);
            (start, start + Duration::hours(3))
        })
        .collect();
    let id = reservation(&pool, user_id, "Sitsit", "confirmed", &[room], &weekly).await;
    let cancelled = reservation(&pool, user_id, "Peruttu", "cancelled", &[room], &weekly).await;

    let (status, content_type, body) = request(
        &app,
        "GET",
        &format!("/reservations/{id}/calendar.ics"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(content_type.starts_with("text/calendar"));
    let ics = unfold(&body);
    assert_eq!(ics.matches("BEGIN:VEVENT").count(), 3);
    assert!(ics.contains("STATUS:CONFIRMED"));
    assert!(ics.contains("LOCATION:Juhlatila"));

    let (status, _, _) = request(
        &app,
        "GET",
        &format!("/reservations/{cancelled}/calendar.ics"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
