mod common;

use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use common::test_config;
use kuutar::{
    app,
    domains::{auth::jwt::encode_jwt, users::models::Role},
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

/// Helper to seed a test group, a user, and generate a valid JWT access token
async fn setup_authenticated_user(pool: &PgPool) -> (Uuid, Uuid, String) {
    let config = test_config();

    let group = sqlx::query!(
        "INSERT INTO groups (name) VALUES ($1) RETURNING id",
        format!("Test Group {}", Uuid::new_v4())
    )
    .fetch_one(pool)
    .await
    .unwrap();

    let user = sqlx::query!(
        r#"
        WITH u AS (
            INSERT INTO users (email, password_hash, role)
            VALUES ($2, $3, 'admin'::user_role)
            RETURNING id, role
        ), m AS (INSERT INTO user_groups (user_id, group_id) SELECT id, $1 FROM u)
        SELECT id AS "id!", role AS "role!: Role" FROM u
        "#,
        group.id,
        format!("admin_{}@example.com", Uuid::new_v4()),
        "fake_hashed_password"
    )
    .fetch_one(pool)
    .await
    .unwrap();

    let token = encode_jwt(
        user.id,
        user.role,
        &config.jwt_secret,
        config.jwt_expiration_seconds,
    )
    .unwrap();

    (user.id, group.id, token)
}

#[sqlx::test]
async fn test_get_me_success(pool: PgPool) {
    let (user_id, _group_id, token) = setup_authenticated_user(&pool).await;
    let app = app(pool, test_config());

    let response = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/users/me")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);

    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let json: Value = serde_json::from_slice(&body).unwrap();

    assert_eq!(json["id"], user_id.to_string());
    assert_eq!(json["role"], "admin");
}

#[sqlx::test]
async fn test_get_me_unauthorized_without_token(pool: PgPool) {
    let app = app(pool, test_config());

    let response = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/users/me")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn test_list_users(pool: PgPool) {
    let (_user_id, _group_id, token) = setup_authenticated_user(&pool).await;
    let app = app(pool, test_config());

    let response = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/users")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);

    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let json: Value = serde_json::from_slice(&body).unwrap();

    assert!(json.as_array().unwrap().len() >= 1);
}

#[sqlx::test]
async fn test_create_user(pool: PgPool) {
    let (_user_id, group_id, token) = setup_authenticated_user(&pool).await;
    let app = app(pool, test_config());

    let payload = json!({
        "group_ids": [group_id],
        "name": "Test User",
        "email": "new_created_user@example.com",
        "password": "Password123!"
    });

    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/users")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::CREATED);

    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let json: Value = serde_json::from_slice(&body).unwrap();

    assert_eq!(json["email"], "new_created_user@example.com");
    assert_eq!(json["role"], "user");
    assert_eq!(json["language"], "fi");
}

#[sqlx::test]
async fn test_create_user_with_language(pool: PgPool) {
    let (_user_id, group_id, token) = setup_authenticated_user(&pool).await;
    let app = app(pool, test_config());

    for (language, expected) in [
        ("sv", StatusCode::CREATED),
        ("xx", StatusCode::UNPROCESSABLE_ENTITY),
    ] {
        let payload = json!({
            "group_ids": [group_id],
            "name": "Lang User",
            "email": format!("lang_{language}@example.com"),
            "password": "Password123!",
            "language": language
        });

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/users")
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(payload.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), expected);
        if expected == StatusCode::CREATED {
            let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
            let json: Value = serde_json::from_slice(&body).unwrap();
            assert_eq!(json["language"], language);
        }
    }
}

#[sqlx::test]
async fn test_update_me(pool: PgPool) {
    let (_user_id, _group_id, token) = setup_authenticated_user(&pool).await;
    let app = app(pool, test_config());

    let payload = json!({
        "email": "updated_my_email@example.com"
    });

    let response = app
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri("/users/me")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);

    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let json: Value = serde_json::from_slice(&body).unwrap();

    assert_eq!(json["email"], "updated_my_email@example.com");
}

#[sqlx::test]
async fn test_update_me_ignores_group_and_saves_contact_defaults(pool: PgPool) {
    let (_user_id, group_id, token) = setup_authenticated_user(&pool).await;
    let other_group_id: Uuid =
        sqlx::query_scalar!("INSERT INTO groups (name) VALUES ('Other group') RETURNING id")
            .fetch_one(&pool)
            .await
            .unwrap();
    let app = app(pool, test_config());

    let payload = json!({
        "group_ids": [other_group_id],
        "default_contact_person": "Pat Contact",
        "default_contact_phone": "+358401234567"
    });

    let response = app
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri("/users/me")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);

    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let json: Value = serde_json::from_slice(&body).unwrap();

    assert_eq!(json["group_ids"], json!([group_id]));
    assert_eq!(json["default_contact_person"], "Pat Contact");
    assert_eq!(json["default_contact_phone"], "+358401234567");
}

#[sqlx::test]
async fn test_delete_me(pool: PgPool) {
    let (user_id, _group_id, token) = setup_authenticated_user(&pool).await;
    let app = app(pool.clone(), test_config());

    let response = app
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri("/users/me")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    // Verify user is soft-deleted in database
    let deleted_user = sqlx::query!("SELECT deleted_at FROM users WHERE id = $1", user_id)
        .fetch_one(&pool)
        .await
        .unwrap();

    assert!(deleted_user.deleted_at.is_some());
}

#[sqlx::test]
async fn test_get_user_by_id_success(pool: PgPool) {
    let (user_id, _group_id, token) = setup_authenticated_user(&pool).await;
    let app = app(pool, test_config());

    let response = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/users/{user_id}"))
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);

    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let json: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["id"], user_id.to_string());
}

#[sqlx::test]
async fn test_get_user_by_id_not_found(pool: PgPool) {
    let (_user_id, _group_id, token) = setup_authenticated_user(&pool).await;
    let app = app(pool, test_config());
    let missing_id = Uuid::new_v4();

    let response = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/users/{missing_id}"))
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn test_update_user_by_id_success(pool: PgPool) {
    let (user_id, _group_id, token) = setup_authenticated_user(&pool).await;
    let app = app(pool, test_config());

    let payload = json!({
        "email": "updated_by_id@example.com"
    });

    let response = app
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri(format!("/users/{user_id}"))
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);

    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let json: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["email"], "updated_by_id@example.com");
}

#[sqlx::test]
async fn test_update_user_by_id_not_found(pool: PgPool) {
    let (_user_id, _group_id, token) = setup_authenticated_user(&pool).await;
    let app = app(pool, test_config());
    let missing_id = Uuid::new_v4();

    let payload = json!({
        "email": "ghost@example.com"
    });

    let response = app
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri(format!("/users/{missing_id}"))
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn test_delete_user_by_id_success(pool: PgPool) {
    let (_admin_id, group_id, token) = setup_authenticated_user(&pool).await;

    // Create a target user to delete
    let target_user = sqlx::query!(
        r#"WITH u AS (INSERT INTO users (email, password_hash) VALUES ($2, $3) RETURNING id),
           m AS (INSERT INTO user_groups (user_id, group_id) SELECT id, $1 FROM u)
           SELECT id AS "id!" FROM u"#,
        group_id,
        "to_be_deleted@example.com",
        "hash"
    )
    .fetch_one(&pool)
    .await
    .unwrap();

    let app = app(pool.clone(), test_config());

    let response = app
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(format!("/users/{}", target_user.id))
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    let db_record = sqlx::query!("SELECT deleted_at FROM users WHERE id = $1", target_user.id)
        .fetch_one(&pool)
        .await
        .unwrap();

    assert!(db_record.deleted_at.is_some());
}

#[sqlx::test]
async fn test_delete_user_by_id_not_found(pool: PgPool) {
    let (_user_id, _group_id, token) = setup_authenticated_user(&pool).await;
    let app = app(pool, test_config());
    let missing_id = Uuid::new_v4();

    let response = app
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(format!("/users/{missing_id}"))
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn test_create_user_validation_error(pool: PgPool) {
    let (_user_id, group_id, token) = setup_authenticated_user(&pool).await;
    let app = app(pool, test_config());

    let payload = json!({
        "group_ids": [group_id],
        "name": "Test User",
        "email": "invalid-email-format",
        "password": "short"
    });

    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/users")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
}

#[sqlx::test]
async fn test_create_user_non_existent_group(pool: PgPool) {
    let (_user_id, _group_id, token) = setup_authenticated_user(&pool).await;
    let app = app(pool, test_config());

    let payload = json!({
        "group_ids": [Uuid::new_v4()],
        "name": "Test User",
        "email": "valid_email@example.com",
        "password": "ValidPassword123"
    });

    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/users")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

#[sqlx::test]
async fn test_update_me_saves_email_preferences(pool: PgPool) {
    let (_user_id, _group_id, token) = setup_authenticated_user(&pool).await;
    let app = app(pool.clone(), test_config());
    let patch = |body: Value| {
        Request::builder()
            .method("PATCH")
            .uri("/users/me")
            .header("Authorization", format!("Bearer {token}"))
            .header("Content-Type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap()
    };

    // Everything is on by default; one change leaves the others as they are
    let response = app
        .clone()
        .oneshot(patch(json!({ "email_reminders": false })))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body: Value =
        serde_json::from_slice(&to_bytes(response.into_body(), usize::MAX).await.unwrap()).unwrap();
    assert_eq!(body["email_reminders"], false);
    assert_eq!(body["email_feedback_requests"], true);
    assert_eq!(body["email_contact_copies"], true);

    let response = app
        .oneshot(patch(
            json!({ "name": "Aino", "email_contact_copies": false }),
        ))
        .await
        .unwrap();
    let body: Value =
        serde_json::from_slice(&to_bytes(response.into_body(), usize::MAX).await.unwrap()).unwrap();
    assert_eq!(body["email_reminders"], false);
    assert_eq!(body["email_contact_copies"], false);
}
