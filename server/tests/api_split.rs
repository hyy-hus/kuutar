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

async fn create_resource(pool: &PgPool, blocks_only: bool) -> Uuid {
    let collection_id = sqlx::query_scalar!(
        "INSERT INTO collections (name) VALUES ($1) RETURNING id",
        format!("Collection {}", Uuid::new_v4())
    )
    .fetch_one(pool)
    .await
    .unwrap();

    sqlx::query_scalar!(
        "INSERT INTO resources (collection_id, name, blocks_only, allow_recurring) VALUES ($1, $2, $3, TRUE) RETURNING id",
        collection_id,
        format!("Resource {}", Uuid::new_v4()),
        blocks_only
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn request(
    app: &Router,
    method: &str,
    uri: &str,
    auth: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::AUTHORIZATION, auth);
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

/// Three weekly occurrences on `resource_id` starting tomorrow
fn weekly_occurrences(resource_id: Uuid) -> (Vec<Value>, DateTime<Utc>) {
    let first = Utc::now() + Duration::days(1);
    let occurrences = (0..3)
        .map(|week| {
            let start = first + Duration::weeks(week);
            json!({
                "resource_id": resource_id,
                "start_time": start,
                "end_time": start + Duration::hours(1)
            })
        })
        .collect();
    (occurrences, first)
}

fn occurrence_id(parent: &Value, index: usize) -> Value {
    parent["occurrences"][index]["id"].clone()
}

#[sqlx::test]
async fn splitting_a_reservation_moves_the_occurrence_to_a_new_reservation(pool: PgPool) {
    let (user, _, _) = setup_user_token(&pool, Role::User).await;
    let resource_id = create_resource(&pool, false).await;
    let app = app(pool, test_config());
    let (occurrences, _) = weekly_occurrences(resource_id);

    let (status, original) = request(
        &app,
        "POST",
        "/reservations",
        &user,
        Some(json!({
            "title": "Choir",
            "description": {"fi": {"type": "doc", "content": []}},
            "message_to_admins": "Need the piano",
            "rrule": "DTSTART;TZID=Europe/Helsinki:20261013T180000\nRRULE:FREQ=WEEKLY;COUNT=3",
            "occurrences": occurrences
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let id = original["id"].as_str().unwrap();
    // Occurrences come back ordered by start time
    let middle = occurrence_id(&original, 1);

    let new_rrule = "DTSTART;TZID=Europe/Helsinki:20261013T180000\nRRULE:FREQ=WEEKLY;COUNT=3\nEXDATE;TZID=Europe/Helsinki:20261020T180000";
    let (status, split) = request(
        &app,
        "POST",
        &format!("/reservations/{id}/split"),
        &user,
        Some(json!({ "occurrence_ids": [middle], "rrule": new_rrule })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{split}");
    assert_ne!(split["id"], original["id"]);
    assert_eq!(split["title"], "Choir");
    assert_eq!(split["description"]["fi"]["type"], "doc");
    assert_eq!(split["message_to_admins"], "Need the piano");
    assert_eq!(split["rrule"], Value::Null);
    assert_eq!(split["occurrences"].as_array().unwrap().len(), 1);
    assert_eq!(split["occurrences"][0]["id"], middle);

    let (_, kept) = request(&app, "GET", &format!("/reservations/{id}"), &user, None).await;
    assert_eq!(kept["occurrences"].as_array().unwrap().len(), 2);
    assert_eq!(kept["rrule"], new_rrule);
}

#[sqlx::test]
async fn split_rejects_foreign_and_exhaustive_requests(pool: PgPool) {
    let (user, _, _) = setup_user_token(&pool, Role::User).await;
    let (other, _, _) = setup_user_token(&pool, Role::User).await;
    let resource_id = create_resource(&pool, false).await;
    let app = app(pool, test_config());
    let (occurrences, _) = weekly_occurrences(resource_id);

    let (_, original) = request(
        &app,
        "POST",
        "/reservations",
        &user,
        Some(
            json!({ "title": "Choir", "rrule": "FREQ=WEEKLY;COUNT=3", "occurrences": occurrences }),
        ),
    )
    .await;
    let id = original["id"].as_str().unwrap();
    let first = occurrence_id(&original, 0);

    // Another user can't split it
    let (status, _) = request(
        &app,
        "POST",
        &format!("/reservations/{id}/split"),
        &other,
        Some(json!({ "occurrence_ids": [first], "rrule": null })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // An occurrence that belongs to nothing here
    let (status, _) = request(
        &app,
        "POST",
        &format!("/reservations/{id}/split"),
        &user,
        Some(json!({ "occurrence_ids": [Uuid::new_v4()], "rrule": null })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Moving every occurrence would leave the original empty
    let all: Vec<Value> = (0..3).map(|i| occurrence_id(&original, i)).collect();
    let (status, _) = request(
        &app,
        "POST",
        &format!("/reservations/{id}/split"),
        &user,
        Some(json!({ "occurrence_ids": all, "rrule": null })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Nothing moved: the failed attempts rolled back
    let (_, kept) = request(&app, "GET", &format!("/reservations/{id}"), &user, None).await;
    assert_eq!(kept["occurrences"].as_array().unwrap().len(), 3);
    assert_eq!(kept["rrule"], "FREQ=WEEKLY;COUNT=3");
}

#[sqlx::test]
async fn updating_with_occurrences_can_clear_the_rule(pool: PgPool) {
    let (user, _, _) = setup_user_token(&pool, Role::User).await;
    let resource_id = create_resource(&pool, false).await;
    let app = app(pool, test_config());
    let (occurrences, first) = weekly_occurrences(resource_id);

    let (_, original) = request(
        &app,
        "POST",
        "/reservations",
        &user,
        Some(
            json!({ "title": "Choir", "rrule": "FREQ=WEEKLY;COUNT=3", "occurrences": occurrences }),
        ),
    )
    .await;
    let id = original["id"].as_str().unwrap();

    // A title-only edit keeps the rule
    let (status, edited) = request(
        &app,
        "PATCH",
        &format!("/reservations/{id}"),
        &user,
        Some(json!({ "title": "Choir (new)" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(edited["rrule"], "FREQ=WEEKLY;COUNT=3");

    // Replacing the occurrences without a rule makes it a single reservation
    let (status, single) = request(
        &app,
        "PATCH",
        &format!("/reservations/{id}"),
        &user,
        Some(json!({
            "rrule": null,
            "occurrences": [{
                "resource_id": resource_id,
                "start_time": first,
                "end_time": first + Duration::hours(1)
            }]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{single}");
    assert_eq!(single["rrule"], Value::Null);
}

#[sqlx::test]
async fn splitting_a_restriction_keeps_its_group_exemptions(pool: PgPool) {
    let (admin, _, group_id) = setup_user_token(&pool, Role::Admin).await;
    let resource_id = create_resource(&pool, false).await;
    let app = app(pool, test_config());
    let (occurrences, _) = weekly_occurrences(resource_id);

    let (status, original) = request(
        &app,
        "POST",
        "/restrictions",
        &admin,
        Some(json!({
            "title": "Cleaning",
            "rrule": "FREQ=WEEKLY;COUNT=3",
            "exempt_group_ids": [group_id],
            "occurrences": occurrences
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{original}");
    let id = original["id"].as_str().unwrap();

    let (status, split) = request(
        &app,
        "POST",
        &format!("/restrictions/{id}/split"),
        &admin,
        Some(json!({ "occurrence_ids": [occurrence_id(&original, 2)], "rrule": "FREQ=WEEKLY;COUNT=2" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{split}");
    assert_eq!(split["title"], "Cleaning");
    assert_eq!(split["rrule"], Value::Null);
    assert_eq!(split["exempt_group_ids"], json!([group_id]));
    assert_eq!(split["occurrences"].as_array().unwrap().len(), 1);

    let (_, kept) = request(&app, "GET", &format!("/restrictions/{id}"), &admin, None).await;
    assert_eq!(kept["occurrences"].as_array().unwrap().len(), 2);
    assert_eq!(kept["rrule"], "FREQ=WEEKLY;COUNT=2");
}

#[sqlx::test]
async fn splitting_a_block_is_admin_only(pool: PgPool) {
    let (admin, _, _) = setup_user_token(&pool, Role::Admin).await;
    let (user, _, _) = setup_user_token(&pool, Role::User).await;
    let resource_id = create_resource(&pool, true).await;
    let app = app(pool, test_config());
    let (occurrences, _) = weekly_occurrences(resource_id);

    let (status, original) = request(
        &app,
        "POST",
        "/reservable-blocks",
        &admin,
        Some(json!({ "title": "Evening", "rrule": "FREQ=WEEKLY;COUNT=3", "occurrences": occurrences })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{original}");
    let id = original["id"].as_str().unwrap();
    let body =
        json!({ "occurrence_ids": [occurrence_id(&original, 0)], "rrule": "FREQ=WEEKLY;COUNT=2" });

    let (status, _) = request(
        &app,
        "POST",
        &format!("/reservable-blocks/{id}/split"),
        &user,
        Some(body.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, split) = request(
        &app,
        "POST",
        &format!("/reservable-blocks/{id}/split"),
        &admin,
        Some(body),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{split}");
    assert_eq!(split["rrule"], Value::Null);
    assert_eq!(split["occurrences"].as_array().unwrap().len(), 1);

    let (_, kept) = request(
        &app,
        "GET",
        &format!("/reservable-blocks/{id}"),
        &admin,
        None,
    )
    .await;
    assert_eq!(kept["occurrences"].as_array().unwrap().len(), 2);
}

/// A user's weekly series of three on `resource_id`, confirmed by an admin
async fn confirmed_series(app: &Router, user: &str, admin: &str, resource_id: Uuid) -> Value {
    let (occurrences, _) = weekly_occurrences(resource_id);
    let (status, original) = request(
        app,
        "POST",
        "/reservations",
        user,
        Some(json!({
            "title": "Choir",
            "rrule": "FREQ=WEEKLY;COUNT=3",
            "occurrences": occurrences
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{original}");
    let id = original["id"].as_str().unwrap();
    let (status, confirmed) = request(
        app,
        "PATCH",
        &format!("/reservations/{id}"),
        admin,
        Some(json!({ "status": "confirmed" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{confirmed}");
    confirmed
}

#[sqlx::test]
async fn split_with_changes_moves_one_date_and_needs_reapproval(pool: PgPool) {
    let (user, _, _) = setup_user_token(&pool, Role::User).await;
    let admin = common::setup_admin_token(&pool).await;
    let resource_id = create_resource(&pool, false).await;
    let app = app(pool, test_config());
    let original = confirmed_series(&app, &user, &admin, resource_id).await;
    let id = original["id"].as_str().unwrap();
    let middle = &original["occurrences"][1];
    let new_start = middle["start_time"]
        .as_str()
        .unwrap()
        .parse::<DateTime<Utc>>()
        .unwrap()
        + Duration::hours(2);

    let (status, split) = request(
        &app,
        "POST",
        &format!("/reservations/{id}/split"),
        &user,
        Some(json!({
            "occurrence_ids": [middle["id"]],
            "rrule": "FREQ=WEEKLY;COUNT=3;EXDATE",
            "changes": {
                "title": "Choir (moved)",
                "occurrences": [{
                    "resource_id": resource_id,
                    "start_time": new_start,
                    "end_time": new_start + Duration::hours(1)
                }]
            }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{split}");
    assert_eq!(split["title"], "Choir (moved)");
    assert_eq!(split["rrule"], Value::Null);
    // A user's edit needs approval again; the rest of the series stays confirmed
    assert_eq!(split["status"], "pending");
    assert_eq!(split["created_at"], original["created_at"]);
    let moved = split["occurrences"].as_array().unwrap();
    assert_eq!(moved.len(), 1);
    assert_eq!(
        moved[0]["start_time"]
            .as_str()
            .unwrap()
            .parse::<DateTime<Utc>>()
            .unwrap(),
        new_start
    );

    let (_, kept) = request(&app, "GET", &format!("/reservations/{id}"), &user, None).await;
    assert_eq!(kept["status"], "confirmed");
    assert_eq!(kept["title"], "Choir");
    assert_eq!(kept["rrule"], "FREQ=WEEKLY;COUNT=3;EXDATE");
    assert_eq!(kept["occurrences"].as_array().unwrap().len(), 2);
}

#[sqlx::test]
async fn split_with_cancel_cancels_only_that_date(pool: PgPool) {
    let (user, user_id, _) = setup_user_token(&pool, Role::User).await;
    let admin = common::setup_admin_token(&pool).await;
    let resource_id = create_resource(&pool, false).await;
    let app = app(pool, test_config());
    let original = confirmed_series(&app, &user, &admin, resource_id).await;
    let id = original["id"].as_str().unwrap();

    let (status, split) = request(
        &app,
        "POST",
        &format!("/reservations/{id}/split"),
        &user,
        Some(json!({
            "occurrence_ids": [occurrence_id(&original, 2)],
            "rrule": "FREQ=WEEKLY;COUNT=2",
            "cancel": { "reason": "  Holiday  " }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{split}");
    assert_eq!(split["status"], "cancelled");
    assert_eq!(split["cancel_reason"], "Holiday");
    assert_eq!(split["cancelled_by"], json!(user_id));
    assert_eq!(split["occurrences"].as_array().unwrap().len(), 1);

    let (_, kept) = request(&app, "GET", &format!("/reservations/{id}"), &user, None).await;
    assert_eq!(kept["status"], "confirmed");
    assert_eq!(kept["occurrences"].as_array().unwrap().len(), 2);
}

#[sqlx::test]
async fn a_failed_split_edit_leaves_the_series_untouched(pool: PgPool) {
    let (user, _, _) = setup_user_token(&pool, Role::User).await;
    let admin = common::setup_admin_token(&pool).await;
    let resource_id = create_resource(&pool, false).await;
    let app = app(pool.clone(), test_config());
    let original = confirmed_series(&app, &user, &admin, resource_id).await;
    let id = original["id"].as_str().unwrap();
    let first = &original["occurrences"][0];
    let new_start = first["start_time"]
        .as_str()
        .unwrap()
        .parse::<DateTime<Utc>>()
        .unwrap()
        + Duration::hours(3);

    // A restriction where the user wants to move the date
    let (status, restriction) = request(
        &app,
        "POST",
        "/restrictions",
        &admin,
        Some(json!({
            "title": "Maintenance",
            "occurrences": [{
                "resource_id": resource_id,
                "start_time": new_start - Duration::minutes(30),
                "end_time": new_start + Duration::hours(2)
            }]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{restriction}");

    let (status, body) = request(
        &app,
        "POST",
        &format!("/reservations/{id}/split"),
        &user,
        Some(json!({
            "occurrence_ids": [first["id"]],
            "rrule": "FREQ=WEEKLY;COUNT=3;EXDATE",
            "changes": {
                "occurrences": [{
                    "resource_id": resource_id,
                    "start_time": new_start,
                    "end_time": new_start + Duration::hours(1)
                }]
            }
        })),
    )
    .await;
    assert!(status.is_client_error(), "{status} {body}");

    let (_, kept) = request(&app, "GET", &format!("/reservations/{id}"), &user, None).await;
    assert_eq!(kept["occurrences"].as_array().unwrap().len(), 3);
    assert_eq!(kept["rrule"], "FREQ=WEEKLY;COUNT=3");
    let count = sqlx::query_scalar!(r#"SELECT COUNT(*) AS "n!" FROM reservations"#)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 1, "no split-off copy is left behind");
}

#[sqlx::test]
async fn split_rejects_invalid_combinations(pool: PgPool) {
    let (user, _, _) = setup_user_token(&pool, Role::User).await;
    let resource_a = create_resource(&pool, false).await;
    let resource_b = create_resource(&pool, false).await;
    let app = app(pool, test_config());
    let (mut occurrences, _) = weekly_occurrences(resource_a);
    let on_b: Vec<Value> = occurrences
        .iter()
        .map(|o| {
            let mut o = o.clone();
            o["resource_id"] = json!(resource_b);
            o
        })
        .collect();
    occurrences.extend(on_b);

    let (status, original) = request(
        &app,
        "POST",
        "/reservations",
        &user,
        Some(
            json!({ "title": "Choir", "rrule": "FREQ=WEEKLY;COUNT=3", "occurrences": occurrences }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{original}");
    let id = original["id"].as_str().unwrap();
    let first = original["occurrences"][0].clone();
    let both_at_first: Vec<Value> = original["occurrences"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|o| o["start_time"] == first["start_time"])
        .map(|o| o["id"].clone())
        .collect();
    assert_eq!(both_at_first.len(), 2);

    let cases = [
        // Only one of the two resources at that time
        (
            json!({ "occurrence_ids": [first["id"]], "rrule": null }),
            StatusCode::BAD_REQUEST,
        ),
        // Both changes and cancel
        (
            json!({ "occurrence_ids": both_at_first, "rrule": null, "changes": { "title": "X" }, "cancel": {} }),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        // A rule for the split-off time
        (
            json!({ "occurrence_ids": both_at_first, "rrule": null, "changes": { "rrule": "FREQ=DAILY" } }),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
    ];
    for (body, expected) in cases {
        let (status, response) = request(
            &app,
            "POST",
            &format!("/reservations/{id}/split"),
            &user,
            Some(body.clone()),
        )
        .await;
        assert_eq!(status, expected, "{body} -> {response}");
    }

    let (_, kept) = request(&app, "GET", &format!("/reservations/{id}"), &user, None).await;
    assert_eq!(kept["occurrences"].as_array().unwrap().len(), 6);
}

#[sqlx::test]
async fn split_moves_reminders_and_feedback_with_the_time(pool: PgPool) {
    let (user, user_id, _) = setup_user_token(&pool, Role::User).await;
    let resource_id = create_resource(&pool, false).await;
    let app = app(pool.clone(), test_config());
    let (occurrences, _) = weekly_occurrences(resource_id);

    let (_, original) = request(
        &app,
        "POST",
        "/reservations",
        &user,
        Some(
            json!({ "title": "Choir", "rrule": "FREQ=WEEKLY;COUNT=3", "occurrences": occurrences }),
        ),
    )
    .await;
    let id: Uuid = original["id"].as_str().unwrap().parse().unwrap();
    let parse = |v: &Value| v.as_str().unwrap().parse::<DateTime<Utc>>().unwrap();
    let moved_start = parse(&original["occurrences"][1]["start_time"]);
    let moved_end = parse(&original["occurrences"][1]["end_time"]);
    let kept_start = parse(&original["occurrences"][0]["start_time"]);
    let kept_end = parse(&original["occurrences"][0]["end_time"]);

    sqlx::query!(
        "UPDATE reservations SET round_priority = 2 WHERE id = $1",
        id
    )
    .execute(&pool)
    .await
    .unwrap();
    for (start, end) in [(moved_start, moved_end), (kept_start, kept_end)] {
        sqlx::query!(
            "INSERT INTO reservation_reminders (reservation_id, start_time, user_id) VALUES ($1, $2, $3)",
            id,
            start,
            user_id
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query!(
            "INSERT INTO reservation_feedback (reservation_id, start_time, end_time, user_id) VALUES ($1, $2, $3, $4)",
            id,
            start,
            end,
            user_id
        )
        .execute(&pool)
        .await
        .unwrap();
    }

    let (status, split) = request(
        &app,
        "POST",
        &format!("/reservations/{id}/split"),
        &user,
        Some(json!({ "occurrence_ids": [occurrence_id(&original, 1)], "rrule": null })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{split}");
    let new_id: Uuid = split["id"].as_str().unwrap().parse().unwrap();
    assert_eq!(split["round_priority"], 2);

    let reminders = sqlx::query!(
        "SELECT reservation_id, start_time FROM reservation_reminders ORDER BY start_time"
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(reminders[0].reservation_id, id);
    assert_eq!(reminders[0].start_time, kept_start);
    assert_eq!(reminders[1].reservation_id, new_id);
    assert_eq!(reminders[1].start_time, moved_start);

    let feedback = sqlx::query!(
        "SELECT reservation_id, start_time FROM reservation_feedback ORDER BY start_time"
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(feedback[0].reservation_id, id);
    assert_eq!(feedback[1].reservation_id, new_id);
}
