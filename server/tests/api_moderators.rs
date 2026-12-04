mod common;

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use chrono::{Duration, Utc};
use common::{create_group, setup_user_in_group, setup_user_token, test_config};
use kuutar::{app, domains::users::models::Role};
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

async fn insert_collection(pool: &PgPool, name: &str) -> Uuid {
    sqlx::query_scalar("INSERT INTO collections (name) VALUES ($1) RETURNING id")
        .bind(name)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn insert_resource(pool: &PgPool, collection_id: Uuid, name: &str) -> Uuid {
    sqlx::query_scalar("INSERT INTO resources (collection_id, name) VALUES ($1, $2) RETURNING id")
        .bind(collection_id)
        .bind(name)
        .fetch_one(pool)
        .await
        .unwrap()
}

/// A pending request with contact details, on `resources`, a few days ahead
async fn insert_request(pool: &PgPool, user_id: Uuid, title: &str, resources: &[Uuid]) -> Uuid {
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO reservations (user_id, title, status, contact_email)
         VALUES ($1, $2, 'pending', 'requester@example.test') RETURNING id",
    )
    .bind(user_id)
    .bind(title)
    .fetch_one(pool)
    .await
    .unwrap();
    let start = Utc::now() + Duration::days(3);
    for resource in resources {
        sqlx::query(
            "INSERT INTO occurrences (reservation_id, resource_id, start_time, end_time)
             VALUES ($1, $2, $3, $4)",
        )
        .bind(id)
        .bind(resource)
        .bind(start)
        .bind(start + Duration::hours(1))
        .execute(pool)
        .await
        .unwrap();
    }
    id
}

struct Env {
    app: Router,
    admin: String,
    moderator: String,
    moderator_id: Uuid,
    requester: String,
    hall: Uuid,
    sauna: Uuid,
    van: Uuid,
    venues: Uuid,
    own: Uuid,
    mixed: Uuid,
    elsewhere: Uuid,
}

/// Venues (hall, sauna) and Vehicles (van); the moderator moderates the hall only
async fn setup(pool: PgPool) -> Env {
    let (admin, _, _) = setup_user_token(&pool, Role::Admin).await;
    let (moderator, moderator_id, _) = setup_user_token(&pool, Role::User).await;
    let (requester, requester_id, _) = setup_user_token(&pool, Role::User).await;
    let venues = insert_collection(&pool, "Venues").await;
    let vehicles = insert_collection(&pool, "Vehicles").await;
    let hall = insert_resource(&pool, venues, "Hall").await;
    let sauna = insert_resource(&pool, venues, "Sauna").await;
    let van = insert_resource(&pool, vehicles, "Van").await;
    let own = insert_request(&pool, requester_id, "Hall party", &[hall]).await;
    let mixed = insert_request(&pool, requester_id, "Hall and sauna", &[hall, sauna]).await;
    let elsewhere = insert_request(&pool, requester_id, "Van trip", &[van]).await;
    let app = app(pool, test_config());

    let (status, json) = request(
        &app,
        "PATCH",
        &format!("/resources/{hall}"),
        Some(&admin),
        Some(json!({ "moderator_user_ids": [moderator_id] })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");

    Env {
        app,
        admin,
        moderator,
        moderator_id,
        requester,
        hall,
        sauna,
        van,
        venues,
        own,
        mixed,
        elsewhere,
    }
}

const QUEUE: &str = "/reservations?status=pending&upcoming=true&moderated=true";

fn titles(json: &Value) -> Vec<String> {
    let mut titles: Vec<String> = json
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["title"].as_str().unwrap().to_string())
        .collect();
    titles.sort();
    titles
}

#[sqlx::test]
async fn a_moderator_sees_and_decides_their_resources_requests(pool: PgPool) {
    let env = setup(pool).await;

    let (status, me) = request(&env.app, "GET", "/users/me", Some(&env.moderator), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(me["moderated_resource_ids"], json!([env.hall]));

    // The queue holds what touches the hall, with every occurrence and the contact details
    let (status, json) = request(&env.app, "GET", QUEUE, Some(&env.moderator), None).await;
    assert_eq!(status, StatusCode::OK, "{json}");
    assert_eq!(titles(&json), vec!["Hall and sauna", "Hall party"]);
    let mixed = json
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["title"] == "Hall and sauna")
        .unwrap();
    assert_eq!(mixed["occurrences"].as_array().unwrap().len(), 2);
    assert_eq!(mixed["contact_email"], "requester@example.test");

    // Approve, then reject, their own resource's request
    let (status, json) = request(
        &env.app,
        "PATCH",
        &format!("/reservations/{}", env.own),
        Some(&env.moderator),
        Some(json!({ "status": "confirmed", "admin_notes": "Keys at the desk" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    assert_eq!(json["status"], "confirmed");
    assert_eq!(json["admin_notes"], "Keys at the desk");
    let (status, json) = request(
        &env.app,
        "POST",
        &format!("/reservations/{}/cancel", env.own),
        Some(&env.moderator),
        Some(json!({ "reason": "Double booked" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    assert_eq!(json["status"], "cancelled");
}

#[sqlx::test]
async fn a_moderator_cannot_decide_beyond_their_resources(pool: PgPool) {
    let env = setup(pool).await;
    let approve = json!({ "status": "confirmed" });

    // The sauna is not theirs, so the mixed request waits for an admin; the van is not theirs
    for id in [env.mixed, env.elsewhere] {
        let (status, _) = request(
            &env.app,
            "PATCH",
            &format!("/reservations/{id}"),
            Some(&env.moderator),
            Some(approve.clone()),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        let (status, _) = request(
            &env.app,
            "POST",
            &format!("/reservations/{id}/cancel"),
            Some(&env.moderator),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }

    // Deciding is not editing: what was asked for stays the requester's
    let (status, json) = request(
        &env.app,
        "PATCH",
        &format!("/reservations/{}", env.own),
        Some(&env.moderator),
        Some(json!({ "title": "Renamed" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(
        json["error"].as_str().unwrap().contains("Moderaattori"),
        "{json}"
    );

    // The van's request is not in their queue, and they get nothing without `moderated`
    let (_, json) = request(&env.app, "GET", QUEUE, Some(&env.moderator), None).await;
    assert!(!titles(&json).contains(&"Van trip".to_string()));
    let (status, _) = request(
        &env.app,
        "GET",
        "/reservations?status=pending",
        Some(&env.moderator),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let _ = env.van;
}

#[sqlx::test]
async fn group_and_collection_moderators_cover_every_resource_inside(pool: PgPool) {
    let env = setup(pool.clone()).await;
    let crew = create_group(&pool).await;
    let (member, _) = setup_user_in_group(&pool, Role::User, crew).await;

    let (status, json) = request(
        &env.app,
        "PATCH",
        &format!("/collections/{}", env.venues),
        Some(&env.admin),
        Some(json!({ "moderator_group_ids": [crew] })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");

    // Hall and sauna are both in Venues, so the group member decides the mixed request
    let (status, json) = request(
        &env.app,
        "PATCH",
        &format!("/reservations/{}", env.mixed),
        Some(&member),
        Some(json!({ "status": "confirmed" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");

    let (status, json) = request(
        &env.app,
        "GET",
        &format!("/collections/{}/moderators", env.venues),
        Some(&env.admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json, json!({ "user_ids": [], "group_ids": [crew] }));
    let _ = env.sauna;
}

#[sqlx::test]
async fn removing_an_assignment_takes_effect_at_once(pool: PgPool) {
    let env = setup(pool).await;
    let (status, json) = request(
        &env.app,
        "GET",
        &format!("/resources/{}/moderators", env.hall),
        Some(&env.admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["user_ids"], json!([env.moderator_id]));

    request(
        &env.app,
        "PATCH",
        &format!("/resources/{}", env.hall),
        Some(&env.admin),
        Some(json!({ "moderator_user_ids": [] })),
    )
    .await;

    // Same access token: moderation is read per request, not from the token
    let (status, _) = request(&env.app, "GET", QUEUE, Some(&env.moderator), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = request(
        &env.app,
        "PATCH",
        &format!("/reservations/{}", env.own),
        Some(&env.moderator),
        Some(json!({ "status": "confirmed" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn plain_users_get_no_moderation_access(pool: PgPool) {
    let env = setup(pool).await;
    for uri in [QUEUE, "/reservations?status=pending"] {
        let (status, _) = request(&env.app, "GET", uri, Some(&env.requester), None).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{uri}");
    }
    let (status, _) = request(
        &env.app,
        "GET",
        &format!("/resources/{}/moderators", env.hall),
        Some(&env.requester),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // The requester still sees their own request's details, without the admin notes
    let (status, json) = request(
        &env.app,
        "GET",
        &format!("/reservations/{}", env.own),
        Some(&env.requester),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["contact_email"], "requester@example.test");
}

#[sqlx::test]
async fn moderators_see_the_hidden_resources_they_moderate(pool: PgPool) {
    let env = setup(pool.clone()).await;
    sqlx::query("UPDATE resources SET is_public = FALSE WHERE id = $1")
        .bind(env.hall)
        .execute(&pool)
        .await
        .unwrap();

    let (_, json) = request(&env.app, "GET", "/resources", Some(&env.moderator), None).await;
    assert!(
        json.as_array()
            .unwrap()
            .iter()
            .any(|r| r["id"] == json!(env.hall))
    );
    let (status, _) = request(
        &env.app,
        "GET",
        &format!("/resources/{}", env.hall),
        Some(&env.moderator),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // Everyone else still doesn't see it
    let (status, _) = request(
        &env.app,
        "GET",
        &format!("/resources/{}", env.hall),
        Some(&env.requester),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
