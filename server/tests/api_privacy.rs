mod common;

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use chrono::{Duration, Utc};
use common::{setup_admin_token, setup_user_token, test_config};
use kuutar::{app, domains::users::models::Role};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

async fn get(app: &Router, uri: &str, auth: &str) -> (StatusCode, Value) {
    let request = Request::builder()
        .method("GET")
        .uri(uri)
        .header(header::AUTHORIZATION, auth)
        .body(Body::empty())
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn set_user(pool: &PgPool, id: Uuid, name: &str, email: &str) {
    sqlx::query("UPDATE users SET name = $2, email = $3 WHERE id = $1")
        .bind(id)
        .bind(name)
        .bind(email)
        .execute(pool)
        .await
        .unwrap();
}

/// A booking of `user_id` on a new resource, starting in a day, with the given contact
async fn booking(pool: &PgPool, user_id: Uuid, title: &str, contact: Option<(&str, &str)>) -> Uuid {
    let collection_id: Uuid =
        sqlx::query_scalar("INSERT INTO collections (name) VALUES ($1) RETURNING id")
            .bind(format!("Collection {}", Uuid::new_v4()))
            .fetch_one(pool)
            .await
            .unwrap();
    let resource_id: Uuid = sqlx::query_scalar(
        "INSERT INTO resources (collection_id, name) VALUES ($1, 'Sauna') RETURNING id",
    )
    .bind(collection_id)
    .fetch_one(pool)
    .await
    .unwrap();
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO reservations (user_id, title, status, source, contact_person, contact_email) \
         VALUES ($1, $2, 'confirmed', 'kuutar', $3, $4) RETURNING id",
    )
    .bind(user_id)
    .bind(title)
    .bind(contact.map(|c| c.0))
    .bind(contact.map(|c| c.1))
    .fetch_one(pool)
    .await
    .unwrap();
    let start = Utc::now() + Duration::days(1);
    sqlx::query(
        "INSERT INTO occurrences (reservation_id, resource_id, start_time, end_time) \
         VALUES ($1, $2, $3, $4)",
    )
    .bind(id)
    .bind(resource_id)
    .bind(start)
    .bind(start + Duration::hours(2))
    .execute(pool)
    .await
    .unwrap();
    id
}

#[sqlx::test]
async fn only_admins_can_search_or_read_reports(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let (member, member_id, _) = setup_user_token(&pool, Role::User).await;

    let (status, _) = get(&app, "/privacy/search?q=example", &member).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = get(&app, &format!("/privacy/users/{member_id}"), &member).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn short_searches_are_refused(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let admin = setup_admin_token(&pool).await;

    let (status, _) = get(&app, "/privacy/search?q=%20ab%20", &admin).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[sqlx::test]
async fn search_finds_accounts_deleted_accounts_and_mentions(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let admin = setup_admin_token(&pool).await;
    let (_, aino_id, _) = setup_user_token(&pool, Role::User).await;
    let (_, deleted_id, _) = setup_user_token(&pool, Role::User).await;
    let (_, other_id, _) = setup_user_token(&pool, Role::User).await;
    set_user(&pool, aino_id, "Aino Esimerkki", "aino@example.test").await;
    set_user(&pool, deleted_id, "Aino Vanha", "aino.vanha@example.test").await;
    sqlx::query("UPDATE users SET deleted_at = now() WHERE id = $1")
        .bind(deleted_id)
        .execute(&pool)
        .await
        .unwrap();
    // Someone else's booking names Aino as the contact
    let other_booking = booking(
        &pool,
        other_id,
        "Board meeting",
        Some(("Aino Esimerkki", "AINO@example.test")),
    )
    .await;
    // Free text elsewhere
    sqlx::query(
        "INSERT INTO bug_reports (user_id, message, wants_reply, context) \
         VALUES ($1, 'Aino asked me to report this', false, '{}')",
    )
    .bind(other_id)
    .execute(&pool)
    .await
    .unwrap();

    let (status, result) = get(&app, "/privacy/search?q=aino", &admin).await;
    assert_eq!(status, StatusCode::OK);
    let accounts: Vec<&str> = result["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["email"].as_str().unwrap())
        .collect();
    assert_eq!(accounts, ["aino@example.test", "aino.vanha@example.test"]);
    assert!(result["accounts"][1]["deleted_at"].is_string());

    let mentions = result["mentions"].as_array().unwrap();
    let found = |source: &str, field: &str| {
        mentions
            .iter()
            .any(|m| m["source"] == source && m["field"] == field)
    };
    assert!(found("reservation", "contact_email"));
    assert!(found("reservation", "contact_person"));
    assert!(found("bug_report", "message"));
    let contact = mentions
        .iter()
        .find(|m| m["field"] == "contact_email")
        .unwrap();
    assert_eq!(contact["reservation_id"], json!(other_booking));
    assert_eq!(contact["user_id"], json!(other_id));
    assert_eq!(result["more_mentions"], json!(false));

    // LIKE wildcards are searched for literally
    let (_, result) = get(&app, "/privacy/search?q=a%25o", &admin).await;
    assert!(result["accounts"].as_array().unwrap().is_empty());
}

#[sqlx::test]
async fn report_lists_everything_linked_to_the_account(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let admin = setup_admin_token(&pool).await;
    let (_, aino_id, _) = setup_user_token(&pool, Role::User).await;
    let (_, other_id, _) = setup_user_token(&pool, Role::User).await;
    set_user(&pool, aino_id, "Aino Esimerkki", "aino@example.test").await;

    let own = booking(&pool, aino_id, "Sauna evening", Some(("Aino", "aino@example.test"))).await;
    let others = booking(&pool, other_id, "Board meeting", Some(("A", "Aino@Example.test"))).await;
    sqlx::query(
        "INSERT INTO survey_responses (user_id, outcome, rating, feedback) \
         VALUES ($1, 'answered', 4, 'Nice')",
    )
    .bind(aino_id)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO bug_reports (user_id, message, wants_reply, reply_email, context) \
         VALUES ($1, 'Broken', true, 'aino@example.test', '{\"url\": \"/calendar\"}')",
    )
    .bind(aino_id)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO refresh_tokens (user_id, token_hash, expires_at, ip, user_agent) \
         VALUES ($1, 'hash', now() + interval '1 day', '192.0.2.1', 'Firefox')",
    )
    .bind(aino_id)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO calendar_feeds (user_id, token) VALUES ($1, 'secret-feed-token')")
        .bind(aino_id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO otp_fails (email) VALUES ('AINO@example.test')")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO auth_attempts (action, key) VALUES ('login_email', 'aino@example.test')")
        .execute(&pool)
        .await
        .unwrap();

    let (status, report) = get(&app, &format!("/privacy/users/{aino_id}"), &admin).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(report["profile"]["email"], "aino@example.test");
    assert_eq!(report["reservations"][0]["id"], json!(own));
    assert_eq!(report["reservations"][0]["resources"], json!(["Sauna"]));
    assert_eq!(report["reservations"][0]["occurrence_count"], 1);
    assert_eq!(report["contact_on_other_bookings"][0]["id"], json!(others));
    assert_eq!(report["surveys"][0]["feedback"], "Nice");
    assert_eq!(report["bug_reports"][0]["context"]["url"], "/calendar");
    assert_eq!(report["sessions"][0]["ip"], "192.0.2.1");
    assert!(report["calendar_feed"]["created_at"].is_string());
    assert_eq!(report["failed_sign_in_codes"].as_array().unwrap().len(), 1);
    assert_eq!(report["rate_limit_attempts"][0]["action"], "login_email");
    // The feed token is a secret and never leaves the server
    assert!(!report.to_string().contains("secret-feed-token"));

    let (status, _) = get(&app, &format!("/privacy/users/{}", Uuid::new_v4()), &admin).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn lookups_are_recorded_in_the_audit_log(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let admin = setup_admin_token(&pool).await;
    let (_, member_id, _) = setup_user_token(&pool, Role::User).await;

    get(&app, "/privacy/search?q=someone", &admin).await;
    get(&app, &format!("/privacy/users/{member_id}"), &admin).await;

    let rows: Vec<(String, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT route, target_type, target_id FROM audit_events \
         WHERE route LIKE '/privacy/%' ORDER BY id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        rows,
        [
            ("/privacy/search".to_string(), Some("privacy".to_string()), None),
            (
                "/privacy/users/{id}".to_string(),
                Some("users".to_string()),
                Some(member_id.to_string())
            ),
        ]
    );
    // The search text is not stored
    let stored: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM audit_events e WHERE row_to_json(e)::text LIKE '%someone%'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(stored, 0);
}
