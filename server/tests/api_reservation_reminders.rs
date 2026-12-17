mod common;

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use chrono::{DateTime, Duration, TimeZone, Utc};
use common::{setup_admin_token, setup_user_token, test_config};
use kuutar::{app, domains::reservations::reminders::claim_due, domains::users::models::Role};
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

/// A resource with the given reminder setting
async fn resource(pool: &PgPool, reminders: &str) -> Uuid {
    let collection_id: Uuid =
        sqlx::query_scalar("INSERT INTO collections (name) VALUES ($1) RETURNING id")
            .bind(format!("Collection {}", Uuid::new_v4()))
            .fetch_one(pool)
            .await
            .unwrap();
    sqlx::query_scalar(
        "INSERT INTO resources (collection_id, name, reminders) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(collection_id)
    .bind(format!("Room {}", Uuid::new_v4()))
    .bind(reminders)
    .fetch_one(pool)
    .await
    .unwrap()
}

struct Booking<'a> {
    status: &'a str,
    source: &'a str,
    resources: &'a [Uuid],
    start: DateTime<Utc>,
    booked_at: DateTime<Utc>,
}

/// A reservation of `user_id` with one two-hour booking on each of its resources
async fn reservation(pool: &PgPool, user_id: Uuid, booking: Booking<'_>) -> Uuid {
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO reservations (user_id, title, status, source) \
         VALUES ($1, 'Club night', $2::reservation_status, $3) RETURNING id",
    )
    .bind(user_id)
    .bind(booking.status)
    .bind(booking.source)
    .fetch_one(pool)
    .await
    .unwrap();
    for resource_id in booking.resources {
        sqlx::query(
            "INSERT INTO occurrences (reservation_id, resource_id, start_time, end_time, created_at) \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(id)
        .bind(resource_id)
        .bind(booking.start)
        .bind(booking.start + Duration::hours(2))
        .bind(booking.booked_at)
        .execute(pool)
        .await
        .unwrap();
    }
    id
}

async fn set_global(pool: &PgPool, enabled: bool) {
    sqlx::query("UPDATE booking_settings SET reminders_enabled = $1")
        .bind(enabled)
        .execute(pool)
        .await
        .unwrap();
}

/// 2026-12-14 12:00 Helsinki time (UTC+2), after the day's send time
fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 14, 10, 0, 0).unwrap()
}

/// A confirmed Kuutar booking on `resources` tomorrow at 18:00 Helsinki time, made a week ago
fn usual(resources: &[Uuid]) -> Booking<'_> {
    Booking {
        status: "confirmed",
        source: "kuutar",
        resources,
        start: Utc.with_ymd_and_hms(2026, 12, 15, 16, 0, 0).unwrap(),
        booked_at: now() - Duration::days(7),
    }
}

async fn reminded(pool: &PgPool) -> Vec<Uuid> {
    reminded_at(pool, now()).await
}

async fn reminded_at(pool: &PgPool, at: DateTime<Utc>) -> Vec<Uuid> {
    let mut ids: Vec<Uuid> = claim_due(pool, at)
        .await
        .unwrap()
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    ids.sort();
    ids
}

#[sqlx::test]
async fn the_global_switch_decides_for_default_resources(pool: PgPool) {
    let (_, user_id, _) = setup_user_token(&pool, Role::User).await;
    let room = resource(&pool, "default").await;
    let id = reservation(&pool, user_id, usual(&[room])).await;

    // Off by default
    assert!(reminded(&pool).await.is_empty());

    set_global(&pool, true).await;
    assert_eq!(reminded(&pool).await, vec![id]);
    // Never twice
    assert!(reminded(&pool).await.is_empty());
}

#[sqlx::test]
async fn reminders_go_out_from_nine_including_bookings_made_before_then(pool: PgPool) {
    let (_, user_id, _) = setup_user_token(&pool, Role::User).await;
    let room = resource(&pool, "on").await;
    // Booked at 08:30 Helsinki time today, before the reminders went out
    let early = reservation(
        &pool,
        user_id,
        Booking {
            booked_at: Utc.with_ymd_and_hms(2026, 12, 14, 6, 30, 0).unwrap(),
            ..usual(&[room])
        },
    )
    .await;

    // 08:59 Helsinki time: not yet
    let before_nine = Utc.with_ymd_and_hms(2026, 12, 14, 6, 59, 0).unwrap();
    assert!(reminded_at(&pool, before_nine).await.is_empty());
    // 09:00: sent; a server that starts later the same day finds nothing left to send
    let nine = Utc.with_ymd_and_hms(2026, 12, 14, 7, 0, 0).unwrap();
    assert_eq!(reminded_at(&pool, nine).await, vec![early]);
    assert!(reminded(&pool).await.is_empty());
}

#[sqlx::test]
async fn a_resource_overrides_the_global_switch(pool: PgPool) {
    let (_, user_id, _) = setup_user_token(&pool, Role::User).await;
    let on = resource(&pool, "on").await;
    let off = resource(&pool, "off").await;
    let on_booking = reservation(&pool, user_id, usual(&[on])).await;
    reservation(&pool, user_id, usual(&[off])).await;

    // Globally off: only the resource that says on
    assert_eq!(reminded(&pool).await, vec![on_booking]);

    // Globally on: still not the resource that says off
    set_global(&pool, true).await;
    assert!(reminded(&pool).await.is_empty());
}

#[sqlx::test]
async fn one_reminder_per_booking_when_any_resource_has_them_on(pool: PgPool) {
    let (_, user_id, _) = setup_user_token(&pool, Role::User).await;
    let on = resource(&pool, "on").await;
    let off = resource(&pool, "off").await;
    let id = reservation(&pool, user_id, usual(&[on, off])).await;

    assert_eq!(reminded(&pool).await, vec![id]);
}

#[sqlx::test]
async fn only_confirmed_kuutar_bookings_in_the_window_are_reminded(pool: PgPool) {
    let (_, user_id, _) = setup_user_token(&pool, Role::User).await;
    let (_, deleted_user, _) = setup_user_token(&pool, Role::User).await;
    sqlx::query("UPDATE users SET deleted_at = now() WHERE id = $1")
        .bind(deleted_user)
        .execute(&pool)
        .await
        .unwrap();
    let room = resource(&pool, "on").await;
    let rooms = [room];

    let due = reservation(&pool, user_id, usual(&rooms)).await;
    for booking in [
        Booking {
            status: "pending",
            ..usual(&rooms)
        },
        Booking {
            status: "cancelled",
            ..usual(&rooms)
        },
        Booking {
            source: "outlook",
            ..usual(&rooms)
        },
        // The day after tomorrow: tomorrow's turn
        Booking {
            start: Utc.with_ymd_and_hms(2026, 12, 16, 16, 0, 0).unwrap(),
            ..usual(&rooms)
        },
        // Later today: was yesterday's turn
        Booking {
            start: now() + Duration::hours(3),
            ..usual(&rooms)
        },
        // Booked after this morning's reminders went out: the booker knows
        Booking {
            booked_at: now() - Duration::hours(1),
            ..usual(&rooms)
        },
    ] {
        reservation(&pool, user_id, booking).await;
    }
    reservation(&pool, deleted_user, usual(&rooms)).await;

    assert_eq!(reminded(&pool).await, vec![due]);
}

#[sqlx::test]
async fn admins_switch_reminders_globally_and_per_resource(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let admin = setup_admin_token(&pool).await;
    let (user, _, _) = setup_user_token(&pool, Role::User).await;

    let (status, body) = request(&app, "GET", "/settings/booking", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["reminders_enabled"], false);

    let on = json!({ "reminders_enabled": true });
    let (status, _) = request(
        &app,
        "PUT",
        "/settings/booking",
        Some(&user),
        Some(on.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // Saving only the switch keeps the booking window
    let (_, before) = request(&app, "GET", "/settings/booking", None, None).await;
    let (status, body) = request(&app, "PUT", "/settings/booking", Some(&admin), Some(on)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["reminders_enabled"], true);
    assert_eq!(body["booking_window"], before["booking_window"]);

    let room = resource(&pool, "default").await;
    let (status, body) = request(
        &app,
        "PATCH",
        &format!("/resources/{room}"),
        Some(&admin),
        Some(json!({ "reminders": "off" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["reminders"], "off");

    let (_, body) = request(
        &app,
        "GET",
        &format!("/resources/{room}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(body["reminders"], "off");

    let (status, _) = request(
        &app,
        "PATCH",
        &format!("/resources/{room}"),
        Some(&admin),
        Some(json!({ "reminders": "sometimes" })),
    )
    .await;
    assert!(status.is_client_error());
}

#[sqlx::test]
async fn bookers_who_turned_reminders_off_get_none(pool: PgPool) {
    let (_, user_id, _) = setup_user_token(&pool, Role::User).await;
    let room = resource(&pool, "on").await;
    reservation(&pool, user_id, usual(&[room])).await;
    sqlx::query("UPDATE users SET email_reminders = false WHERE id = $1")
        .bind(user_id)
        .execute(&pool)
        .await
        .unwrap();
    assert!(reminded(&pool).await.is_empty());
}
