use chrono::{DateTime, Duration, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use super::{
    Outgoing,
    models::{DeliveryCounts, DomainCounts, FailedEmail, KindCounts, SLOW_SECONDS},
};
use crate::errors::AppError;

/// Rows are kept this long
pub const RETENTION_DAYS: i64 = 180;

/// The first UUID in the mail server's reply, which Scaleway uses as its message id
pub fn message_id_in(reply: &str) -> Option<String> {
    reply
        .split(|c: char| !(c.is_ascii_hexdigit() || c == '-'))
        .find_map(|token| Uuid::parse_str(token).ok())
        .map(|id| id.to_string())
}

/// Records one recipient of a sent email. With `error` set, the send failed.
pub async fn insert(
    pool: &PgPool,
    meta: Outgoing,
    recipient: &str,
    role: &str,
    subject: &str,
    reply: Option<&str>,
    error: Option<&str>,
) -> Result<(), AppError> {
    let status = if error.is_some() {
        "failed"
    } else {
        "accepted"
    };
    sqlx::query!(
        r#"
        INSERT INTO email_log
            (kind, recipient, role, subject, user_id, reservation_id, tem_message_id, status,
             details)
        VALUES ($1, lower(trim($2)), $3, $4, $5, $6, $7, $8, $9)
        "#,
        meta.kind,
        recipient,
        role,
        subject,
        meta.user_id,
        meta.reservation_id,
        reply.and_then(message_id_in),
        status,
        error,
    )
    .execute(pool)
    .await?;
    Ok(())
}

pub struct Pending {
    pub id: Uuid,
    pub recipient: String,
    pub subject: String,
    pub sent_at: DateTime<Utc>,
    pub tem_message_id: Option<String>,
}

/// Rows whose outcome is not known yet and are recent enough to ask about, oldest first
pub async fn pending(
    pool: &PgPool,
    now: DateTime<Utc>,
    max_age: Duration,
    limit: i64,
) -> Result<Vec<Pending>, AppError> {
    Ok(sqlx::query_as!(
        Pending,
        r#"
        SELECT id, recipient, subject, sent_at, tem_message_id
        FROM email_log
        WHERE status = 'accepted' AND sent_at > $1
        ORDER BY sent_at
        LIMIT $2
        "#,
        now - max_age,
        limit,
    )
    .fetch_all(pool)
    .await?)
}

/// Stores what the mail service said about one row
pub async fn set_outcome(
    pool: &PgPool,
    id: Uuid,
    status: &str,
    delivered_at: Option<DateTime<Utc>>,
    details: Option<&str>,
    now: DateTime<Utc>,
) -> Result<(), AppError> {
    sqlx::query!(
        r#"
        UPDATE email_log
        SET status = $2, delivered_at = $3, details = coalesce($4, details), checked_at = $5
        WHERE id = $1
        "#,
        id,
        status,
        delivered_at,
        details,
        now,
    )
    .execute(pool)
    .await?;
    Ok(())
}

/// Gives up on rows that stayed unknown for too long
pub async fn expire_pending(
    pool: &PgPool,
    now: DateTime<Utc>,
    max_age: Duration,
) -> Result<u64, AppError> {
    let result = sqlx::query!(
        r#"
        UPDATE email_log SET status = 'unknown', checked_at = $2
        WHERE status = 'accepted' AND sent_at <= $1
        "#,
        now - max_age,
        now,
    )
    .execute(pool)
    .await?;
    Ok(result.rows_affected())
}

pub struct SyncState {
    pub synced_at: Option<DateTime<Utc>>,
    pub last_error: Option<String>,
}

pub async fn sync_state(pool: &PgPool) -> Result<SyncState, AppError> {
    Ok(sqlx::query_as!(
        SyncState,
        "SELECT synced_at, last_error FROM email_sync_state"
    )
    .fetch_optional(pool)
    .await?
    .unwrap_or(SyncState {
        synced_at: None,
        last_error: None,
    }))
}

pub async fn save_sync_state(
    pool: &PgPool,
    now: DateTime<Utc>,
    error: Option<&str>,
) -> Result<(), AppError> {
    sqlx::query!(
        r#"
        INSERT INTO email_sync_state (id, synced_at, last_error) VALUES (true, $1, $2)
        ON CONFLICT (id) DO UPDATE SET synced_at = $1, last_error = $2
        "#,
        now,
        error,
    )
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn totals(pool: &PgPool, since: DateTime<Utc>) -> Result<DeliveryCounts, AppError> {
    let row = sqlx::query!(
        r#"
        SELECT count(*) AS "sent!",
               count(*) FILTER (WHERE status = 'delivered') AS "delivered!",
               count(*) FILTER (WHERE status = 'failed') AS "failed!",
               count(*) FILTER (WHERE status = 'accepted') AS "pending!",
               count(*) FILTER (WHERE status = 'unknown') AS "unknown!",
               count(*) FILTER (
                   WHERE status = 'delivered'
                     AND extract(epoch FROM delivered_at - sent_at) > $2
               ) AS "slow!",
               percentile_cont(0.5) WITHIN GROUP (
                   ORDER BY extract(epoch FROM delivered_at - sent_at)
               ) FILTER (WHERE status = 'delivered') AS median_seconds
        FROM email_log
        WHERE sent_at > $1
        "#,
        since,
        SLOW_SECONDS as f64,
    )
    .fetch_one(pool)
    .await?;
    Ok(DeliveryCounts {
        sent: row.sent,
        delivered: row.delivered,
        failed: row.failed,
        pending: row.pending,
        unknown: row.unknown,
        slow: row.slow,
        median_seconds: row.median_seconds,
    })
}

pub async fn by_kind(pool: &PgPool, since: DateTime<Utc>) -> Result<Vec<KindCounts>, AppError> {
    let rows = sqlx::query!(
        r#"
        SELECT kind,
               count(*) AS "sent!",
               count(*) FILTER (WHERE status = 'delivered') AS "delivered!",
               count(*) FILTER (WHERE status = 'failed') AS "failed!",
               count(*) FILTER (WHERE status = 'accepted') AS "pending!",
               count(*) FILTER (WHERE status = 'unknown') AS "unknown!",
               count(*) FILTER (
                   WHERE status = 'delivered'
                     AND extract(epoch FROM delivered_at - sent_at) > $2
               ) AS "slow!",
               percentile_cont(0.5) WITHIN GROUP (
                   ORDER BY extract(epoch FROM delivered_at - sent_at)
               ) FILTER (WHERE status = 'delivered') AS median_seconds
        FROM email_log
        WHERE sent_at > $1
        GROUP BY kind
        ORDER BY count(*) DESC, kind
        "#,
        since,
        SLOW_SECONDS as f64,
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| KindCounts {
            kind: row.kind,
            counts: DeliveryCounts {
                sent: row.sent,
                delivered: row.delivered,
                failed: row.failed,
                pending: row.pending,
                unknown: row.unknown,
                slow: row.slow,
                median_seconds: row.median_seconds,
            },
        })
        .collect())
}

/// Domains with a failure or a median delivery slower than [`SLOW_SECONDS`]
pub async fn problem_domains(
    pool: &PgPool,
    since: DateTime<Utc>,
) -> Result<Vec<DomainCounts>, AppError> {
    let rows = sqlx::query!(
        r#"
        SELECT * FROM (
            SELECT split_part(recipient, '@', 2) AS "domain!",
                   count(*) AS "sent!",
                   count(*) FILTER (WHERE status = 'delivered') AS "delivered!",
                   count(*) FILTER (WHERE status = 'failed') AS "failed!",
                   count(*) FILTER (WHERE status = 'accepted') AS "pending!",
                   count(*) FILTER (WHERE status = 'unknown') AS "unknown!",
                   count(*) FILTER (
                       WHERE status = 'delivered'
                         AND extract(epoch FROM delivered_at - sent_at) > $2
                   ) AS "slow!",
                   percentile_cont(0.5) WITHIN GROUP (
                       ORDER BY extract(epoch FROM delivered_at - sent_at)
                   ) FILTER (WHERE status = 'delivered') AS median_seconds
            FROM email_log
            WHERE sent_at > $1
            GROUP BY 1
        ) d
        WHERE "failed!" > 0 OR median_seconds > $2
        ORDER BY "failed!" DESC, median_seconds DESC NULLS LAST
        LIMIT 20
        "#,
        since,
        SLOW_SECONDS as f64,
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| DomainCounts {
            domain: row.domain,
            counts: DeliveryCounts {
                sent: row.sent,
                delivered: row.delivered,
                failed: row.failed,
                pending: row.pending,
                unknown: row.unknown,
                slow: row.slow,
                median_seconds: row.median_seconds,
            },
        })
        .collect())
}

pub async fn recent_failures(
    pool: &PgPool,
    since: DateTime<Utc>,
) -> Result<Vec<FailedEmail>, AppError> {
    Ok(sqlx::query_as!(
        FailedEmail,
        r#"
        SELECT e.id, e.sent_at, e.kind, e.recipient, e.role, e.subject, e.details,
               e.user_id, u.name AS "user_name?", e.reservation_id
        FROM email_log e
        LEFT JOIN users u ON u.id = e.user_id
        WHERE e.status = 'failed' AND e.sent_at > $1
        ORDER BY e.sent_at DESC
        LIMIT 50
        "#,
        since,
    )
    .fetch_all(pool)
    .await?)
}

/// Deletes rows older than [`RETENTION_DAYS`]
pub async fn purge_old(pool: &PgPool) -> Result<u64, AppError> {
    let result = sqlx::query!(
        "DELETE FROM email_log WHERE sent_at < now() - make_interval(days => $1)",
        RETENTION_DAYS as i32,
    )
    .execute(pool)
    .await?;
    Ok(result.rows_affected())
}

#[cfg(test)]
mod tests {
    use super::message_id_in;

    #[test]
    fn the_message_id_is_read_from_the_reply() {
        assert_eq!(
            message_id_in("2.0.0 Ok: queued as 3f2a9c1e-0b7d-4a5e-9c3f-1d2e3f4a5b6c").as_deref(),
            Some("3f2a9c1e-0b7d-4a5e-9c3f-1d2e3f4a5b6c")
        );
        assert_eq!(message_id_in("2.0.0 Ok: queued"), None);
    }
}
