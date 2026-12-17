//! Retention rules from the privacy notice, applied by the daily purge loop.
//!
//! - A booking's personal data is anonymized at the end of the calendar year (Helsinki time)
//!   after its last time ended: the title becomes a placeholder, free text and contact details
//!   are cleared, and the booking moves to one shared placeholder account. Resource, times and
//!   status stay for statistics.
//! - Bug reports, survey answers and booking feedback are deleted at the end of the calendar
//!   year after they were marked handled, or [`UNHANDLED_YEARS`] years after they were left if
//!   nobody ever handled them.
//!
//! Every step is idempotent, so a late or repeated run (the container sleeps) does no harm.

use chrono::{DateTime, Datelike, NaiveDate, NaiveTime, TimeZone, Utc};
use chrono_tz::Europe::Helsinki;
use sqlx::PgConnection;
use uuid::Uuid;

use super::models::{ANONYMIZED_NAME, anonymized_email};
use crate::{domains::auth::password::hash_password, errors::AppError};

/// The shared account anonymized bookings belong to. It is deleted and anonymized from the
/// start, so it never signs in, and has no groups.
pub const PLACEHOLDER_USER_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_00000000a001);
/// The title an anonymized booking gets
pub const ANONYMIZED_TITLE: &str = "Anonymisoitu varaus";
/// Feedback and bug reports nobody marked handled are deleted this many years after they came in
pub const UNHANDLED_YEARS: i32 = 2;

/// What one run did
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RetentionResult {
    pub bookings_anonymized: u64,
    pub bug_reports_deleted: u64,
    pub survey_responses_deleted: u64,
    pub booking_feedback_deleted: u64,
}

/// The start of the previous calendar year in Helsinki: data whose clock ran out before this
/// has been kept for the whole of the following year
pub fn previous_year_start(now: DateTime<Utc>) -> DateTime<Utc> {
    let year = now.with_timezone(&Helsinki).year() - 1;
    let date = NaiveDate::from_ymd_opt(year, 1, 1).expect("1 January exists");
    Helsinki
        .from_local_datetime(&date.and_time(NaiveTime::MIN))
        .earliest()
        .expect("midnight on 1 January exists in Helsinki")
        .with_timezone(&Utc)
}

/// The moment unhandled feedback and bug reports become due
fn unhandled_cutoff(now: DateTime<Utc>) -> DateTime<Utc> {
    now.with_timezone(&Helsinki)
        .with_year(now.with_timezone(&Helsinki).year() - UNHANDLED_YEARS)
        // 29 February: fall back to a year's worth of days
        .map(|t| t.with_timezone(&Utc))
        .unwrap_or_else(|| now - chrono::Duration::days(365 * UNHANDLED_YEARS as i64))
}

/// Creates the placeholder account if it does not exist yet
pub async fn ensure_placeholder_user(
    conn: &mut PgConnection,
    now: DateTime<Utc>,
) -> Result<(), AppError> {
    // The password is the hash of a secret nobody knows; the account is deleted anyway
    let password_hash = hash_password(&Uuid::new_v4().to_string())?;
    sqlx::query!(
        r#"
        INSERT INTO users (id, name, email, password_hash, deleted_at, anonymized_at,
                           profile_reviewed_at)
        VALUES ($1, $2, $3, $4, $5, $5, NULL)
        ON CONFLICT (id) DO NOTHING
        "#,
        PLACEHOLDER_USER_ID,
        ANONYMIZED_NAME,
        anonymized_email(PLACEHOLDER_USER_ID),
        password_hash,
        now
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Anonymizes the bookings whose last time ended before the previous calendar year.
/// Soft-deleted and cancelled bookings included; a booking without times counts from its
/// creation.
pub async fn anonymize_old_bookings(
    conn: &mut PgConnection,
    now: DateTime<Utc>,
) -> Result<u64, AppError> {
    let cutoff = previous_year_start(now);
    let due = sqlx::query_scalar!(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM reservations r
            WHERE r.anonymized_at IS NULL
              AND COALESCE(
                    (SELECT MAX(o.end_time) FROM occurrences o WHERE o.reservation_id = r.id),
                    r.created_at
                  ) < $1
        ) AS "due!"
        "#,
        cutoff
    )
    .fetch_one(&mut *conn)
    .await?;
    if !due {
        return Ok(0);
    }
    ensure_placeholder_user(conn, now).await?;
    let updated = sqlx::query!(
        r#"
        UPDATE reservations r
        SET user_id = $2, title = $3,
            description = NULL, description_rich = NULL, message_to_admins = NULL,
            admin_notes = NULL, contact_person = NULL, contact_email = NULL,
            contact_phone = NULL, cancel_reason = NULL, cancelled_by = NULL,
            anonymized_at = $4
        WHERE r.anonymized_at IS NULL
          AND COALESCE(
                (SELECT MAX(o.end_time) FROM occurrences o WHERE o.reservation_id = r.id),
                r.created_at
              ) < $1
        "#,
        cutoff,
        PLACEHOLDER_USER_ID,
        ANONYMIZED_TITLE,
        now
    )
    .execute(&mut *conn)
    .await?;
    Ok(updated.rows_affected())
}

/// Deletes handled feedback and bug reports after the following calendar year, and unhandled
/// ones after [`UNHANDLED_YEARS`] years
pub async fn purge_old_feedback(
    conn: &mut PgConnection,
    now: DateTime<Utc>,
    result: &mut RetentionResult,
) -> Result<(), AppError> {
    let handled_cutoff = previous_year_start(now);
    let unhandled_cutoff = unhandled_cutoff(now);
    result.bug_reports_deleted = sqlx::query!(
        "DELETE FROM bug_reports WHERE handled_at < $1 OR (handled_at IS NULL AND created_at < $2)",
        handled_cutoff,
        unhandled_cutoff
    )
    .execute(&mut *conn)
    .await?
    .rows_affected();
    result.survey_responses_deleted = sqlx::query!(
        "DELETE FROM survey_responses \
         WHERE handled_at < $1 OR (handled_at IS NULL AND created_at < $2)",
        handled_cutoff,
        unhandled_cutoff
    )
    .execute(&mut *conn)
    .await?
    .rows_affected();
    result.booking_feedback_deleted = sqlx::query!(
        "DELETE FROM reservation_feedback \
         WHERE handled_at < $1 OR (handled_at IS NULL AND created_at < $2)",
        handled_cutoff,
        unhandled_cutoff
    )
    .execute(&mut *conn)
    .await?
    .rows_affected();
    Ok(())
}

/// Applies every rule above in one transaction
pub async fn run(conn: &mut PgConnection, now: DateTime<Utc>) -> Result<RetentionResult, AppError> {
    let mut result = RetentionResult {
        bookings_anonymized: anonymize_old_bookings(conn, now).await?,
        ..Default::default()
    };
    purge_old_feedback(conn, now, &mut result).await?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utc(s: &str) -> DateTime<Utc> {
        s.parse().unwrap()
    }

    #[test]
    fn previous_year_start_is_helsinki_new_year() {
        // 1 January 2027 00:00 in Helsinki is 22:00 UTC the day before
        assert_eq!(
            previous_year_start(utc("2028-06-15T12:00:00Z")),
            utc("2026-12-31T22:00:00Z")
        );
        // Just after midnight on New Year's Day in Helsinki, the new year already counts
        assert_eq!(
            previous_year_start(utc("2027-12-31T22:30:00Z")),
            utc("2026-12-31T22:00:00Z")
        );
        assert_eq!(
            previous_year_start(utc("2027-12-31T21:30:00Z")),
            utc("2025-12-31T22:00:00Z")
        );
    }

    #[test]
    fn unhandled_cutoff_is_two_years_back() {
        assert_eq!(
            unhandled_cutoff(utc("2028-03-01T10:00:00Z")),
            utc("2026-03-01T10:00:00Z")
        );
        // 29 February has no match two years back
        assert_eq!(
            unhandled_cutoff(utc("2028-02-29T10:00:00Z")),
            utc("2028-02-29T10:00:00Z") - chrono::Duration::days(730)
        );
    }
}
