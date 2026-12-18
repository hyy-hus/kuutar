//! Inactive accounts (privacy notice, section 6): an account nobody has signed in to for
//! [`INACTIVE_YEARS`] years is anonymized like an erasure request.
//!
//! - `users.last_seen_at` is the last sign-in or session refresh (see
//!   [`crate::domains::auth::db::touch_last_seen`]); a new account counts from its creation.
//! - [`WARNING_DAYS`] days before, the user gets one warning email. It goes out from the 09:00
//!   reminder run, so only where email is configured. Signing in cancels it.
//! - The account is anonymized when its time is up and the warning went out at least
//!   [`WARNING_DAYS`] days earlier. A deleted (banned) account follows the same clock without
//!   a warning, since it cannot sign in.
//! - Admin accounts are never anonymized automatically, and neither is an account with a
//!   booking still ahead: someone booked for it, so it is in use.
//!
//! Driven by the database and idempotent, so a late or repeated run does no harm.

use chrono::{DateTime, Datelike, Duration, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use super::{anonymize, retention::PLACEHOLDER_USER_ID};
use crate::{config::Config, domains::email_templates::notify, errors::AppError};

/// Accounts are anonymized after this many years without signing in
pub const INACTIVE_YEARS: i32 = 3;
/// The warning email goes out this many days before
pub const WARNING_DAYS: i64 = 30;

/// Accounts last seen before this are due to be anonymized at `now`
pub fn inactive_cutoff(now: DateTime<Utc>) -> DateTime<Utc> {
    now.with_year(now.year() - INACTIVE_YEARS)
        // 29 February: fall back to three years of 365 days (1 March)
        .unwrap_or_else(|| now - Duration::days(365 * INACTIVE_YEARS as i64))
}

/// Accounts last seen before this are due a warning at `now`
pub fn warning_cutoff(now: DateTime<Utc>) -> DateTime<Utc> {
    inactive_cutoff(now) + Duration::days(WARNING_DAYS)
}

/// Whether a locked account may be anonymized at `now`
fn is_due(account: &anonymize::LockedAccount, now: DateTime<Utc>) -> bool {
    account.anonymized_at.is_none()
        && account.role != "admin"
        && account.last_seen_at < inactive_cutoff(now)
        && (account.deleted_at.is_some()
            || account
                .inactivity_warned_at
                .is_some_and(|warned| warned <= now - Duration::days(WARNING_DAYS)))
}

/// Records a warning for every active account that is due one at `now` and returns them.
/// Recorded before the emails are sent: a failed send is logged, not retried.
pub async fn claim_due_warnings(pool: &PgPool, now: DateTime<Utc>) -> Result<Vec<Uuid>, AppError> {
    let ids = sqlx::query_scalar!(
        r#"
        UPDATE users u SET inactivity_warned_at = $2
        WHERE u.deleted_at IS NULL AND u.anonymized_at IS NULL AND u.role <> 'admin'
          AND u.inactivity_warned_at IS NULL AND u.last_seen_at < $1
          AND NOT EXISTS (
              SELECT 1 FROM reservations r JOIN occurrences o ON o.reservation_id = r.id
              WHERE r.user_id = u.id AND r.deleted_at IS NULL AND r.status <> 'cancelled'
                AND o.start_time > $2
          )
        RETURNING u.id
        "#,
        warning_cutoff(now),
        now
    )
    .fetch_all(pool)
    .await?;
    Ok(ids)
}

/// Sends the warnings due at `now`. Returns how many went out.
pub async fn send_warnings(
    pool: &PgPool,
    config: &Config,
    now: DateTime<Utc>,
) -> Result<usize, AppError> {
    let anonymize_at = now + Duration::days(WARNING_DAYS);
    let mut sent = 0;
    for id in claim_due_warnings(pool, now).await? {
        match notify::send_inactivity_warning(pool, config, id, anonymize_at).await {
            Ok(()) => sent += 1,
            Err(err) => tracing::error!("Inactivity warning to user {id} failed: {err}"),
        }
    }
    Ok(sent)
}

/// Anonymizes every account that is due at `now`, each in its own transaction. Returns how
/// many were anonymized.
pub async fn anonymize_inactive(pool: &PgPool, now: DateTime<Utc>) -> Result<u64, AppError> {
    let candidates = sqlx::query_scalar!(
        r#"
        SELECT u.id FROM users u
        WHERE u.anonymized_at IS NULL AND u.role <> 'admin' AND u.id <> $3
          AND u.last_seen_at < $1
          AND (u.deleted_at IS NOT NULL OR u.inactivity_warned_at <= $2)
          -- An active account with a booking ahead is in use; a deleted one is not
          AND (u.deleted_at IS NOT NULL OR NOT EXISTS (
              SELECT 1 FROM reservations r JOIN occurrences o ON o.reservation_id = r.id
              WHERE r.user_id = u.id AND r.deleted_at IS NULL AND r.status <> 'cancelled'
                AND o.start_time > $4
          ))
        ORDER BY u.last_seen_at
        "#,
        inactive_cutoff(now),
        now - Duration::days(WARNING_DAYS),
        PLACEHOLDER_USER_ID,
        now
    )
    .fetch_all(pool)
    .await?;

    let mut anonymized = 0;
    for id in candidates {
        let mut tx = pool.begin().await?;
        // Checked again under the lock: the user may have signed in meanwhile
        let Some(account) = anonymize::lock_account(&mut tx, id).await? else {
            continue;
        };
        if !is_due(&account, now) {
            continue;
        }
        let result = anonymize::anonymize_locked(&mut tx, id, &account.email, None, now).await?;
        tx.commit().await?;
        anonymized += 1;
        tracing::info!(
            user_id = %id,
            cancelled = result.cancelled_bookings,
            outlook_bookings = result.outlook_bookings.len(),
            "Inactive account anonymized"
        );
    }
    Ok(anonymized)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utc(s: &str) -> DateTime<Utc> {
        s.parse().unwrap()
    }

    #[test]
    fn cutoffs_are_three_years_and_thirty_days() {
        let now = utc("2030-06-15T07:00:00Z");
        assert_eq!(inactive_cutoff(now), utc("2027-06-15T07:00:00Z"));
        assert_eq!(warning_cutoff(now), utc("2027-07-15T07:00:00Z"));
        // 29 February has no match three years back
        assert_eq!(
            inactive_cutoff(utc("2028-02-29T07:00:00Z")),
            utc("2025-03-01T07:00:00Z")
        );
    }
}
