mod common;

use chrono::{DateTime, Utc};
use common::setup_user_token;
use kuutar::domains::{
    auth::db as auth_db,
    privacy::retention::{self, ANONYMIZED_TITLE, PLACEHOLDER_USER_ID},
    users::models::Role,
};
use sqlx::{PgPool, Row};
use uuid::Uuid;

fn utc(s: &str) -> DateTime<Utc> {
    s.parse().unwrap()
}

async fn resource(pool: &PgPool) -> Uuid {
    let collection: Uuid =
        sqlx::query_scalar("INSERT INTO collections (name) VALUES ($1) RETURNING id")
            .bind(format!("Collection {}", Uuid::new_v4()))
            .fetch_one(pool)
            .await
            .unwrap();
    sqlx::query_scalar("INSERT INTO resources (collection_id, name) VALUES ($1, $2) RETURNING id")
        .bind(collection)
        .bind(format!("Resource {}", Uuid::new_v4()))
        .fetch_one(pool)
        .await
        .unwrap()
}

/// A booking with contact details and the given times
async fn booking(pool: &PgPool, user_id: Uuid, resource_id: Uuid, times: &[(&str, &str)]) -> Uuid {
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO reservations (user_id, title, description, description_rich, \
         message_to_admins, admin_notes, contact_person, contact_email, contact_phone, \
         status, cancel_reason, cancelled_by) \
         VALUES ($1, 'Matin synttärit', 'Matti', '{\"fi\": {\"type\": \"doc\"}}', 'hello', \
         'notes', 'Matti Meikäläinen', 'matti@example.test', '0401234567', 'cancelled', \
         'Matti cancelled', $1) RETURNING id",
    )
    .bind(user_id)
    .fetch_one(pool)
    .await
    .unwrap();
    for (start, end) in times {
        sqlx::query(
            "INSERT INTO occurrences (reservation_id, resource_id, start_time, end_time) \
             VALUES ($1, $2, $3, $4)",
        )
        .bind(id)
        .bind(resource_id)
        .bind(utc(start))
        .bind(utc(end))
        .execute(pool)
        .await
        .unwrap();
    }
    id
}

async fn run(pool: &PgPool, now: &str) -> retention::RetentionResult {
    let mut tx = pool.begin().await.unwrap();
    let result = retention::run(&mut tx, utc(now)).await.unwrap();
    tx.commit().await.unwrap();
    result
}

#[sqlx::test]
async fn bookings_are_anonymized_after_the_following_calendar_year(pool: PgPool) {
    let (_, user_id, _) = setup_user_token(&pool, Role::User).await;
    let resource_id = resource(&pool).await;
    // Ended in 2026 (Helsinki): kept through 2027, anonymized from 1 January 2028
    let ended_2026 = booking(
        &pool,
        user_id,
        resource_id,
        &[("2026-12-31T19:00:00Z", "2026-12-31T21:00:00Z")],
    )
    .await;
    // Ends at 00:30 on 1 January 2027 in Helsinki, so it counts as ending in 2027
    let ended_2027 = booking(
        &pool,
        user_id,
        resource_id,
        &[("2026-12-31T21:00:00Z", "2026-12-31T22:30:00Z")],
    )
    .await;
    // A series counts from its last time
    let series = booking(
        &pool,
        user_id,
        resource_id,
        &[
            ("2025-03-01T10:00:00Z", "2025-03-01T12:00:00Z"),
            ("2027-03-01T10:00:00Z", "2027-03-01T12:00:00Z"),
        ],
    )
    .await;

    // Still 2027 in Helsinki: nothing is due
    let result = run(&pool, "2027-12-31T21:59:00Z").await;
    assert_eq!(result.bookings_anonymized, 0);
    let placeholder: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE id = $1")
        .bind(PLACEHOLDER_USER_ID)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(placeholder, 0, "the placeholder is only made when needed");

    // New Year 2028 in Helsinki
    let result = run(&pool, "2027-12-31T22:00:00Z").await;
    assert_eq!(result.bookings_anonymized, 1);

    let row = sqlx::query(
        "SELECT user_id, title, description, description_rich, message_to_admins, admin_notes, \
         contact_person, contact_email, contact_phone, cancel_reason, cancelled_by, \
         status::text AS status, anonymized_at \
         FROM reservations WHERE id = $1",
    )
    .bind(ended_2026)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(row.get::<Uuid, _>("user_id"), PLACEHOLDER_USER_ID);
    assert_eq!(row.get::<String, _>("title"), ANONYMIZED_TITLE);
    for field in [
        "description",
        "message_to_admins",
        "admin_notes",
        "contact_person",
        "contact_email",
        "contact_phone",
        "cancel_reason",
    ] {
        assert!(
            row.get::<Option<String>, _>(field).is_none(),
            "{field} was kept"
        );
    }
    assert!(
        row.get::<Option<serde_json::Value>, _>("description_rich")
            .is_none()
    );
    assert!(row.get::<Option<Uuid>, _>("cancelled_by").is_none());
    assert_eq!(row.get::<String, _>("status"), "cancelled");
    assert!(
        row.get::<Option<DateTime<Utc>>, _>("anonymized_at")
            .is_some()
    );
    // The times stay for statistics
    let times: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM occurrences WHERE reservation_id = $1")
            .bind(ended_2026)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(times, 1);

    for kept in [ended_2027, series] {
        let owner: Uuid = sqlx::query_scalar("SELECT user_id FROM reservations WHERE id = $1")
            .bind(kept)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(owner, user_id);
    }

    // The placeholder can never sign in
    let placeholder = sqlx::query("SELECT deleted_at, anonymized_at FROM users WHERE id = $1")
        .bind(PLACEHOLDER_USER_ID)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(
        placeholder
            .get::<Option<DateTime<Utc>>, _>("deleted_at")
            .is_some()
    );

    // A second run changes nothing; the following year takes the rest
    assert_eq!(
        run(&pool, "2028-06-01T12:00:00Z").await.bookings_anonymized,
        0
    );
    assert_eq!(
        run(&pool, "2028-12-31T21:59:00Z").await.bookings_anonymized,
        0
    );
    assert_eq!(
        run(&pool, "2028-12-31T22:00:00Z").await.bookings_anonymized,
        2
    );
    assert_eq!(
        run(&pool, "2029-06-01T12:00:00Z").await.bookings_anonymized,
        0
    );
}

#[sqlx::test]
async fn feedback_and_bug_reports_are_deleted_on_schedule(pool: PgPool) {
    let (_, user_id, _) = setup_user_token(&pool, Role::User).await;
    let insert = |table: &'static str, created: &'static str, handled: Option<&'static str>| {
        let pool = pool.clone();
        async move {
            let sql = match table {
                "bug_reports" => {
                    "INSERT INTO bug_reports (user_id, message, created_at, handled_at) \
                     VALUES ($1, 'm', $2, $3) RETURNING id"
                }
                _ => {
                    "INSERT INTO survey_responses (user_id, outcome, created_at, handled_at) \
                     VALUES ($1, 'dismissed', $2, $3) RETURNING id"
                }
            };
            sqlx::query_scalar::<_, Uuid>(sql)
                .bind(user_id)
                .bind(utc(created))
                .bind(handled.map(utc))
                .fetch_one(&pool)
                .await
                .unwrap()
        }
    };
    // Handled in 2026: deleted from 1 January 2028
    let handled_2026 = insert(
        "bug_reports",
        "2026-05-01T10:00:00Z",
        Some("2026-06-01T10:00:00Z"),
    )
    .await;
    // Handled in 2027: kept through 2028
    let handled_2027 = insert(
        "bug_reports",
        "2026-05-01T10:00:00Z",
        Some("2027-01-02T10:00:00Z"),
    )
    .await;
    // Never handled: deleted two years after it came in
    let unhandled_old = insert("survey_responses", "2026-01-15T10:00:00Z", None).await;
    let unhandled_new = insert("survey_responses", "2026-02-15T10:00:00Z", None).await;

    let result = run(&pool, "2028-02-01T10:00:00Z").await;
    assert_eq!(result.bug_reports_deleted, 1);
    assert_eq!(result.survey_responses_deleted, 1);

    let exists = |table: &'static str, id: Uuid| {
        let pool = pool.clone();
        async move {
            let sql = match table {
                "bug_reports" => "SELECT EXISTS (SELECT 1 FROM bug_reports WHERE id = $1)",
                _ => "SELECT EXISTS (SELECT 1 FROM survey_responses WHERE id = $1)",
            };
            sqlx::query_scalar::<_, bool>(sql)
                .bind(id)
                .fetch_one(&pool)
                .await
                .unwrap()
        }
    };
    assert!(!exists("bug_reports", handled_2026).await);
    assert!(exists("bug_reports", handled_2027).await);
    assert!(!exists("survey_responses", unhandled_old).await);
    assert!(exists("survey_responses", unhandled_new).await);
}

#[sqlx::test]
async fn expired_sign_in_codes_are_purged(pool: PgPool) {
    sqlx::query(
        "INSERT INTO otp_codes (email, code_hash, expires_at) VALUES \
         ('old@example.test', 'x', NOW() - INTERVAL '2 days'), \
         ('recent@example.test', 'x', NOW() - INTERVAL '1 hour'), \
         ('valid@example.test', 'x', NOW() + INTERVAL '5 minutes')",
    )
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(auth_db::purge_old_otp_codes(&pool).await.unwrap(), 1);
    let left: Vec<String> = sqlx::query_scalar("SELECT email FROM otp_codes ORDER BY email")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(left, ["recent@example.test", "valid@example.test"]);
}
