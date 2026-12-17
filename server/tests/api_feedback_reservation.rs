mod common;

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use chrono::{DateTime, Duration, TimeZone, Utc};
use common::{setup_admin_token, setup_user_token, test_config};
use kuutar::{
    app,
    domains::{
        auth::jwt,
        feedback::reservation::scheduler::{claim_due_emails, create_requests, run_cycle},
        users::models::Role,
    },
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

async fn request_count(pool: &PgPool, reservation_id: Uuid) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM reservation_feedback WHERE reservation_id = $1")
        .bind(reservation_id)
        .fetch_one(pool)
        .await
        .unwrap()
}

/// 2026-12-14 at `hour`:`minute` Helsinki time (UTC+2 in winter)
fn helsinki(day: u32, hour: u32, minute: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, day, hour, minute, 0)
        .unwrap()
        - Duration::hours(2)
}

#[sqlx::test]
async fn requests_are_made_for_ended_kuutar_bookings_only(pool: PgPool) {
    let (_, user_id, _) = setup_user_token(&pool, Role::User).await;
    let room = resource(&pool, "Room").await;
    let sauna = resource(&pool, "Sauna").await;
    let now = helsinki(14, 12, 0);
    let ended = (now - Duration::hours(5), now - Duration::hours(2));

    let two_rooms = reservation(
        &pool,
        user_id,
        "confirmed",
        "kuutar",
        &[room, sauna],
        &[ended],
    )
    .await;
    let ongoing = reservation(
        &pool,
        user_id,
        "confirmed",
        "kuutar",
        &[room],
        &[(now - Duration::hours(1), now + Duration::hours(1))],
    )
    .await;
    let cancelled = reservation(&pool, user_id, "cancelled", "kuutar", &[room], &[ended]).await;
    let outlook = reservation(&pool, user_id, "confirmed", "outlook", &[room], &[ended]).await;
    let before_launch = reservation(
        &pool,
        user_id,
        "confirmed",
        "kuutar",
        &[room],
        &[(now - Duration::hours(30), now - Duration::hours(28))],
    )
    .await;

    let launched = now - Duration::hours(24);
    assert_eq!(create_requests(&pool, now, launched).await.unwrap(), 1);
    assert_eq!(
        request_count(&pool, two_rooms).await,
        1,
        "one per booking, not per resource"
    );
    for skipped in [ongoing, cancelled, outlook, before_launch] {
        assert_eq!(request_count(&pool, skipped).await, 0);
    }
    // Running again makes nothing new
    assert_eq!(create_requests(&pool, now, launched).await.unwrap(), 0);
    // Once the ongoing booking ends it gets its request
    let later = now + Duration::hours(2);
    assert_eq!(create_requests(&pool, later, launched).await.unwrap(), 1);
    assert_eq!(request_count(&pool, ongoing).await, 1);
}

#[sqlx::test]
async fn emails_go_out_the_next_morning_once_per_series(pool: PgPool) {
    let (_, user_id, _) = setup_user_token(&pool, Role::User).await;
    let room = resource(&pool, "Room").await;
    let launched = helsinki(1, 0, 0);
    // A weekly series: last Sunday and yesterday (Sunday 13th)
    let series = reservation(
        &pool,
        user_id,
        "confirmed",
        "kuutar",
        &[room],
        &[
            (helsinki(13, 18, 0), helsinki(13, 21, 0)),
            (helsinki(20, 18, 0), helsinki(20, 21, 0)),
        ],
    )
    .await;
    // Ended this morning: emailed tomorrow, not today
    let this_morning = reservation(
        &pool,
        user_id,
        "confirmed",
        "kuutar",
        &[room],
        &[(helsinki(14, 6, 0), helsinki(14, 8, 0))],
    )
    .await;
    create_requests(&pool, helsinki(14, 8, 30), launched)
        .await
        .unwrap();

    // Not before nine
    assert!(
        claim_due_emails(&pool, helsinki(14, 8, 59))
            .await
            .unwrap()
            .is_empty()
    );
    let due = claim_due_emails(&pool, helsinki(14, 9, 0)).await.unwrap();
    assert_eq!(due.len(), 1);
    let emailed: Uuid =
        sqlx::query_scalar("SELECT reservation_id FROM reservation_feedback WHERE id = $1")
            .bind(due[0])
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(emailed, series);
    // Claimed: a restart in the same morning sends nothing again
    assert!(
        claim_due_emails(&pool, helsinki(14, 9, 10))
            .await
            .unwrap()
            .is_empty()
    );

    // Next morning the booking from yesterday morning goes out
    let due = claim_due_emails(&pool, helsinki(15, 9, 0)).await.unwrap();
    assert_eq!(due.len(), 1);
    let emailed: Uuid =
        sqlx::query_scalar("SELECT reservation_id FROM reservation_feedback WHERE id = $1")
            .bind(due[0])
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(emailed, this_morning);

    // The series' next booking gets a request, but no email within 30 days of the last one
    create_requests(&pool, helsinki(20, 22, 0), launched)
        .await
        .unwrap();
    assert_eq!(request_count(&pool, series).await, 2);
    assert!(
        claim_due_emails(&pool, helsinki(21, 9, 0))
            .await
            .unwrap()
            .is_empty()
    );
}

#[sqlx::test]
async fn late_requests_are_not_emailed_after_downtime(pool: PgPool) {
    let (_, user_id, _) = setup_user_token(&pool, Role::User).await;
    let room = resource(&pool, "Room").await;
    let booking = (helsinki(10, 18, 0), helsinki(10, 20, 0));
    reservation(&pool, user_id, "confirmed", "kuutar", &[room], &[booking]).await;
    create_requests(&pool, helsinki(10, 21, 0), helsinki(1, 0, 0))
        .await
        .unwrap();
    // Down until four days later: too late for an email
    assert!(
        claim_due_emails(&pool, helsinki(14, 9, 0))
            .await
            .unwrap()
            .is_empty()
    );
}

#[sqlx::test]
async fn the_cycle_does_nothing_while_switched_off(pool: PgPool) {
    let (_, user_id, _) = setup_user_token(&pool, Role::User).await;
    let room = resource(&pool, "Room").await;
    let now = Utc::now();
    let id = reservation(
        &pool,
        user_id,
        "confirmed",
        "kuutar",
        &[room],
        &[(now - Duration::hours(3), now - Duration::hours(1))],
    )
    .await;
    let config = test_config();
    run_cycle(&pool, &config, now).await.unwrap();
    assert_eq!(request_count(&pool, id).await, 0);

    enable(&pool, now - Duration::hours(2)).await;
    let report = run_cycle(&pool, &config, now).await.unwrap().unwrap();
    assert_eq!(report.created, 1);
    // No SMTP in tests, so nothing is claimed for email
    assert_eq!(report.emailed, 0);
    let emailed: Option<DateTime<Utc>> =
        sqlx::query_scalar("SELECT emailed_at FROM reservation_feedback WHERE reservation_id = $1")
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(emailed, None);
}

/// Makes `user_id` a request for a booking on `resources` that ended an hour ago; returns its id
async fn ended_booking_request(pool: &PgPool, user_id: Uuid, resources: &[Uuid]) -> Uuid {
    let now = Utc::now();
    let reservation_id = reservation(
        pool,
        user_id,
        "confirmed",
        "kuutar",
        resources,
        &[(now - Duration::hours(3), now - Duration::hours(1))],
    )
    .await;
    create_requests(pool, now, now - Duration::days(1))
        .await
        .unwrap();
    sqlx::query_scalar("SELECT id FROM reservation_feedback WHERE reservation_id = $1")
        .bind(reservation_id)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test]
async fn owners_answer_and_dismiss_their_requests(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let (user, user_id, _) = setup_user_token(&pool, Role::User).await;
    let (other, _, _) = setup_user_token(&pool, Role::User).await;
    let room = resource(&pool, "Room").await;
    let sauna = resource(&pool, "Sauna").await;
    let id = ended_booking_request(&pool, user_id, &[room, sauna]).await;
    let dismissed = ended_booking_request(&pool, user_id, &[room]).await;

    // Off: nothing on the front page
    let (status, body) = request(
        &app,
        "GET",
        "/feedback/reservation-requests",
        Some(&user),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!([]));

    enable(&pool, Utc::now() - Duration::days(1)).await;
    let (_, body) = request(
        &app,
        "GET",
        "/feedback/reservation-requests",
        Some(&user),
        None,
    )
    .await;
    assert_eq!(body.as_array().unwrap().len(), 2);
    let first = body
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == json!(id))
        .unwrap();
    assert_eq!(first["title"], "Club night");
    assert_eq!(first["resources"].as_array().unwrap().len(), 2);

    // Someone else's request does not exist for them
    let uri = format!("/feedback/reservation-requests/{id}");
    let (status, _) = request(&app, "GET", &uri, Some(&other), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let answer = json!({
        "rating": 2,
        "attendee_count": 25,
        "had_issues": true,
        "issue_description": "The projector did not turn on",
        "issue_resource_ids": [room, Uuid::new_v4()],
        "had_damage": false,
        "damage_description": "ignored",
        "comments": "  ",
    });
    let (status, _) = request(&app, "POST", &uri, Some(&other), Some(answer.clone())).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _) = request(
        &app,
        "POST",
        &uri,
        Some(&user),
        Some(json!({ "rating": 9 })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, _) = request(&app, "POST", &uri, Some(&user), Some(answer.clone())).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = request(&app, "POST", &uri, Some(&user), Some(answer)).await;
    assert_eq!(status, StatusCode::CONFLICT);

    let (status, body) = request(&app, "GET", &uri, Some(&user), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["answered"], true);

    let (status, _) = request(
        &app,
        "POST",
        &format!("/feedback/reservation-requests/{dismissed}/dismiss"),
        Some(&user),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, body) = request(
        &app,
        "GET",
        "/feedback/reservation-requests",
        Some(&user),
        None,
    )
    .await;
    assert_eq!(body, json!([]));

    // What was kept: details only where the answer was yes, and only the booking's resources
    let row: (Option<String>, Vec<Uuid>, Option<String>, Option<String>) = sqlx::query_as(
        "SELECT issue_description, issue_resource_ids, damage_description, comments \
         FROM reservation_feedback WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        row,
        (
            Some("The projector did not turn on".into()),
            vec![room],
            None,
            None
        )
    );

    // A dismissed request can still be answered from the email
    let (status, _) = request(
        &app,
        "POST",
        &format!("/feedback/reservation-requests/{dismissed}"),
        Some(&user),
        Some(json!({ "rating": 5 })),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
}

#[sqlx::test]
async fn admins_acting_as_the_owner_cannot_answer(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let (_, user_id, _) = setup_user_token(&pool, Role::User).await;
    let room = resource(&pool, "Room").await;
    let id = ended_booking_request(&pool, user_id, &[room]).await;
    enable(&pool, Utc::now() - Duration::days(1)).await;

    let token = jwt::encode_jwt_for_session(
        user_id,
        Role::User,
        Some(Uuid::new_v4()),
        Some(Uuid::new_v4()),
        &test_config().jwt_secret,
        900,
    )
    .unwrap();
    let as_user = format!("Bearer {token}");
    let (_, body) = request(
        &app,
        "GET",
        "/feedback/reservation-requests",
        Some(&as_user),
        None,
    )
    .await;
    assert_eq!(body, json!([]));
    let (status, _) = request(
        &app,
        "POST",
        &format!("/feedback/reservation-requests/{id}"),
        Some(&as_user),
        Some(json!({ "rating": 3 })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn moderators_see_feedback_on_their_resources_only(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let admin = setup_admin_token(&pool).await;
    let (user, user_id, _) = setup_user_token(&pool, Role::User).await;
    let (moderator, moderator_id, _) = setup_user_token(&pool, Role::User).await;
    let room = resource(&pool, "Room").await;
    let sauna = resource(&pool, "Sauna").await;
    sqlx::query("INSERT INTO moderators (resource_id, user_id) VALUES ($1, $2)")
        .bind(room)
        .bind(moderator_id)
        .execute(&pool)
        .await
        .unwrap();
    let in_room = ended_booking_request(&pool, user_id, &[room]).await;
    let in_sauna = ended_booking_request(&pool, user_id, &[sauna]).await;
    enable(&pool, Utc::now() - Duration::days(1)).await;
    for (id, body) in [
        (
            in_room,
            json!({ "rating": 2, "had_damage": true, "damage_description": "Chair broke" }),
        ),
        (in_sauna, json!({ "rating": 4, "attendee_count": 8 })),
    ] {
        let (status, _) = request(
            &app,
            "POST",
            &format!("/feedback/reservation-requests/{id}"),
            Some(&user),
            Some(body),
        )
        .await;
        assert_eq!(status, StatusCode::NO_CONTENT);
    }

    // A plain user is no staff
    let (status, _) = request(&app, "GET", "/feedback/reservations", Some(&user), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (_, page) = request(&app, "GET", "/feedback/reservations", Some(&admin), None).await;
    assert_eq!(page["total"], 2);
    let (_, page) = request(
        &app,
        "GET",
        "/feedback/reservations?problems_only=true",
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(page["total"], 1);

    let (_, page) = request(
        &app,
        "GET",
        "/feedback/reservations",
        Some(&moderator),
        None,
    )
    .await;
    assert_eq!(page["total"], 1);
    assert_eq!(page["items"][0]["id"], json!(in_room));
    assert_eq!(page["items"][0]["damage_description"], "Chair broke");

    let (_, counts) = request(&app, "GET", "/feedback/counts", Some(&moderator), None).await;
    assert_eq!(counts["reservation_feedback_open"], 1);
    assert_eq!(counts["bug_reports_open"], 0);
    let (_, counts) = request(&app, "GET", "/feedback/counts", Some(&admin), None).await;
    assert_eq!(
        counts["reservation_feedback_open"], 1,
        "the sauna answer has nothing to read"
    );

    // Out of scope looks like it does not exist
    let sauna_uri = format!("/feedback/reservations/{in_sauna}");
    let (status, _) = request(&app, "GET", &sauna_uri, Some(&moderator), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = request(
        &app,
        "PATCH",
        &sauna_uri,
        Some(&moderator),
        Some(json!({ "handled": true })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, body) = request(
        &app,
        "PATCH",
        &format!("/feedback/reservations/{in_room}"),
        Some(&moderator),
        Some(json!({ "handled": true, "admin_notes": "Chair replaced" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(body["handled_at"].is_string());
    assert_eq!(body["admin_notes"], "Chair replaced");
    let (_, counts) = request(&app, "GET", "/feedback/counts", Some(&moderator), None).await;
    assert_eq!(counts["reservation_feedback_open"], 0);

    let (status, summary) = request(
        &app,
        "GET",
        "/feedback/reservations/summary",
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let sauna_row = summary
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "Sauna")
        .unwrap();
    assert_eq!(sauna_row["answers"], 1);
    assert_eq!(sauna_row["average_rating"], 4.0);
    assert_eq!(sauna_row["average_attendees"], 8.0);
    let (_, summary) = request(
        &app,
        "GET",
        "/feedback/reservations/summary",
        Some(&moderator),
        None,
    )
    .await;
    assert_eq!(summary.as_array().unwrap().len(), 1);
    assert_eq!(summary[0]["problems"], 1);
}

#[sqlx::test]
async fn switching_on_and_off_is_admin_only(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let admin = setup_admin_token(&pool).await;
    let (user, _, _) = setup_user_token(&pool, Role::User).await;
    let (status, _) = request(
        &app,
        "PUT",
        "/feedback/settings",
        Some(&user),
        Some(json!({ "reservation_feedback_enabled": true })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, settings) = request(
        &app,
        "PUT",
        "/feedback/settings",
        Some(&admin),
        Some(json!({ "reservation_feedback_enabled": true })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(settings["reservation_feedback_enabled"], true);
    assert!(settings["reservation_feedback_started_at"].is_string());
    // The survey settings were left as they were
    assert_eq!(settings["survey_enabled"], false);
    assert_eq!(settings["survey_spread_days"], 30);

    let (_, settings) = request(
        &app,
        "PUT",
        "/feedback/settings",
        Some(&admin),
        Some(json!({ "reservation_feedback_enabled": false })),
    )
    .await;
    assert_eq!(settings["reservation_feedback_started_at"], Value::Null);
}

#[sqlx::test]
async fn no_email_when_feedback_requests_are_turned_off(pool: PgPool) {
    let (_, user_id, _) = setup_user_token(&pool, Role::User).await;
    let room = resource(&pool, "Room").await;
    let booking = reservation(
        &pool,
        user_id,
        "confirmed",
        "kuutar",
        &[room],
        &[(helsinki(13, 18, 0), helsinki(13, 21, 0))],
    )
    .await;
    sqlx::query("UPDATE users SET email_feedback_requests = false WHERE id = $1")
        .bind(user_id)
        .execute(&pool)
        .await
        .unwrap();
    create_requests(&pool, helsinki(14, 8, 30), helsinki(1, 0, 0))
        .await
        .unwrap();

    // The request is there to answer in the app, but it is not emailed
    assert_eq!(request_count(&pool, booking).await, 1);
    assert!(
        claim_due_emails(&pool, helsinki(14, 9, 0))
            .await
            .unwrap()
            .is_empty()
    );
}
