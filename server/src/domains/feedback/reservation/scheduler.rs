//! Makes the feedback requests and sends the request emails. Runs every ten minutes
//! (`FEEDBACK_SCHEDULER_SECONDS`) in one instance at a time (a Postgres advisory lock), and is
//! driven by what is in the database, so a restart or a missed cycle loses nothing and sends
//! nothing twice.
//!
//! - A request is made for each booking of a confirmed Kuutar reservation that ended within
//!   the last [`CREATE_WINDOW_DAYS`], but never one that ended before the feature was switched
//!   on.
//! - From 09:00 Helsinki time, requests for bookings that ended before today are emailed, at
//!   most one per reservation every [`SERIES_EMAIL_DAYS`], so a weekly series does not send an
//!   email every week. Requests that end up older than [`CREATE_WINDOW_DAYS`] are never
//!   emailed, so downtime does not lead to a burst of late emails.

use std::time::Duration as StdDuration;

use chrono::{DateTime, Duration, NaiveTime, TimeZone, Timelike, Utc};
use chrono_tz::Europe::Helsinki;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    config::Config,
    domains::{email_templates::notify, feedback::settings},
    errors::AppError,
};

/// Arbitrary key for the advisory lock that keeps a single instance scheduling
const LOCK_KEY: i64 = 0x4b55_5554_4642_4b31;
/// Bookings that ended longer ago than this are not asked about, nor emailed
pub const CREATE_WINDOW_DAYS: i64 = 3;
/// At most one request email per reservation in this many days
pub const SERIES_EMAIL_DAYS: i64 = 30;
/// The emails go out from this local hour on
const EMAIL_HOUR: u32 = 9;

/// What one cycle did
#[derive(Debug, Default, PartialEq, Eq)]
pub struct CycleReport {
    pub created: u64,
    pub emailed: usize,
}

/// Starts the background loop
pub fn spawn(pool: PgPool, config: Config) {
    let interval = StdDuration::from_secs(config.feedback_scheduler_seconds.max(1));
    tokio::spawn(async move {
        loop {
            match run_cycle(&pool, &config, Utc::now()).await {
                Ok(Some(report)) if report != CycleReport::default() => {
                    tracing::info!(
                        "Reservation feedback: {} requests made, {} emailed",
                        report.created,
                        report.emailed
                    );
                }
                Ok(_) => {}
                Err(err) => tracing::error!("Reservation feedback cycle failed: {err}"),
            }
            tokio::time::sleep(interval).await;
        }
    });
}

/// One cycle at `now`. Returns `None` when another instance holds the lock.
pub async fn run_cycle(
    pool: &PgPool,
    config: &Config,
    now: DateTime<Utc>,
) -> Result<Option<CycleReport>, AppError> {
    // The advisory lock belongs to this connection and is released if the process dies
    let mut lock_conn = pool.acquire().await?;
    let locked = sqlx::query_scalar!("SELECT pg_try_advisory_lock($1)", LOCK_KEY)
        .fetch_one(&mut *lock_conn)
        .await?
        .unwrap_or(false);
    if !locked {
        return Ok(None);
    }

    let result = cycle(pool, config, now).await;

    if let Err(err) = sqlx::query!("SELECT pg_advisory_unlock($1)", LOCK_KEY)
        .fetch_one(&mut *lock_conn)
        .await
    {
        tracing::warn!("Could not release the reservation feedback lock: {err}");
    }
    result.map(Some)
}

async fn cycle(
    pool: &PgPool,
    config: &Config,
    now: DateTime<Utc>,
) -> Result<CycleReport, AppError> {
    let settings = settings::get(pool).await?;
    let (true, Some(started_at)) = (
        settings.reservation_feedback_enabled,
        settings.reservation_feedback_started_at,
    ) else {
        return Ok(CycleReport::default());
    };

    let created = create_requests(pool, now, started_at).await?;

    let mut emailed = 0;
    if config.smtp_host.is_some() {
        for id in claim_due_emails(pool, now).await? {
            // Claimed before sending: a failed send is logged, not retried, which is better
            // than risking a second email
            match notify::send_feedback_request(pool, config, id).await {
                Ok(()) => emailed += 1,
                Err(err) => tracing::error!("Feedback request email {id} failed: {err}"),
            }
        }
    }
    Ok(CycleReport { created, emailed })
}

/// Makes a request for every booking that has ended since the later of `started_at` and the
/// window's start. Returns how many were new.
pub async fn create_requests(
    pool: &PgPool,
    now: DateTime<Utc>,
    started_at: DateTime<Utc>,
) -> Result<u64, AppError> {
    let since = started_at.max(now - Duration::days(CREATE_WINDOW_DAYS));
    let result = sqlx::query!(
        r#"
        INSERT INTO reservation_feedback (reservation_id, start_time, end_time, user_id)
        SELECT o.reservation_id, o.start_time, max(o.end_time), r.user_id
        FROM occurrences o
        JOIN reservations r ON r.id = o.reservation_id
        JOIN users u ON u.id = r.user_id AND u.deleted_at IS NULL
        WHERE r.status = 'confirmed' AND r.deleted_at IS NULL AND r.source = 'kuutar'
          -- Bookings are at most a few days long; this keeps the scan small
          AND o.start_time > $3 AND o.start_time < $1
        GROUP BY o.reservation_id, o.start_time, r.user_id
        HAVING max(o.end_time) <= $1 AND max(o.end_time) > $2
        ON CONFLICT (reservation_id, start_time) DO NOTHING
        "#,
        now,
        since,
        since - Duration::days(14),
    )
    .execute(pool)
    .await?;
    Ok(result.rows_affected())
}

/// Today's local midnight and the time the emails may start, both in UTC
fn email_times(now: DateTime<Utc>) -> (DateTime<Utc>, DateTime<Utc>) {
    let local_date = now.with_timezone(&Helsinki).date_naive();
    let at = |hour: u32| {
        Helsinki
            .from_local_datetime(&local_date.and_time(NaiveTime::from_hms_opt(hour, 0, 0).unwrap()))
            .earliest()
            .expect("midnight and 09:00 exist in Helsinki")
            .with_timezone(&Utc)
    };
    (at(0), at(EMAIL_HOUR))
}

/// Whether the morning's emails may go out at `now`
pub fn is_email_time(now: DateTime<Utc>) -> bool {
    now.with_timezone(&Helsinki).hour() >= EMAIL_HOUR
}

/// Marks the requests that are due an email as emailed and returns them. Nothing is due
/// before 09:00 local time.
pub async fn claim_due_emails(pool: &PgPool, now: DateTime<Utc>) -> Result<Vec<Uuid>, AppError> {
    if !is_email_time(now) {
        return Ok(vec![]);
    }
    let (today, _) = email_times(now);
    let ids = sqlx::query_scalar!(
        r#"
        WITH due AS (
            SELECT DISTINCT ON (f.reservation_id) f.id
            FROM reservation_feedback f
            JOIN reservations r ON r.id = f.reservation_id
            -- Without the email the request is still there to answer in the app
            JOIN users u ON u.id = f.user_id AND u.deleted_at IS NULL
                AND u.email_feedback_requests
            WHERE f.emailed_at IS NULL AND f.answered_at IS NULL AND f.dismissed_at IS NULL
              AND r.status = 'confirmed' AND r.deleted_at IS NULL
              AND f.end_time < $2
              AND f.end_time >= $3
              AND NOT EXISTS (
                  SELECT 1 FROM reservation_feedback g
                  WHERE g.reservation_id = f.reservation_id AND g.emailed_at > $4)
            ORDER BY f.reservation_id, f.end_time DESC
        )
        UPDATE reservation_feedback f SET emailed_at = $1
        FROM due WHERE f.id = due.id
        RETURNING f.id
        "#,
        now,
        today,
        now - Duration::days(CREATE_WINDOW_DAYS),
        now - Duration::days(SERIES_EMAIL_DAYS),
    )
    .fetch_all(pool)
    .await?;
    Ok(ids)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emails_start_at_nine_helsinki_time() {
        // 06:59 UTC is 08:59 in Helsinki in winter (UTC+2)
        let winter = Utc.with_ymd_and_hms(2026, 12, 14, 6, 59, 0).unwrap();
        assert!(!is_email_time(winter));
        assert!(is_email_time(winter + Duration::minutes(1)));
        // 06:00 UTC is 09:00 in summer (UTC+3)
        let summer = Utc.with_ymd_and_hms(2026, 6, 15, 6, 0, 0).unwrap();
        assert!(is_email_time(summer));
        assert!(!is_email_time(summer - Duration::minutes(1)));
    }

    #[test]
    fn today_starts_at_local_midnight() {
        let now = Utc.with_ymd_and_hms(2026, 12, 14, 10, 0, 0).unwrap();
        let (today, nine) = email_times(now);
        assert_eq!(today, Utc.with_ymd_and_hms(2026, 12, 13, 22, 0, 0).unwrap());
        assert_eq!(nine, Utc.with_ymd_and_hms(2026, 12, 14, 7, 0, 0).unwrap());
    }
}
