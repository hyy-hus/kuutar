mod common;

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use common::{setup_admin_token, setup_user_token, test_config};
use kuutar::{app, domains::users::models::Role};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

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
        .header("x-forwarded-for", "203.0.113.7")
        .header(
            header::USER_AGENT,
            "Mozilla/5.0 (X11; Linux x86_64) Firefox/140.0",
        );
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

fn report(message: &str) -> Value {
    json!({
        "message": message,
        "context": { "href": "/reservations/create?resource=abc", "locale": "fi" }
    })
}

#[sqlx::test]
async fn guests_and_users_can_report_and_admins_list(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let admin = setup_admin_token(&pool).await;
    let (user, user_id, _) = setup_user_token(&pool, Role::User).await;

    let (status, _) = request(
        &app,
        "POST",
        "/feedback/bug-reports",
        None,
        Some(report("Guest problem")),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let mut body = report("  Calendar shows the wrong week  ");
    body["wants_reply"] = json!(true);
    body["reply_email"] = json!("reply@example.test");
    let (status, _) = request(
        &app,
        "POST",
        "/feedback/bug-reports",
        Some(&user),
        Some(body),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, page) = request(&app, "GET", "/feedback/bug-reports", Some(&admin), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(page["total"], 2);
    let items = page["items"].as_array().unwrap();
    // Newest first, message trimmed, page taken from the context
    assert_eq!(items[0]["message"], "Calendar shows the wrong week");
    assert_eq!(items[0]["user_id"], json!(user_id));
    assert_eq!(items[0]["reply_email"], "reply@example.test");
    assert_eq!(items[0]["page"], "/reservations/create?resource=abc");
    assert_eq!(items[1]["user_id"], Value::Null);

    let id = items[0]["id"].as_str().unwrap();
    let (status, detail) = request(
        &app,
        "GET",
        &format!("/feedback/bug-reports/{id}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(detail["context"]["locale"], "fi");
    assert!(detail["user_agent"].as_str().unwrap().contains("Firefox"));

    let (_, page) = request(
        &app,
        "GET",
        "/feedback/bug-reports?status=all&q=wrong%20week",
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(page["total"], 1);
}

#[sqlx::test]
async fn reports_are_validated(pool: PgPool) {
    let app = app(pool, test_config());

    let (status, _) = request(
        &app,
        "POST",
        "/feedback/bug-reports",
        None,
        Some(report("   ")),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    let mut body = report("Needs an answer");
    body["wants_reply"] = json!(true);
    let (status, _) = request(
        &app,
        "POST",
        "/feedback/bug-reports",
        None,
        Some(body.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    body["reply_email"] = json!("not-an-email");
    let (status, _) = request(&app, "POST", "/feedback/bug-reports", None, Some(body)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    let mut body = report("Odd context");
    body["context"] = json!("just a string");
    let (status, _) = request(&app, "POST", "/feedback/bug-reports", None, Some(body)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[sqlx::test]
async fn guests_are_rate_limited_by_ip(pool: PgPool) {
    let app = app(pool, test_config());
    for i in 0..5 {
        let (status, _) = request(
            &app,
            "POST",
            "/feedback/bug-reports",
            None,
            Some(report(&format!("Report {i}"))),
        )
        .await;
        assert_eq!(status, StatusCode::NO_CONTENT);
    }
    let (status, _) = request(
        &app,
        "POST",
        "/feedback/bug-reports",
        None,
        Some(report("One too many")),
    )
    .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
}

#[sqlx::test]
async fn only_admins_read_and_handle_reports(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let admin = setup_admin_token(&pool).await;
    let (user, _, _) = setup_user_token(&pool, Role::User).await;
    request(
        &app,
        "POST",
        "/feedback/bug-reports",
        Some(&user),
        Some(report("Broken")),
    )
    .await;

    let (status, _) = request(&app, "GET", "/feedback/bug-reports", Some(&user), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = request(&app, "GET", "/feedback/bug-reports", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (_, counts) = request(&app, "GET", "/feedback/counts", Some(&user), None).await;
    assert_eq!(counts["bug_reports_open"], 0);
    let (_, counts) = request(&app, "GET", "/feedback/counts", Some(&admin), None).await;
    assert_eq!(counts["bug_reports_open"], 1);

    let (_, page) = request(&app, "GET", "/feedback/bug-reports", Some(&admin), None).await;
    let id = page["items"][0]["id"].as_str().unwrap().to_string();
    let uri = format!("/feedback/bug-reports/{id}");

    let (status, _) = request(
        &app,
        "PATCH",
        &uri,
        Some(&user),
        Some(json!({ "handled": true })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, detail) = request(
        &app,
        "PATCH",
        &uri,
        Some(&admin),
        Some(json!({ "handled": true, "admin_notes": " Fixed in 0.9.1 " })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(detail["handled_at"].is_string());
    assert!(detail["handled_by"].is_string());
    assert_eq!(detail["admin_notes"], "Fixed in 0.9.1");

    // Open list is now empty, the handled list has it
    let (_, page) = request(&app, "GET", "/feedback/bug-reports", Some(&admin), None).await;
    assert_eq!(page["total"], 0);
    let (_, page) = request(
        &app,
        "GET",
        "/feedback/bug-reports?status=handled",
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(page["total"], 1);
    let (_, counts) = request(&app, "GET", "/feedback/counts", Some(&admin), None).await;
    assert_eq!(counts["bug_reports_open"], 0);

    // Notes alone keep the state; reopening clears who handled it
    let (_, detail) = request(
        &app,
        "PATCH",
        &uri,
        Some(&admin),
        Some(json!({ "admin_notes": "" })),
    )
    .await;
    assert!(detail["handled_at"].is_string());
    assert_eq!(detail["admin_notes"], Value::Null);
    let (_, detail) = request(
        &app,
        "PATCH",
        &uri,
        Some(&admin),
        Some(json!({ "handled": false })),
    )
    .await;
    assert_eq!(detail["handled_at"], Value::Null);
    assert_eq!(detail["handled_by"], Value::Null);

    let (status, _) = request(
        &app,
        "PATCH",
        "/feedback/bug-reports/00000000-0000-0000-0000-000000000000",
        Some(&admin),
        Some(json!({ "handled": true })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
