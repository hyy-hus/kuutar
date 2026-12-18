mod common;

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use chrono::{DateTime, Duration, SubsecRound, Utc};
use common::{setup_user_in_group, setup_user_token, test_config};
use http_body_util::BodyExt;
use kuutar::{
    app,
    domains::{
        auth::password::hash_password,
        privacy::inactivity::{self, WARNING_DAYS},
        users::models::Role,
    },
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

fn utc(s: &str) -> DateTime<Utc> {
    s.parse().unwrap()
}

struct Account {
    last_seen_at: DateTime<Utc>,
    warned_at: Option<DateTime<Utc>>,
    anonymized: bool,
    email: String,
}

async fn account(pool: &PgPool, id: Uuid) -> Account {
    let row: (DateTime<Utc>, Option<DateTime<Utc>>, bool, String) = sqlx::query_as(
        "SELECT last_seen_at, inactivity_warned_at, anonymized_at IS NOT NULL, email \
         FROM users WHERE id = $1",
    )
    .bind(id)
    .fetch_one(pool)
    .await
    .unwrap();
    Account {
        last_seen_at: row.0,
        warned_at: row.1,
        anonymized: row.2,
        email: row.3,
    }
}

async fn set_seen(
    pool: &PgPool,
    id: Uuid,
    last_seen: DateTime<Utc>,
    warned: Option<DateTime<Utc>>,
) {
    sqlx::query("UPDATE users SET last_seen_at = $2, inactivity_warned_at = $3 WHERE id = $1")
        .bind(id)
        .bind(last_seen)
        .bind(warned)
        .execute(pool)
        .await
        .unwrap();
}

async fn post(app: &axum::Router, uri: &str, bearer: Option<&str>, body: Value) -> Value {
    let mut req = Request::builder()
        .method("POST")
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json");
    if let Some(b) = bearer {
        req = req.header(header::AUTHORIZATION, b);
    }
    let res = app
        .clone()
        .oneshot(req.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    serde_json::from_slice(&res.into_body().collect().await.unwrap().to_bytes()).unwrap()
}

#[sqlx::test]
async fn signing_in_counts_as_activity_but_impersonation_does_not(pool: PgPool) {
    let (admin, _, group_id) = setup_user_token(&pool, Role::Admin).await;
    let (_, user_id) = setup_user_in_group(&pool, Role::User, group_id).await;
    let email = account(&pool, user_id).await.email;
    sqlx::query("UPDATE users SET password_hash = $2 WHERE id = $1")
        .bind(user_id)
        .bind(hash_password("correct horse battery").unwrap())
        .execute(&pool)
        .await
        .unwrap();
    let app = app(pool.clone(), test_config());
    let long_ago = utc("2024-01-01T00:00:00Z");

    // An admin acting as the user leaves the clock alone
    set_seen(&pool, user_id, long_ago, Some(long_ago)).await;
    post(
        &app,
        &format!("/auth/impersonate/{user_id}"),
        Some(&admin),
        json!({}),
    )
    .await;
    let after = account(&pool, user_id).await;
    assert_eq!(after.last_seen_at, long_ago);
    assert_eq!(after.warned_at, Some(long_ago));

    // Signing in moves it and cancels the warning
    let tokens = post(
        &app,
        "/auth/login",
        None,
        json!({"email": email, "password": "correct horse battery"}),
    )
    .await;
    let after = account(&pool, user_id).await;
    assert!(after.last_seen_at > Utc::now() - Duration::minutes(1));
    assert_eq!(after.warned_at, None);

    // So does a refresh, but at most once a day
    let yesterday = Utc::now() - Duration::hours(25);
    set_seen(&pool, user_id, yesterday, None).await;
    let tokens = post(
        &app,
        "/auth/refresh",
        None,
        json!({"refresh_token": tokens["refresh_token"]}),
    )
    .await;
    let refreshed = account(&pool, user_id).await.last_seen_at;
    assert!(refreshed > yesterday + Duration::hours(24));
    let earlier_today = (Utc::now() - Duration::hours(2)).trunc_subsecs(6);
    set_seen(&pool, user_id, earlier_today, None).await;
    post(
        &app,
        "/auth/refresh",
        None,
        json!({"refresh_token": tokens["refresh_token"]}),
    )
    .await;
    assert_eq!(account(&pool, user_id).await.last_seen_at, earlier_today);
}

#[sqlx::test]
async fn warning_then_anonymization_after_three_years(pool: PgPool) {
    let (_, admin_id, group_id) = setup_user_token(&pool, Role::Admin).await;
    let (_, user_id) = setup_user_in_group(&pool, Role::User, group_id).await;
    let (_, recent_id) = setup_user_in_group(&pool, Role::User, group_id).await;
    let last_seen = utc("2027-03-01T10:00:00Z");
    for id in [admin_id, user_id] {
        set_seen(&pool, id, last_seen, None).await;
    }
    set_seen(&pool, recent_id, utc("2028-06-01T10:00:00Z"), None).await;

    // Not yet within 30 days of the three years
    let too_early = utc("2030-01-29T10:00:00Z");
    assert!(
        inactivity::claim_due_warnings(&pool, too_early)
            .await
            .unwrap()
            .is_empty()
    );

    // 30 days before: the user is warned once; the admin never
    let warn_at = utc("2030-01-31T10:00:00Z");
    assert_eq!(
        inactivity::claim_due_warnings(&pool, warn_at)
            .await
            .unwrap(),
        vec![user_id]
    );
    assert!(
        inactivity::claim_due_warnings(&pool, warn_at)
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(account(&pool, user_id).await.warned_at, Some(warn_at));

    // Three years have passed, but the warning is not 30 days old yet
    let three_years = utc("2030-03-01T12:00:00Z");
    assert_eq!(
        inactivity::anonymize_inactive(&pool, three_years)
            .await
            .unwrap(),
        0
    );

    let due = warn_at + Duration::days(WARNING_DAYS);
    assert_eq!(inactivity::anonymize_inactive(&pool, due).await.unwrap(), 1);
    assert!(account(&pool, user_id).await.anonymized);
    assert!(!account(&pool, admin_id).await.anonymized);
    assert!(!account(&pool, recent_id).await.anonymized);
    // Idempotent
    assert_eq!(inactivity::anonymize_inactive(&pool, due).await.unwrap(), 0);
}

#[sqlx::test]
async fn deleted_accounts_need_no_warning_and_booked_ones_are_kept(pool: PgPool) {
    let (_, _, group_id) = setup_user_token(&pool, Role::Admin).await;
    let (_, deleted_id) = setup_user_in_group(&pool, Role::User, group_id).await;
    let (_, booked_id) = setup_user_in_group(&pool, Role::User, group_id).await;
    let last_seen = utc("2027-03-01T10:00:00Z");
    let now = utc("2030-06-01T10:00:00Z");
    set_seen(&pool, deleted_id, last_seen, None).await;
    set_seen(&pool, booked_id, last_seen, None).await;
    sqlx::query("UPDATE users SET deleted_at = $2 WHERE id = $1")
        .bind(deleted_id)
        .bind(utc("2027-04-01T10:00:00Z"))
        .execute(&pool)
        .await
        .unwrap();

    // Someone booked for this account: it is in use, so no warning and no anonymizing
    let collection: Uuid =
        sqlx::query_scalar("INSERT INTO collections (name) VALUES ('C') RETURNING id")
            .fetch_one(&pool)
            .await
            .unwrap();
    let resource: Uuid = sqlx::query_scalar(
        "INSERT INTO resources (collection_id, name) VALUES ($1, 'R') RETURNING id",
    )
    .bind(collection)
    .fetch_one(&pool)
    .await
    .unwrap();
    let reservation: Uuid = sqlx::query_scalar(
        "INSERT INTO reservations (user_id, title, status) VALUES ($1, 'Ahead', 'confirmed') \
         RETURNING id",
    )
    .bind(booked_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO occurrences (reservation_id, resource_id, start_time, end_time) \
         VALUES ($1, $2, $3, $4)",
    )
    .bind(reservation)
    .bind(resource)
    .bind(now + Duration::days(10))
    .bind(now + Duration::days(10) + Duration::hours(2))
    .execute(&pool)
    .await
    .unwrap();

    // The deleted account is not warned (it can't sign in), but goes when its time is up
    assert!(
        inactivity::claim_due_warnings(&pool, now)
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(inactivity::anonymize_inactive(&pool, now).await.unwrap(), 1);
    assert!(account(&pool, deleted_id).await.anonymized);
    assert!(!account(&pool, booked_id).await.anonymized);
    assert_eq!(account(&pool, booked_id).await.warned_at, None);
}
