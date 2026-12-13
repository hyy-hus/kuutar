mod common;

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use common::{setup_admin_token, setup_user_token, test_config};
use kuutar::{
    app,
    domains::{auth::jwt, users::models::Role},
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

/// Gives `user_id` a confirmed reservation that ended yesterday
async fn give_past_reservation(pool: &PgPool, user_id: Uuid) {
    let collection_id: Uuid =
        sqlx::query_scalar("INSERT INTO collections (name) VALUES ($1) RETURNING id")
            .bind(format!("Collection {}", Uuid::new_v4()))
            .fetch_one(pool)
            .await
            .unwrap();
    let resource_id: Uuid = sqlx::query_scalar(
        "INSERT INTO resources (collection_id, name) VALUES ($1, 'Room') RETURNING id",
    )
    .bind(collection_id)
    .fetch_one(pool)
    .await
    .unwrap();
    let reservation_id: Uuid = sqlx::query_scalar(
        "INSERT INTO reservations (user_id, title, status) VALUES ($1, 'Past', 'confirmed') RETURNING id",
    )
    .bind(user_id)
    .fetch_one(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO occurrences (reservation_id, resource_id, start_time, end_time) \
         VALUES ($1, $2, now() - interval '26 hours', now() - interval '24 hours')",
    )
    .bind(reservation_id)
    .bind(resource_id)
    .execute(pool)
    .await
    .unwrap();
}

async fn set_percentage(app: &Router, admin: &str, percentage: i16) {
    let (status, _) = request(
        app,
        "PUT",
        "/feedback/settings",
        Some(admin),
        Some(json!({ "survey_percentage": percentage, "survey_cooldown_days": 90 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}

async fn prompt(app: &Router, user: &str) -> bool {
    let (status, body) = request(app, "GET", "/feedback/survey/prompt", Some(user), None).await;
    assert_eq!(status, StatusCode::OK);
    body["show"].as_bool().unwrap()
}

#[sqlx::test]
async fn the_survey_is_off_until_an_admin_sets_a_percentage(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let (user, user_id, _) = setup_user_token(&pool, Role::User).await;
    give_past_reservation(&pool, user_id).await;
    assert!(!prompt(&app, &user).await);

    let (status, _) = request(
        &app,
        "POST",
        "/feedback/survey",
        Some(&user),
        Some(json!({ "rating": 4 })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
}

#[sqlx::test]
async fn only_users_who_have_reserved_are_asked_and_then_not_again(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let admin = setup_admin_token(&pool).await;
    set_percentage(&app, &admin, 100).await;

    let (user, user_id, _) = setup_user_token(&pool, Role::User).await;
    assert!(!prompt(&app, &user).await, "no reservation yet");
    give_past_reservation(&pool, user_id).await;
    assert!(prompt(&app, &user).await);

    let (status, _) = request(
        &app,
        "POST",
        "/feedback/survey",
        Some(&user),
        Some(json!({ "rating": 4, "feedback": "  Works well  ", "suggestions": "   " })),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert!(!prompt(&app, &user).await, "answered");
    let (status, _) = request(
        &app,
        "POST",
        "/feedback/survey",
        Some(&user),
        Some(json!({ "rating": 5 })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);

    // A dismissal starts the cooldown too
    let (other, other_id, _) = setup_user_token(&pool, Role::User).await;
    give_past_reservation(&pool, other_id).await;
    let (status, _) = request(&app, "POST", "/feedback/survey/dismiss", Some(&other), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert!(!prompt(&app, &other).await, "dismissed");

    // After the cooldown both are asked again
    sqlx::query("UPDATE survey_responses SET created_at = now() - interval '91 days'")
        .execute(&pool)
        .await
        .unwrap();
    assert!(prompt(&app, &user).await);
    assert!(prompt(&app, &other).await);

    // The stored answer is trimmed, blank text dropped
    let (_, page) = request(
        &app,
        "GET",
        "/feedback/surveys?status=all",
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(page["total"], 1, "dismissals are not listed");
    assert_eq!(page["items"][0]["feedback"], "Works well");
    assert_eq!(page["items"][0]["suggestions"], Value::Null);
}

#[sqlx::test]
async fn admins_acting_as_a_user_are_not_asked(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let admin = setup_admin_token(&pool).await;
    set_percentage(&app, &admin, 100).await;
    let (_, user_id, _) = setup_user_token(&pool, Role::User).await;
    give_past_reservation(&pool, user_id).await;

    let config = test_config();
    let token = jwt::encode_jwt_for_session(
        user_id,
        Role::User,
        Some(Uuid::new_v4()),
        Some(Uuid::new_v4()),
        &config.jwt_secret,
        900,
    )
    .unwrap();
    let as_user = format!("Bearer {token}");
    assert!(!prompt(&app, &as_user).await);
    let (status, _) = request(
        &app,
        "POST",
        "/feedback/survey",
        Some(&as_user),
        Some(json!({ "rating": 3 })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn admins_read_summarize_and_mark_answers(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let admin = setup_admin_token(&pool).await;
    set_percentage(&app, &admin, 100).await;

    let mut users = vec![];
    for (rating, text) in [
        (5, Some("Great")),
        (4, None),
        (2, Some("Hard to find rooms")),
    ] {
        let (user, user_id, _) = setup_user_token(&pool, Role::User).await;
        give_past_reservation(&pool, user_id).await;
        let (status, _) = request(
            &app,
            "POST",
            "/feedback/survey",
            Some(&user),
            Some(json!({ "rating": rating, "feedback": text })),
        )
        .await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        users.push(user);
    }
    let (dismisser, dismisser_id, _) = setup_user_token(&pool, Role::User).await;
    give_past_reservation(&pool, dismisser_id).await;
    request(
        &app,
        "POST",
        "/feedback/survey/dismiss",
        Some(&dismisser),
        None,
    )
    .await;

    // Non-admins see nothing
    for uri in [
        "/feedback/surveys",
        "/feedback/surveys/summary",
        "/feedback/settings",
    ] {
        let (status, _) = request(&app, "GET", uri, Some(&users[0]), None).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{uri}");
    }

    let (status, summary) =
        request(&app, "GET", "/feedback/surveys/summary", Some(&admin), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(summary["answered"], 3);
    assert_eq!(summary["dismissed"], 1);
    assert!((summary["average"].as_f64().unwrap() - 11.0 / 3.0).abs() < 1e-9);
    assert_eq!(summary["distribution"], json!([0, 1, 0, 1, 1]));

    let (_, counts) = request(&app, "GET", "/feedback/counts", Some(&admin), None).await;
    assert_eq!(counts["surveys_unread"], 2, "only answers with text count");

    let (_, page) = request(
        &app,
        "GET",
        "/feedback/surveys?has_text=true&max_rating=3",
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(page["total"], 1);
    assert_eq!(page["items"][0]["feedback"], "Hard to find rooms");
    let id = page["items"][0]["id"].as_str().unwrap().to_string();

    let (status, item) = request(
        &app,
        "PATCH",
        &format!("/feedback/surveys/{id}"),
        Some(&admin),
        Some(json!({ "handled": true })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(item["handled_at"].is_string());
    let (_, counts) = request(&app, "GET", "/feedback/counts", Some(&admin), None).await;
    assert_eq!(counts["surveys_unread"], 1);
    let (_, page) = request(
        &app,
        "GET",
        "/feedback/surveys?q=hard%20to",
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(page["total"], 0, "the read one left the open list");
}

#[sqlx::test]
async fn invalid_input_is_rejected(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let admin = setup_admin_token(&pool).await;
    let (status, _) = request(
        &app,
        "PUT",
        "/feedback/settings",
        Some(&admin),
        Some(json!({ "survey_percentage": 101, "survey_cooldown_days": 90 })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (_, settings) = request(&app, "GET", "/feedback/settings", Some(&admin), None).await;
    assert_eq!(
        settings,
        json!({ "survey_percentage": 0, "survey_cooldown_days": 90 })
    );

    set_percentage(&app, &admin, 100).await;
    let (user, user_id, _) = setup_user_token(&pool, Role::User).await;
    give_past_reservation(&pool, user_id).await;
    let (status, _) = request(
        &app,
        "POST",
        "/feedback/survey",
        Some(&user),
        Some(json!({ "rating": 6 })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    let (status, _) = request(
        &app,
        "GET",
        "/feedback/surveys/summary?from=2026-12-10T00:00:00Z&to=2026-12-01T00:00:00Z",
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}
