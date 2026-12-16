mod common;

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use common::{setup_admin_token, setup_user_token, test_config};
use kuutar::{
    app,
    domains::{audit::db as audit_db, users::models::Role},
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
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::USER_AGENT, "audit-test");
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

#[derive(Debug, sqlx::FromRow)]
struct Row {
    actor_id: Option<Uuid>,
    impersonator_id: Option<Uuid>,
    method: String,
    route: String,
    target_type: Option<String>,
    target_id: Option<String>,
    status: i16,
    user_agent: Option<String>,
    fields: Vec<String>,
}

async fn events(pool: &PgPool) -> Vec<Row> {
    sqlx::query_as(
        "SELECT actor_id, impersonator_id, method, route, target_type, target_id, status, \
         user_agent, fields FROM audit_events ORDER BY id",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn clear(pool: &PgPool) {
    sqlx::query("DELETE FROM audit_events")
        .execute(pool)
        .await
        .unwrap();
}

/// An admin and a member with a known password, created through the API
async fn admin_and_member(app: &Router, pool: &PgPool) -> (String, Uuid, String) {
    let admin = setup_admin_token(pool).await;
    let email = format!("member-{}@example.test", Uuid::new_v4());
    let (status, user) = request(
        app,
        "POST",
        "/users",
        Some(&admin),
        Some(json!({"name": "Member", "email": email, "password": "member-password"})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{user}");
    let id = Uuid::parse_str(user["id"].as_str().unwrap()).unwrap();
    (admin, id, email)
}

#[sqlx::test]
async fn test_writes_record_who_what_and_field_names_only(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let (admin, member_id, _) = admin_and_member(&app, &pool).await;

    // The create above: the new user's id comes from the response
    let created = events(&pool).await;
    assert_eq!(created.len(), 1, "{created:?}");
    assert_eq!(created[0].route, "/users");
    assert_eq!(created[0].method, "POST");
    assert_eq!(created[0].target_type.as_deref(), Some("users"));
    assert_eq!(created[0].target_id, Some(member_id.to_string()));
    assert_eq!(created[0].status, 201);
    assert_eq!(created[0].fields, ["email", "name", "password"]);
    assert_eq!(created[0].user_agent.as_deref(), Some("audit-test"));
    clear(&pool).await;

    let (status, _) = request(
        &app,
        "PATCH",
        &format!("/users/{member_id}"),
        Some(&admin),
        Some(json!({"name": "Renamed", "default_contact_phone": "+358 40 555 0100"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let rows = events(&pool).await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].route, "/users/{id}");
    assert_eq!(rows[0].target_id, Some(member_id.to_string()));
    assert!(rows[0].actor_id.is_some());
    assert_eq!(rows[0].fields, ["default_contact_phone", "name"]);

    // No value is stored anywhere in the row
    let stored: String =
        sqlx::query_scalar("SELECT row_to_json(e)::text FROM audit_events e LIMIT 1")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(
        !stored.contains("Renamed") && !stored.contains("555"),
        "{stored}"
    );
}

#[sqlx::test]
async fn test_sign_ins_record_the_account(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let (_, member_id, email) = admin_and_member(&app, &pool).await;
    clear(&pool).await;

    let (status, _) = request(
        &app,
        "POST",
        "/auth/login",
        None,
        Some(json!({"email": email, "password": "wrong-password"})),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, tokens) = request(
        &app,
        "POST",
        "/auth/login",
        None,
        Some(json!({"email": email.to_uppercase(), "password": "member-password"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // Refreshing is not recorded
    let (status, _) = request(
        &app,
        "POST",
        "/auth/refresh",
        None,
        Some(json!({"refresh_token": tokens["refresh_token"]})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let rows = events(&pool).await;
    assert_eq!(rows.len(), 2, "{rows:?}");
    // Failed: nobody signed in, the account was the target
    assert_eq!(rows[0].status, 401);
    assert_eq!(rows[0].actor_id, None);
    assert_eq!(rows[0].target_type.as_deref(), Some("users"));
    assert_eq!(rows[0].target_id, Some(member_id.to_string()));
    assert_eq!(rows[0].fields, ["email", "password"]);
    // Successful: the account signed in
    assert_eq!(rows[1].status, 200);
    assert_eq!(rows[1].actor_id, Some(member_id));
}

#[sqlx::test]
async fn test_impersonated_writes_record_both(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let (admin, member_id, _) = admin_and_member(&app, &pool).await;
    let (status, tokens) = request(
        &app,
        "POST",
        &format!("/auth/impersonate/{member_id}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{tokens}");
    clear(&pool).await;

    let acting = format!("Bearer {}", tokens["access_token"].as_str().unwrap());
    let (status, _) = request(
        &app,
        "PATCH",
        "/users/me",
        Some(&acting),
        Some(json!({"default_contact_phone": "+358 40 555 0101"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let rows = events(&pool).await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].actor_id, Some(member_id));
    assert!(rows[0].impersonator_id.is_some());
    assert_ne!(rows[0].impersonator_id, Some(member_id));
}

#[sqlx::test]
async fn test_personal_data_reads_are_recorded(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let (admin, member_id, _) = admin_and_member(&app, &pool).await;
    let (member, _, _) = setup_user_token(&pool, Role::User).await;
    clear(&pool).await;

    for (uri, auth) in [
        (format!("/users/{member_id}"), Some(admin.as_str())),
        ("/users".to_string(), Some(admin.as_str())),
        // Not recorded: own profile, public reads, guests
        ("/users/me".to_string(), Some(member.as_str())),
        ("/resources".to_string(), Some(member.as_str())),
        ("/people".to_string(), None),
    ] {
        request(&app, "GET", &uri, auth, None).await;
    }
    let rows = events(&pool).await;
    let routes: Vec<_> = rows.iter().map(|r| r.route.as_str()).collect();
    assert_eq!(routes, ["/users/{id}", "/users"]);
    assert_eq!(rows[0].target_id, Some(member_id.to_string()));
}

#[sqlx::test]
async fn test_log_is_admin_only_and_filters(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let (admin, member_id, email) = admin_and_member(&app, &pool).await;
    let (member, _, _) = setup_user_token(&pool, Role::User).await;
    request(
        &app,
        "POST",
        "/auth/login",
        None,
        Some(json!({"email": email, "password": "wrong-password"})),
    )
    .await;

    let (status, _) = request(&app, "GET", "/audit", Some(&member), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // The member's events: created by the admin and the failed sign-in, both targeting them
    let (status, page) = request(
        &app,
        "GET",
        &format!("/audit?person={member_id}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{page}");
    assert_eq!(page["total"], 2, "{page}");
    assert_eq!(page["events"][0]["route"], "/auth/login");
    assert_eq!(page["events"][0]["target_label"], "Member");
    // The admin created the account
    assert!(page["events"][1]["actor"]["id"].is_string(), "{page}");
    assert_eq!(page["events"][1]["route"], "/users");

    let (_, failed) = request(&app, "GET", "/audit?failed=true", Some(&admin), None).await;
    assert_eq!(failed["total"], 2, "{failed}"); // the sign-in and the member's 403 above
    assert!(
        failed["events"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e["status"].as_i64().unwrap() >= 400)
    );

    // Reading the log is recorded too
    let reads: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM audit_events WHERE route = '/audit'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(reads, 3);
}

#[sqlx::test]
async fn test_old_events_are_purged(pool: PgPool) {
    sqlx::query(
        "INSERT INTO audit_events (at, method, route, status) VALUES \
         (now() - interval '366 days', 'POST', '/old', 200), (now(), 'POST', '/new', 200)",
    )
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(audit_db::purge_old_events(&pool).await.unwrap(), 1);
    let left: Vec<String> = sqlx::query_scalar("SELECT route FROM audit_events")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(left, ["/new"]);
}

#[sqlx::test]
async fn test_request_succeeds_when_recording_fails(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let admin = setup_admin_token(&pool).await;
    sqlx::query("ALTER TABLE audit_events RENAME TO audit_events_gone")
        .execute(&pool)
        .await
        .unwrap();
    let (status, _) = request(
        &app,
        "POST",
        "/groups",
        Some(&admin),
        Some(json!({"name": "Still works"})),
    )
    .await;
    assert!(status.is_success(), "{status}");
}
