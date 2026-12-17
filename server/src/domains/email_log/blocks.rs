//! Addresses that do not exist. When the receiving server says an address has no mailbox,
//! Kuutar stops emailing it (sign-in codes excepted, since the person asked for one) and asks
//! the account's owner to fix or confirm it. A temporary problem (a full mailbox, a spam
//! rejection, a 4xx deferral) never blocks.

use std::collections::HashSet;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::errors::AppError;

pub const MAILBOX_NOT_FOUND: &str = "mailbox_not_found";

/// Phrases receiving servers use for an address that does not exist
const NO_MAILBOX: &[&str] = &[
    "no such user",
    "user unknown",
    "unknown user",
    "does not exist",
    "doesn't exist",
    "mailbox not found",
    "mailbox unavailable",
    "no mailbox",
    "recipient not found",
    "unknown recipient",
    "invalid recipient",
    "address not found",
    "mailbox_not_found",
];

/// Whether a failed delivery means the address does not exist: a permanent (5xx) reply that
/// says so, or the mail service's own verdict
pub fn is_dead_address(details: Option<&str>, service_reason: Option<&str>) -> bool {
    let service = service_reason.unwrap_or_default().to_lowercase();
    if service.contains("mailbox_not_found") || service.contains("undeliverable_domain") {
        return true;
    }
    let Some(details) = details.map(str::to_lowercase) else {
        return false;
    };
    let details = details.trim();
    if !details.starts_with('5') {
        return false;
    }
    if details.contains("full") || details.contains("quota") || details.contains("5.2.2") {
        return false;
    }
    // Enhanced status 5.1.x is a bad address or domain
    let bad_address = details
        .split_whitespace()
        .take(3)
        .any(|token| token.starts_with("5.1."));
    bad_address || NO_MAILBOX.iter().any(|phrase| details.contains(phrase))
}

/// A blocked address, for admins
#[derive(Debug, Serialize, ToSchema)]
pub struct BlockedAddress {
    pub email: String,
    pub reason: String,
    pub details: Option<String>,
    pub blocked_at: DateTime<Utc>,
    pub skipped: i32,
    pub last_skipped_at: Option<DateTime<Utc>>,
    /// The account with this email, if any
    pub user_id: Option<Uuid>,
    pub user_name: Option<String>,
    /// Bookings that name this address as their contact
    pub contact_reservations: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UnblockRequest {
    pub email: String,
}

/// The block on the signed-in user's email, shown to them
#[derive(Debug, Serialize, ToSchema, PartialEq)]
pub struct EmailProblem {
    pub reason: String,
    pub since: DateTime<Utc>,
}

pub async fn block(
    pool: &PgPool,
    email: &str,
    details: Option<&str>,
    source_log_id: Uuid,
    now: DateTime<Utc>,
) -> Result<bool, AppError> {
    let result = sqlx::query!(
        r#"
        INSERT INTO email_blocks (email, reason, details, blocked_at, source_log_id)
        VALUES (lower(trim($1)), $2, $3, $4, $5)
        ON CONFLICT (email) DO NOTHING
        "#,
        email,
        MAILBOX_NOT_FOUND,
        details,
        now,
        source_log_id,
    )
    .execute(pool)
    .await?;
    Ok(result.rows_affected() > 0)
}

pub async fn unblock(pool: &PgPool, email: &str) -> Result<bool, AppError> {
    let result = sqlx::query!(
        "DELETE FROM email_blocks WHERE email = lower(trim($1))",
        email
    )
    .execute(pool)
    .await?;
    Ok(result.rows_affected() > 0)
}

/// Which of these addresses are blocked, in lowercase
pub async fn blocked_among(pool: &PgPool, emails: &[&str]) -> Result<HashSet<String>, AppError> {
    let emails: Vec<String> = emails.iter().map(|e| e.trim().to_lowercase()).collect();
    Ok(sqlx::query_scalar!(
        "SELECT email FROM email_blocks WHERE email = ANY($1)",
        &emails
    )
    .fetch_all(pool)
    .await?
    .into_iter()
    .collect())
}

pub async fn count_skipped(pool: &PgPool, email: &str, now: DateTime<Utc>) -> Result<(), AppError> {
    sqlx::query!(
        r#"
        UPDATE email_blocks SET skipped = skipped + 1, last_skipped_at = $2
        WHERE email = lower(trim($1))
        "#,
        email,
        now,
    )
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn problem_for(pool: &PgPool, email: &str) -> Result<Option<EmailProblem>, AppError> {
    Ok(sqlx::query_as!(
        EmailProblem,
        r#"SELECT reason, blocked_at AS since FROM email_blocks WHERE email = lower(trim($1))"#,
        email
    )
    .fetch_optional(pool)
    .await?)
}

pub async fn list(pool: &PgPool) -> Result<Vec<BlockedAddress>, AppError> {
    Ok(sqlx::query_as!(
        BlockedAddress,
        r#"
        SELECT b.email, b.reason, b.details, b.blocked_at, b.skipped, b.last_skipped_at,
               u.id AS "user_id?", u.name AS "user_name?",
               (SELECT count(*) FROM reservations r
                WHERE lower(r.contact_email) = b.email) AS "contact_reservations!"
        FROM email_blocks b
        LEFT JOIN users u ON lower(u.email) = b.email
        ORDER BY b.blocked_at DESC
        "#
    )
    .fetch_all(pool)
    .await?)
}

#[cfg(test)]
mod tests {
    use super::is_dead_address;

    #[test]
    fn only_a_missing_mailbox_blocks() {
        let dead = [
            "553 5.3.0 <vanha@example.test>... No such user",
            "550 5.1.1 The email account that you tried to reach does not exist",
            "550 5.1.10 RESOLVER.ADR.RecipientNotFound; Recipient not found",
            "550 User unknown",
        ];
        for reply in dead {
            assert!(is_dead_address(Some(reply), None), "{reply}");
        }
        let alive = [
            "552 5.2.2 Mailbox full",
            "550 5.7.1 Message rejected as spam",
            "451 4.1.1 Recipient address rejected: try again later",
            "421 Service not available",
        ];
        for reply in alive {
            assert!(!is_dead_address(Some(reply), None), "{reply}");
        }
        assert!(is_dead_address(
            None,
            Some("blocklisted: mailbox_not_found")
        ));
        assert!(!is_dead_address(None, Some("blocklisted: mailbox_full")));
        assert!(!is_dead_address(None, None));
    }
}
