use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use super::ics::{Booking, group_occurrences};
use crate::errors::AppError;

/// A new feed token: 32 random bytes, URL-safe
fn new_token() -> String {
    URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>())
}

/// The user's feed token, created on first use
pub async fn feed_token(pool: &PgPool, user_id: Uuid) -> Result<String, AppError> {
    // Two first requests at once both insert; the second keeps the first one's token
    let token = sqlx::query_scalar!(
        r#"
        INSERT INTO calendar_feeds (user_id, token) VALUES ($1, $2)
        ON CONFLICT (user_id) DO UPDATE SET token = calendar_feeds.token
        RETURNING token
        "#,
        user_id,
        new_token()
    )
    .fetch_one(pool)
    .await?;
    Ok(token)
}

/// Replaces the user's feed token, so the old link stops working
pub async fn reset_token(pool: &PgPool, user_id: Uuid) -> Result<String, AppError> {
    let token = sqlx::query_scalar!(
        r#"
        INSERT INTO calendar_feeds (user_id, token) VALUES ($1, $2)
        ON CONFLICT (user_id) DO UPDATE SET token = EXCLUDED.token, created_at = now(),
            last_fetched_at = NULL
        RETURNING token
        "#,
        user_id,
        new_token()
    )
    .fetch_one(pool)
    .await?;
    Ok(token)
}

/// The owner of a feed token, with their language; None for an unknown token or a deleted
/// account. Records the fetch.
pub async fn user_for_token(
    pool: &PgPool,
    token: &str,
) -> Result<Option<(Uuid, String)>, AppError> {
    let row = sqlx::query!(
        r#"
        UPDATE calendar_feeds f SET last_fetched_at = now()
        FROM users u
        WHERE f.token = $1 AND u.id = f.user_id AND u.deleted_at IS NULL
        RETURNING u.id, u.language
        "#,
        token
    )
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|r| (r.id, r.language)))
}

/// The user's own confirmed and pending bookings that end at `from` or later
pub async fn own_bookings(
    pool: &PgPool,
    user_id: Uuid,
    from: DateTime<Utc>,
) -> Result<Vec<Booking>, AppError> {
    let rows = sqlx::query!(
        r#"
        SELECT r.id, r.title, r.status = 'pending' AS "pending!", o.start_time, o.end_time,
            res.name
        FROM reservations r
        JOIN occurrences o ON o.reservation_id = r.id
        JOIN resources res ON res.id = o.resource_id
        WHERE r.user_id = $1 AND r.deleted_at IS NULL
          AND r.status IN ('pending', 'confirmed') AND o.end_time >= $2
        ORDER BY o.start_time, r.id, o.end_time, res.name
        "#,
        user_id,
        from
    )
    .fetch_all(pool)
    .await?;
    Ok(group_occurrences(rows.into_iter().map(|r| {
        (r.id, r.title, r.pending, r.start_time, r.end_time, r.name)
    })))
}

/// Names of the given resources, by id
pub async fn resource_names(
    pool: &PgPool,
    ids: &[Uuid],
) -> Result<std::collections::HashMap<Uuid, String>, AppError> {
    let rows = sqlx::query!("SELECT id, name FROM resources WHERE id = ANY($1)", ids)
        .fetch_all(pool)
        .await?;
    Ok(rows.into_iter().map(|r| (r.id, r.name)).collect())
}
