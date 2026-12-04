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

async fn add_member(pool: &PgPool, user_id: Uuid, group_id: Uuid) {
    sqlx::query("INSERT INTO user_groups (user_id, group_id) VALUES ($1, $2)")
        .bind(user_id)
        .bind(group_id)
        .execute(pool)
        .await
        .unwrap();
}

/// A resource seen and reservable only by `group`, auto-confirmed for it
async fn group_room(pool: &PgPool, group: Uuid, name: &str) -> Uuid {
    let collection: Uuid =
        sqlx::query_scalar("INSERT INTO collections (name) VALUES ($1) RETURNING id")
            .bind(format!("{name} collection"))
            .fetch_one(pool)
            .await
            .unwrap();
    let room: Uuid = sqlx::query_scalar(
        "INSERT INTO resources (collection_id, name, is_public, reservation_restricted, auto_confirm)
         VALUES ($1, $2, FALSE, TRUE, TRUE) RETURNING id",
    )
    .bind(collection)
    .bind(name)
    .fetch_one(pool)
    .await
    .unwrap();
    for sql in [
        "INSERT INTO resource_visibility_groups (resource_id, group_id) VALUES ($1, $2)",
        "INSERT INTO resource_groups (resource_id, group_id) VALUES ($1, $2)",
        "INSERT INTO resource_auto_confirm_groups (resource_id, group_id) VALUES ($1, $2)",
    ] {
        sqlx::query(sql)
            .bind(room)
            .bind(group)
            .execute(pool)
            .await
            .unwrap();
    }
    room
}

fn booking(room: Uuid, days: i64) -> Value {
    let start = Utc::now() + Duration::days(days);
    json!({
        "title": "Booking",
        "occurrences": [{ "resource_id": room, "start_time": start, "end_time": start + Duration::hours(1) }]
    })
}

fn names(json: &Value) -> Vec<String> {
    let mut names: Vec<String> = json
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["name"].as_str().unwrap().to_string())
        .collect();
    names.sort();
    names
}

#[sqlx::test]
async fn a_user_in_two_groups_gets_what_both_allow(pool: PgPool) {
    let choir = create_group(&pool).await;
    let band = create_group(&pool).await;
    let (member, member_id) = setup_user_in_group(&pool, Role::User, choir).await;
    add_member(&pool, member_id, band).await;
    let choir_room = group_room(&pool, choir, "Choir room").await;
    let band_room = group_room(&pool, band, "Band room").await;
    let app = app(pool.clone(), test_config());

    // Sees and may reserve both rooms; each confirms at once for its group
    let (_, json) = request(&app, "GET", "/resources", Some(&member), None).await;
    assert_eq!(names(&json), vec!["Band room", "Choir room"]);
    for room in [choir_room, band_room] {
        let (status, json) = request(
            &app,
            "POST",
            "/reservations",
            Some(&member),
            Some(booking(room, 3)),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{json}");
        assert_eq!(json["status"], "confirmed");
    }

    // /users/me lists both groups
    let (_, me) = request(&app, "GET", "/users/me", Some(&member), None).await;
    let mut groups: Vec<String> = me["group_ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g.as_str().unwrap().to_string())
        .collect();
    groups.sort();
    let mut expected = vec![choir.to_string(), band.to_string()];
    expected.sort();
    assert_eq!(groups, expected);
}

#[sqlx::test]
async fn exemptions_rounds_news_and_moderation_follow_any_group(pool: PgPool) {
    let (admin, _, _) = setup_user_token(&pool, Role::Admin).await;
    let choir = create_group(&pool).await;
    let band = create_group(&pool).await;
    let (member, member_id) = setup_user_in_group(&pool, Role::User, choir).await;
    add_member(&pool, member_id, band).await;
    let room = group_room(&pool, choir, "Hall").await;

    // A closure that only the band is exempt from
    let restriction: Uuid =
        sqlx::query_scalar("INSERT INTO restrictions (title) VALUES ('Band week') RETURNING id")
            .fetch_one(&pool)
            .await
            .unwrap();
    let start = Utc::now() + Duration::days(2);
    sqlx::query(
        "INSERT INTO restriction_occurrences (restriction_id, resource_id, start_time, end_time)
         VALUES ($1, $2, $3, $4)",
    )
    .bind(restriction)
    .bind(room)
    .bind(start)
    .bind(start + Duration::days(3))
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO restriction_exemptions (restriction_id, group_id) VALUES ($1, $2)")
        .bind(restriction)
        .bind(band)
        .execute(&pool)
        .await
        .unwrap();

    // News for the band only
    sqlx::query(
        "WITH n AS (INSERT INTO news (title, visibility, published_at)
                    VALUES ('{\"fi\": \"Band news\"}', 'groups', NOW() - INTERVAL '1 hour') RETURNING id)
         INSERT INTO news_visibility_groups (news_id, group_id) SELECT id, $1 FROM n",
    )
    .bind(band)
    .execute(&pool)
    .await
    .unwrap();

    // The band moderates the hall
    sqlx::query("INSERT INTO moderators (resource_id, group_id) VALUES ($1, $2)")
        .bind(room)
        .bind(band)
        .execute(&pool)
        .await
        .unwrap();

    // An open round for the band
    sqlx::query(
        "WITH r AS (INSERT INTO reservation_rounds
                      (name, applications_open_at, applications_close_at, period_start, period_end, max_pending_per_resource)
                    VALUES ('Band round', NOW() - INTERVAL '1 hour', NOW() + INTERVAL '1 hour',
                            NOW() + INTERVAL '1 day', NOW() + INTERVAL '30 days', 2) RETURNING id)
         INSERT INTO reservation_round_groups (round_id, group_id) SELECT id, $1 FROM r",
    )
    .bind(band)
    .execute(&pool)
    .await
    .unwrap();

    let app = app(pool, test_config());

    // Booking the choir's hall during the band's exemption goes through
    let (status, json) = request(
        &app,
        "POST",
        "/reservations",
        Some(&member),
        Some(booking(room, 3)),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{json}");

    let (_, json) = request(&app, "GET", "/news", Some(&member), None).await;
    assert_eq!(json.as_array().unwrap().len(), 1, "{json}");

    let (_, json) = request(&app, "GET", "/rounds/open", Some(&member), None).await;
    assert_eq!(json.as_array().unwrap().len(), 1, "{json}");

    let (_, me) = request(&app, "GET", "/users/me", Some(&member), None).await;
    assert_eq!(me["moderated_resource_ids"], json!([room]));

    // The admin sees nothing odd: one restriction, one round
    let (status, _) = request(&app, "GET", "/rounds", Some(&admin), None).await;
    assert_eq!(status, StatusCode::OK);
}

#[sqlx::test]
async fn a_user_without_groups_gets_public_things_only(pool: PgPool) {
    let choir = create_group(&pool).await;
    let (admin, _, _) = setup_user_token(&pool, Role::Admin).await;
    group_room(&pool, choir, "Choir room").await;
    let app = app(pool.clone(), test_config());

    let (status, json) = request(
        &app,
        "POST",
        "/users",
        Some(&admin),
        Some(json!({
            "name": "Loner",
            "email": "loner@example.test",
            "password": "loner-password",
            "group_ids": []
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{json}");
    assert_eq!(json["group_ids"], json!([]));

    let login = request(
        &app,
        "POST",
        "/auth/login",
        None,
        Some(json!({ "email": "loner@example.test", "password": "loner-password" })),
    )
    .await
    .1;
    let token = format!("Bearer {}", login["access_token"].as_str().unwrap());
    let (_, json) = request(&app, "GET", "/resources", Some(&token), None).await;
    assert_eq!(names(&json), Vec::<String>::new());
}

#[sqlx::test]
async fn changing_groups_applies_without_a_new_token(pool: PgPool) {
    let (admin, _, _) = setup_user_token(&pool, Role::Admin).await;
    let choir = create_group(&pool).await;
    let band = create_group(&pool).await;
    let (member, member_id) = setup_user_in_group(&pool, Role::User, choir).await;
    group_room(&pool, band, "Band room").await;
    let app = app(pool, test_config());

    let (_, json) = request(&app, "GET", "/resources", Some(&member), None).await;
    assert!(names(&json).is_empty());

    let (status, json) = request(
        &app,
        "PATCH",
        &format!("/users/{member_id}"),
        Some(&admin),
        Some(json!({ "group_ids": [choir, band] })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    assert_eq!(json["group_ids"].as_array().unwrap().len(), 2);

    // Same access token as before
    let (_, json) = request(&app, "GET", "/resources", Some(&member), None).await;
    assert_eq!(names(&json), vec!["Band room"]);

    // Unknown groups are refused
    let (status, _) = request(
        &app,
        "PATCH",
        &format!("/users/{member_id}"),
        Some(&admin),
        Some(json!({ "group_ids": [Uuid::new_v4()] })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[sqlx::test]
async fn group_stats_count_a_reservation_for_each_group(pool: PgPool) {
    let (admin, _, _) = setup_user_token(&pool, Role::Admin).await;
    let choir = create_group(&pool).await;
    let band = create_group(&pool).await;
    let (_, member_id) = setup_user_in_group(&pool, Role::User, choir).await;
    add_member(&pool, member_id, band).await;
    let room = group_room(&pool, choir, "Hall").await;

    // One past reservation by the member
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO reservations (user_id, title, status) VALUES ($1, 'Rehearsal', 'confirmed') RETURNING id",
    )
    .bind(member_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    let start = Utc::now() - Duration::days(2);
    sqlx::query(
        "INSERT INTO occurrences (reservation_id, resource_id, start_time, end_time) VALUES ($1, $2, $3, $4)",
    )
    .bind(id)
    .bind(room)
    .bind(start)
    .bind(start + Duration::hours(2))
    .execute(&pool)
    .await
    .unwrap();

    let app = app(pool, test_config());
    let (status, json) = request(&app, "GET", "/stats", Some(&admin), None).await;
    assert_eq!(status, StatusCode::OK, "{json}");
    let groups = json["admin"]["groups"].as_array().unwrap();
    let counted: Vec<_> = groups
        .iter()
        .filter(|g| g["group_id"] == json!(choir) || g["group_id"] == json!(band))
        .map(|g| g["count"].as_i64().unwrap())
        .collect();
    assert_eq!(counted, vec![1, 1], "{json}");
}
