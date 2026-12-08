mod common;

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use chrono::{DateTime, Duration, DurationRound, Utc};
use common::{setup_user_token, test_config};
use kuutar::{app, domains::users::models::Role};
use serde_json::Value;
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

async fn get(app: &Router, uri: &str, auth: Option<&str>) -> (StatusCode, Value) {
    let mut builder = Request::builder().method("GET").uri(uri);
    if let Some(auth) = auth {
        builder = builder.header(header::AUTHORIZATION, auth);
    }
    let response = app
        .clone()
        .oneshot(builder.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

/// `/stats` for the given period, as URL-safe RFC 3339 timestamps
fn stats_uri(from: DateTime<Utc>, to: DateTime<Utc>, resources: Option<&[Uuid]>) -> String {
    let fmt = |t: DateTime<Utc>| t.format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let mut uri = format!("/stats?from={}&to={}", fmt(from), fmt(to));
    if let Some(ids) = resources {
        let ids: Vec<String> = ids.iter().map(Uuid::to_string).collect();
        uri.push_str(&format!("&resources={}", ids.join(",")));
    }
    uri
}

async fn create_resource(pool: &PgPool, name: &str, is_public: bool) -> Uuid {
    let collection_id = sqlx::query_scalar!(
        "INSERT INTO collections (name) VALUES ($1) RETURNING id",
        format!("Collection {}", Uuid::new_v4())
    )
    .fetch_one(pool)
    .await
    .unwrap();

    sqlx::query_scalar!(
        "INSERT INTO resources (collection_id, name, is_public) VALUES ($1, $2, $3) RETURNING id",
        collection_id,
        name,
        is_public
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

/// Inserts a reservation with one occurrence of `hours` hours starting at `start`
async fn reserve(
    pool: &PgPool,
    user_id: Uuid,
    resource_id: Uuid,
    status: &str,
    start: DateTime<Utc>,
    hours: i64,
    deleted: bool,
) -> Uuid {
    let reservation_id = sqlx::query_scalar!(
        r#"
        INSERT INTO reservations (user_id, title, status, deleted_at)
        VALUES ($1, 'Booking', $2::text::reservation_status, CASE WHEN $3 THEN now() END)
        RETURNING id
        "#,
        user_id,
        status,
        deleted
    )
    .fetch_one(pool)
    .await
    .unwrap();

    sqlx::query!(
        "INSERT INTO occurrences (reservation_id, resource_id, start_time, end_time) VALUES ($1, $2, $3, $4)",
        reservation_id,
        resource_id,
        start,
        start + Duration::hours(hours)
    )
    .execute(pool)
    .await
    .unwrap();
    reservation_id
}

struct Env {
    app: Router,
    admin: String,
    user: String,
    user_id: Uuid,
    other_id: Uuid,
    public: Uuid,
    private: Uuid,
    /// Whole hour a week ago; every past booking is relative to it
    base: DateTime<Utc>,
}

/// Public resource: own confirmed (1 h), other's confirmed (3 h), pending, cancelled, deleted,
/// 100 days old, future. Private resource: own confirmed (1 h). Unused public resource.
async fn setup(pool: PgPool) -> Env {
    let (admin, _, _) = setup_user_token(&pool, Role::Admin).await;
    let (user, user_id, _) = setup_user_token(&pool, Role::User).await;
    let (_, other_id, _) = setup_user_token(&pool, Role::User).await;

    let public = create_resource(&pool, "Public", true).await;
    let private = create_resource(&pool, "Private", false).await;
    create_resource(&pool, "Unused", true).await;

    let base = (Utc::now() - Duration::days(7))
        .duration_trunc(Duration::hours(1))
        .unwrap();
    reserve(&pool, user_id, public, "confirmed", base, 1, false).await;
    reserve(
        &pool,
        other_id,
        public,
        "confirmed",
        base + Duration::days(1),
        3,
        false,
    )
    .await;
    reserve(&pool, other_id, public, "pending", base, 1, false).await;
    reserve(&pool, other_id, public, "cancelled", base, 1, false).await;
    reserve(&pool, other_id, public, "confirmed", base, 1, true).await;
    reserve(
        &pool,
        other_id,
        public,
        "confirmed",
        base - Duration::days(100),
        1,
        false,
    )
    .await;
    reserve(&pool, user_id, private, "confirmed", base, 1, false).await;
    reserve(
        &pool,
        user_id,
        public,
        "confirmed",
        base + Duration::days(10),
        2,
        false,
    )
    .await;

    Env {
        app: app(pool, test_config()),
        admin,
        user,
        user_id,
        other_id,
        public,
        private,
        base,
    }
}

/// The last 30 days up to now
fn last_month(env: &Env) -> String {
    stats_uri(
        env.base - Duration::days(23),
        env.base + Duration::days(7),
        None,
    )
}

fn sum(cells: &Value, key: &str) -> f64 {
    cells
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c[key].as_f64().unwrap())
        .sum()
}

#[sqlx::test]
async fn guest_sees_confirmed_public_usage_only(pool: PgPool) {
    let env = setup(pool).await;
    let (status, body) = get(&env.app, &last_month(&env), None).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body["me"].is_null());
    assert!(body["admin"].is_null());
    assert_eq!(body["bucket"], "day");
    let public = &body["public"];
    // Pending, cancelled, deleted, private, old and future bookings are excluded
    assert_eq!(public["totals"]["occurrences"], 2);
    assert_eq!(public["totals"]["hours"], 4.0);
    assert_eq!(public["totals"]["resources_used"], 1);
    assert_eq!(public["totals"]["resources_in_scope"], 2);
    assert_eq!(public["totals"]["bookers"], 2);
    // Every public resource is listed, the unused one last
    let resources = public["resources"].as_array().unwrap();
    assert_eq!(resources.len(), 2);
    assert_eq!(resources[0]["resource_name"], "Public");
    assert_eq!(resources[0]["hours"], 4.0);
    assert_eq!(resources[1]["resource_name"], "Unused");
    assert_eq!(resources[1]["count"], 0);

    let trend = public["trend"].as_array().unwrap();
    assert!(trend.len() >= 30, "one point per day");
    assert_eq!(sum(&public["trend"], "count"), 2.0);
}

#[sqlx::test]
async fn busy_hours_count_every_hour_a_booking_covers(pool: PgPool) {
    let env = setup(pool).await;
    let (_, body) = get(&env.app, &last_month(&env), None).await;
    let cells = &body["public"]["busy_hours"];

    assert_eq!(cells.as_array().unwrap().len(), 7 * 24);
    // 1 h + 3 h, spread over four different hours
    assert_eq!(sum(cells, "hours"), 4.0);
    let busy = cells
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["hours"].as_f64().unwrap() > 0.0)
        .count();
    assert_eq!(busy, 4);
    // Each busy cell: one hour booked out of about four or five such hours × two resources
    for cell in cells.as_array().unwrap() {
        let occupancy = cell["occupancy"].as_f64().unwrap();
        assert!((0.0..=0.2).contains(&occupancy), "{cell}");
    }
}

#[sqlx::test]
async fn bookings_crossing_the_period_edge_are_clipped(pool: PgPool) {
    let env = setup(pool).await;
    // Ends one hour into the other user's 3-hour booking
    let uri = stats_uri(
        env.base - Duration::days(1),
        env.base + Duration::days(1) + Duration::hours(1),
        None,
    );
    let (_, body) = get(&env.app, &uri, None).await;

    assert_eq!(body["public"]["totals"]["occurrences"], 2);
    assert_eq!(body["public"]["totals"]["hours"], 2.0);
    assert_eq!(sum(&body["public"]["busy_hours"], "hours"), 2.0);
}

#[sqlx::test]
async fn future_periods_show_upcoming_bookings(pool: PgPool) {
    let env = setup(pool).await;
    let uri = stats_uri(
        env.base + Duration::days(8),
        env.base + Duration::days(38),
        None,
    );
    let (_, body) = get(&env.app, &uri, None).await;

    assert_eq!(body["public"]["totals"]["occurrences"], 1);
    assert_eq!(body["public"]["totals"]["hours"], 2.0);
}

#[sqlx::test]
async fn resource_filter_never_reveals_private_resources(pool: PgPool) {
    let env = setup(pool).await;
    let from = env.base - Duration::days(23);
    let to = env.base + Duration::days(7);

    let (status, body) = get(&env.app, &stats_uri(from, to, Some(&[env.public])), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["public"]["totals"]["resources_in_scope"], 1);
    assert_eq!(body["public"]["resources"].as_array().unwrap().len(), 1);

    let (_, body) = get(&env.app, &stats_uri(from, to, Some(&[env.private])), None).await;
    assert_eq!(body["public"]["totals"]["occurrences"], 0);
    assert_eq!(body["public"]["totals"]["resources_in_scope"], 0);
    assert!(body["public"]["resources"].as_array().unwrap().is_empty());

    // The admin sees the private resource through their own section
    let (_, body) = get(
        &env.app,
        &stats_uri(from, to, Some(&[env.private])),
        Some(&env.admin),
    )
    .await;
    assert_eq!(body["admin"]["usage"]["totals"]["occurrences"], 1);
}

#[sqlx::test]
async fn user_gets_own_stats_only(pool: PgPool) {
    let env = setup(pool).await;
    let (status, body) = get(&env.app, &last_month(&env), Some(&env.user)).await;

    assert_eq!(status, StatusCode::OK);
    assert!(body["admin"].is_null());
    let me = &body["me"];
    // Public and private bookings of the user; the other user's are excluded
    assert_eq!(me["totals"]["occurrences"], 2);
    assert!(me["totals"]["occupancy"].is_null());
    assert_eq!(me["pending_now"], 0);
    assert_eq!(me["cancelled"], 0);
    let favourites = me["favourite_resources"].as_array().unwrap();
    assert_eq!(favourites.len(), 2, "only booked resources");
    // The public section stays public-only
    assert_eq!(body["public"]["totals"]["occurrences"], 2);
}

#[sqlx::test]
async fn admin_sees_everything(pool: PgPool) {
    let env = setup(pool).await;
    let (status, body) = get(&env.app, &last_month(&env), Some(&env.admin)).await;

    assert_eq!(status, StatusCode::OK);
    let admin = &body["admin"];
    // Public x2, private x1
    assert_eq!(admin["usage"]["totals"]["occurrences"], 3);
    assert_eq!(admin["usage"]["resources"].as_array().unwrap().len(), 3);
    assert_eq!(admin["pending_now"], 1);
    // Own, other's, pending, cancelled and private overlap the period; deleted doesn't count
    assert_eq!(admin["cancellations"]["reservations"], 5);
    assert_eq!(admin["cancellations"]["cancelled"], 1);

    let users: Vec<_> = admin["top_users"].as_array().unwrap().iter().collect();
    assert_eq!(users.len(), 2);
    // The other user booked more hours
    assert_eq!(users[0]["user_id"], env.other_id.to_string());
    assert_eq!(users[1]["user_id"], env.user_id.to_string());
    assert_eq!(users[1]["count"], 2);
}

#[sqlx::test]
async fn approval_times_come_from_the_status_history(pool: PgPool) {
    let env = setup(pool.clone()).await;
    let admin_id = sqlx::query_scalar!("SELECT id FROM users WHERE role = 'admin' LIMIT 1")
        .fetch_one(&pool)
        .await
        .unwrap();
    let start = Utc::now() + Duration::days(3);

    // Requested ten hours ago, approved now
    let approved = reserve(&pool, env.user_id, env.public, "pending", start, 1, false).await;
    sqlx::query!(
        "UPDATE reservation_status_events SET changed_at = now() - interval '10 hours' WHERE reservation_id = $1",
        approved
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query!(
        "UPDATE reservations SET status = 'confirmed' WHERE id = $1",
        approved
    )
    .execute(&pool)
    .await
    .unwrap();
    // Edited back to pending and approved again right away: the wait restarts at the edit
    for status in ["pending", "confirmed"] {
        sqlx::query!(
            "UPDATE reservations SET status = $2::text::reservation_status WHERE id = $1",
            approved,
            status
        )
        .execute(&pool)
        .await
        .unwrap();
    }

    let rejected = reserve(&pool, env.user_id, env.public, "pending", start, 1, false).await;
    let withdrawn = reserve(&pool, env.user_id, env.public, "pending", start, 1, false).await;
    for (id, by) in [(rejected, admin_id), (withdrawn, env.user_id)] {
        sqlx::query!(
            "UPDATE reservations SET status = 'cancelled', cancelled_by = $2, cancelled_at = now() WHERE id = $1",
            id,
            by
        )
        .execute(&pool)
        .await
        .unwrap();
    }

    let uri = stats_uri(
        Utc::now() - Duration::days(1),
        Utc::now() + Duration::days(1),
        None,
    );
    let (_, body) = get(&env.app, &uri, Some(&env.admin)).await;
    let approvals = &body["admin"]["approvals"];

    assert_eq!(approvals["approved"], 2, "{approvals}");
    assert_eq!(approvals["rejected"], 1);
    assert_eq!(approvals["withdrawn"], 1);
    // Median of about 10 h and about 0 h
    let median = approvals["median_hours"].as_f64().unwrap();
    assert!((4.9..5.1).contains(&median), "{median}");
    assert!(approvals["history_since"].is_string());
    assert_eq!(sum(&approvals["trend"], "approved"), 2.0);
}

#[sqlx::test]
async fn invalid_periods_are_rejected(pool: PgPool) {
    let env = setup(pool).await;
    let now = Utc::now();

    let (status, _) = get(
        &env.app,
        &stats_uri(now, now - Duration::days(1), None),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _) = get(
        &env.app,
        &stats_uri(now - Duration::days(400), now, None),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _) = get(&env.app, "/stats?resources=not-a-uuid", None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Without a period the last 90 days are used
    let (status, body) = get(&env.app, "/stats", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["bucket"], "week");
    assert_eq!(body["public"]["totals"]["occurrences"], 2);
}
