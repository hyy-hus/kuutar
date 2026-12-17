mod common;

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use chrono::{Duration, Utc};
use common::{setup_admin_token, setup_user_token, test_config};
use kuutar::{
    app,
    domains::{auth::password::hash_password, users::models::Role},
};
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

async fn post(app: &Router, uri: &str, auth: Option<&str>, body: Value) -> (StatusCode, Value) {
    let mut request = Request::builder()
        .method("POST")
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json");
    if let Some(auth) = auth {
        request = request.header(header::AUTHORIZATION, auth);
    }
    let response = app
        .clone()
        .oneshot(request.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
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

    let own = booking(
        &pool,
        aino_id,
        "Sauna evening",
        Some(("Aino", "aino@example.test")),
    )
    .await;
    let others = booking(
        &pool,
        other_id,
        "Board meeting",
        Some(("A", "Aino@Example.test")),
    )
    .await;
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
    sqlx::query(
        "INSERT INTO auth_attempts (action, key) VALUES ('login_email', 'aino@example.test')",
    )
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
            (
                "/privacy/search".to_string(),
                Some("privacy".to_string()),
                None
            ),
            (
                "/privacy/users/{id}".to_string(),
                Some("users".to_string()),
                Some(member_id.to_string())
            ),
        ]
    );
    // The search text is not stored
    let stored: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM audit_events e WHERE row_to_json(e)::text LIKE '%someone%'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(stored, 0);
}

/// A resource in a new collection
async fn resource(pool: &PgPool) -> Uuid {
    let collection_id: Uuid =
        sqlx::query_scalar("INSERT INTO collections (name) VALUES ($1) RETURNING id")
            .bind(format!("Collection {}", Uuid::new_v4()))
            .fetch_one(pool)
            .await
            .unwrap();
    sqlx::query_scalar(
        "INSERT INTO resources (collection_id, name) VALUES ($1, 'Kerhohuone') RETURNING id",
    )
    .bind(collection_id)
    .fetch_one(pool)
    .await
    .unwrap()
}

/// A confirmed booking of `user_id` with one two-hour time per offset (in days from now) on
/// every resource
async fn booking_at(
    pool: &PgPool,
    user_id: Uuid,
    title: &str,
    resources: &[Uuid],
    days: &[i64],
) -> Uuid {
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO reservations (user_id, title, status, source, contact_person, contact_email, \
         contact_phone, message_to_admins) \
         VALUES ($1, $2, 'confirmed', 'kuutar', 'Aino Esimerkki', 'aino@example.test', \
         '040 555 0101', 'Avaimet Ainolle') RETURNING id",
    )
    .bind(user_id)
    .bind(title)
    .fetch_one(pool)
    .await
    .unwrap();
    for day in days {
        let start = Utc::now() + Duration::days(*day);
        for resource_id in resources {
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
        }
    }
    id
}

async fn login(app: &Router, email: &str) -> StatusCode {
    post(
        app,
        "/auth/login",
        None,
        json!({ "email": email, "password": "aino-password" }),
    )
    .await
    .0
}

#[sqlx::test]
async fn anonymizing_removes_identity_and_cancels_only_what_is_ahead(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let (admin, admin_id, _) = setup_user_token(&pool, Role::Admin).await;
    let (_, aino_id, _) = setup_user_token(&pool, Role::User).await;
    let (_, other_id, _) = setup_user_token(&pool, Role::User).await;
    set_user(&pool, aino_id, "Aino Esimerkki", "aino@example.test").await;
    sqlx::query(
        "UPDATE users SET password_hash = $2, default_contact_person = 'Aino', \
         default_contact_email = 'aino@example.test', default_contact_phone = '040 555 0101' \
         WHERE id = $1",
    )
    .bind(aino_id)
    .bind(hash_password("aino-password").unwrap())
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(login(&app, "aino@example.test").await, StatusCode::OK);

    let sauna = resource(&pool).await;
    let hall = resource(&pool).await;
    let past = booking_at(&pool, aino_id, "Last week", &[sauna], &[-7]).await;
    let ahead = booking_at(&pool, aino_id, "Next week", &[sauna], &[7]).await;
    // A series that has started: two past times and two ahead, the first on two resources
    let series = booking_at(&pool, aino_id, "Weekly", &[sauna, hall], &[-14, -7, 1, 8]).await;
    // Someone else booked and named Aino as the contact
    let others = booking_at(&pool, other_id, "Board", &[hall], &[3]).await;
    sqlx::query("UPDATE reservations SET contact_email = 'AINO@example.test' WHERE id = $1")
        .bind(others)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO bug_reports (user_id, message, wants_reply, reply_email, user_agent, context) \
         VALUES ($1, 'Broken', true, 'aino@example.test', 'Firefox', '{}')",
    )
    .bind(aino_id)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO calendar_feeds (user_id, token) VALUES ($1, 'feed-token')")
        .bind(aino_id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO moderators (resource_id, user_id) VALUES ($1, $2)")
        .bind(sauna)
        .bind(aino_id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO otp_fails (email) VALUES ('aino@example.test')")
        .execute(&pool)
        .await
        .unwrap();

    // The confirmation must match
    // Emails sent to the account, and to its address as someone's contact
    sqlx::query(
        "INSERT INTO email_log (kind, recipient, role, subject, user_id) VALUES \
         ('reservation_created', 'aino@example.test', 'to', 'Varaus', $1), \
         ('reservation_created', 'aino@example.test', 'cc', 'Varaus', NULL)",
    )
    .bind(aino_id)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO email_blocks (email, reason) VALUES ('aino@example.test', 'mailbox_not_found')")
        .execute(&pool)
        .await
        .unwrap();

    let uri = format!("/privacy/users/{aino_id}/anonymize");
    let (status, _) = post(
        &app,
        &uri,
        Some(&admin),
        json!({ "confirm_email": "aino@example.com" }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, result) = post(
        &app,
        &uri,
        Some(&admin),
        json!({ "confirm_email": " AINO@example.test " }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{result}");
    assert_eq!(result["cancelled_bookings"], 2);
    assert_eq!(result["own_bookings_cleared"], 4); // the three and the split-off copy
    assert_eq!(result["other_bookings_cleared"], 1);
    assert_eq!(result["sessions_ended"], 1); // the sign-in above

    // The account
    let (name, email, contacts, deleted, anonymized): (String, String, i64, bool, bool) =
        sqlx::query_as(
            "SELECT name, email, \
             num_nonnulls(default_contact_person, default_contact_email, default_contact_phone)::bigint, \
             deleted_at IS NOT NULL, anonymized_at IS NOT NULL FROM users WHERE id = $1",
        )
        .bind(aino_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(name.starts_with("Poistettu käyttäjä "), "{name}");
    assert!(email.ends_with("@anonymized.invalid"), "{email}");
    assert_eq!((contacts, deleted, anonymized), (0, true, true));

    // Bookings: past ones stay, everything ahead is cancelled
    let status_of = |id: Uuid| {
        let pool = pool.clone();
        async move {
            sqlx::query_as::<_, (String, Option<String>)>(
                "SELECT status::text, cancel_reason FROM reservations WHERE id = $1",
            )
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap()
        }
    };
    assert_eq!(status_of(past).await.0, "confirmed");
    assert_eq!(
        status_of(ahead).await,
        (
            "cancelled".to_string(),
            Some("Käyttäjätiedot poistettu".to_string())
        )
    );
    assert_eq!(status_of(series).await.0, "confirmed");
    let series_past: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM occurrences WHERE reservation_id = $1 AND start_time < now()",
    )
    .bind(series)
    .fetch_one(&pool)
    .await
    .unwrap();
    let series_left: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM occurrences WHERE reservation_id = $1")
            .bind(series)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!((series_past, series_left), (4, 4)); // two times on two resources
    let active_ahead: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM occurrences o JOIN reservations r ON r.id = o.reservation_id \
         WHERE r.user_id = $1 AND r.status <> 'cancelled' AND o.start_time > now()",
    )
    .bind(aino_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(active_ahead, 0);
    // The other person's booking stays, without Aino as its contact
    assert_eq!(status_of(others).await.0, "confirmed");

    // Nothing left that names her, except free text in other people's records (the other
    // booker's message to admins mentions her), which the admin clears by hand
    let leftovers: i64 = sqlx::query_scalar(
        "SELECT \
           (SELECT COUNT(*) FROM reservations WHERE contact_email IS NOT NULL \
              OR contact_person IS NOT NULL OR (user_id = $1 AND message_to_admins IS NOT NULL)) + \
           (SELECT COUNT(*) FROM bug_reports WHERE reply_email IS NOT NULL OR user_agent IS NOT NULL) + \
           (SELECT COUNT(*) FROM refresh_tokens WHERE user_id = $1) + \
           (SELECT COUNT(*) FROM calendar_feeds WHERE user_id = $1) + \
           (SELECT COUNT(*) FROM moderators WHERE user_id = $1) + \
           (SELECT COUNT(*) FROM otp_fails) + \
           (SELECT COUNT(*) FROM email_log) + \
           (SELECT COUNT(*) FROM email_blocks) + \
           (SELECT COUNT(*) FROM auth_attempts WHERE LOWER(key) = 'aino@example.test')",
    )
    .bind(aino_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(leftovers, 0);
    // Neither the old nor the new address signs in (failed tries make new counter rows, so
    // this comes after the check above)
    assert_eq!(
        login(&app, "aino@example.test").await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(login(&app, &email).await, StatusCode::UNAUTHORIZED);
    let (_, found) = get(&app, "/privacy/search?q=aino@example", &admin).await;
    assert!(found["accounts"].as_array().unwrap().is_empty(), "{found}");
    assert!(found["mentions"].as_array().unwrap().is_empty(), "{found}");

    // Recorded, with the account as the target
    let recorded: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM audit_events WHERE route = '/privacy/users/{id}/anonymize' \
         AND actor_id = $1 AND target_type = 'users' AND target_id = $2 AND status = 200",
    )
    .bind(admin_id)
    .bind(aino_id.to_string())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(recorded, 1);

    // Only once
    let (status, _) = post(&app, &uri, Some(&admin), json!({ "confirm_email": email })).await;
    assert_eq!(status, StatusCode::CONFLICT);
}

#[sqlx::test]
async fn anonymizing_is_refused_for_admins_oneself_and_non_admins(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let (admin, admin_id, _) = setup_user_token(&pool, Role::Admin).await;
    let (_, other_admin_id, _) = setup_user_token(&pool, Role::Admin).await;
    let (member, member_id, _) = setup_user_token(&pool, Role::User).await;
    let email = |id: Uuid| {
        let pool = pool.clone();
        async move {
            sqlx::query_scalar::<_, String>("SELECT email FROM users WHERE id = $1")
                .bind(id)
                .fetch_one(&pool)
                .await
                .unwrap()
        }
    };

    for (target, auth, expected) in [
        (admin_id, &admin, StatusCode::BAD_REQUEST),
        (other_admin_id, &admin, StatusCode::BAD_REQUEST),
        (member_id, &member, StatusCode::FORBIDDEN),
    ] {
        let (status, _) = post(
            &app,
            &format!("/privacy/users/{target}/anonymize"),
            Some(auth),
            json!({ "confirm_email": email(target).await }),
        )
        .await;
        assert_eq!(status, expected, "{target}");
    }
    let (status, _) = post(
        &app,
        &format!("/privacy/users/{}/anonymize", Uuid::new_v4()),
        Some(&admin),
        json!({ "confirm_email": "x@example.test" }),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let anonymized: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE anonymized_at IS NOT NULL")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(anonymized, 0);
}

#[sqlx::test]
async fn single_fields_are_cleared_only_from_the_list(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let admin = setup_admin_token(&pool).await;
    let (member, member_id, _) = setup_user_token(&pool, Role::User).await;
    let id = booking(
        &pool,
        member_id,
        "Aino's party",
        Some(("Aino", "aino@example.test")),
    )
    .await;

    let clear = |field: &str, auth: &str| {
        let body = json!({ "source": "reservation", "id": id, "field": field });
        let (app, auth) = (app.clone(), auth.to_string());
        async move {
            post(&app, "/privacy/clear-field", Some(&auth), body)
                .await
                .0
        }
    };
    assert_eq!(clear("contact_email", &member).await, StatusCode::FORBIDDEN);
    assert_eq!(clear("contact_email", &admin).await, StatusCode::NO_CONTENT);
    assert_eq!(clear("title", &admin).await, StatusCode::NO_CONTENT);
    assert_eq!(clear("user_id", &admin).await, StatusCode::BAD_REQUEST);
    assert_eq!(clear("status", &admin).await, StatusCode::BAD_REQUEST);

    let (title, contact_email, contact_person): (String, Option<String>, Option<String>) =
        sqlx::query_as(
            "SELECT title, contact_email::text, contact_person::text FROM reservations WHERE id = $1",
        )
        .bind(id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(title, "[poistettu]");
    assert_eq!(contact_email, None);
    assert_eq!(contact_person.as_deref(), Some("Aino"));

    let (status, _) = post(
        &app,
        "/privacy/clear-field",
        Some(&admin),
        json!({ "source": "bug_report", "id": Uuid::new_v4(), "field": "message" }),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
