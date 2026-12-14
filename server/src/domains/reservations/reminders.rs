//! Reminder emails (#101): the booker gets an email about [`REMIND_BEFORE_HOURS`] before each
//! booking (a reservation's occurrences that share a start time). Runs every five minutes
//! (`REMINDER_SCHEDULER_SECONDS`) in one instance at a time (a Postgres advisory lock), and is
//! driven by the database, so a restart or a missed cycle loses nothing and sends nothing twice.
//!
//! A booking is reminded when
//! - its reservation is a confirmed Kuutar reservation and its owner's account exists,
//! - reminders are on for at least one of its resources: the resource says `on`, or it says
//!   `default` and they are on system-wide,
//! - it was booked at least [`REMIND_BEFORE_HOURS`] before it starts (whoever booked a time
//!   for later today does not need a reminder), and
//! - it starts in more than [`MIN_LEAD_MINUTES`] but at most [`REMIND_BEFORE_HOURS`].

use std::time::Duration as StdDuration;

use chrono::{DateTime, Duration, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    config::Config,
    domains::{email_templates::notify, settings::db as settings_db},
    errors::AppError,
};

/// Arbitrary key for the advisory lock that keeps a single instance sending
const LOCK_KEY: i64 = 0x4b55_5554_5245_4d31;
/// How long before a booking the reminder goes out
pub const REMIND_BEFORE_HOURS: i64 = 24;
/// A booking that starts sooner than this is not reminded any more (after downtime, say)
pub const MIN_LEAD_MINUTES: i64 = 60;

/// Starts the background loop
pub fn spawn(pool: PgPool, config: Config) {
    let interval = StdDuration::from_secs(config.reminder_scheduler_seconds.max(1));
    tokio::spawn(async move {
        loop {
            match run_cycle(&pool, &config, Utc::now()).await {
                Ok(Some(sent)) if sent > 0 => tracing::info!("Sent {sent} booking reminders"),
                Ok(_) => {}
                Err(err) => tracing::error!("Booking reminder cycle failed: {err}"),
            }
            tokio::time::sleep(interval).await;
        }
    });
}

/// One cycle at `now`: claims the bookings that are due a reminder and emails them. Returns
/// how many emails went out, or `None` when another instance holds the lock.
pub async fn run_cycle(
    pool: &PgPool,
    config: &Config,
    now: DateTime<Utc>,
) -> Result<Option<usize>, AppError> {
    if config.smtp_host.is_none() {
        return Ok(Some(0));
    }

    // The advisory lock belongs to this connection and is released if the process dies
    let mut lock_conn = pool.acquire().await?;
    let locked = sqlx::query_scalar!("SELECT pg_try_advisory_lock($1)", LOCK_KEY)
        .fetch_one(&mut *lock_conn)
        .await?
        .unwrap_or(false);
    if !locked {
        return Ok(None);
    }

    let result = send_due(pool, config, now).await;

    if let Err(err) = sqlx::query!("SELECT pg_advisory_unlock($1)", LOCK_KEY)
        .fetch_one(&mut *lock_conn)
        .await
    {
        tracing::warn!("Could not release the booking reminder lock: {err}");
    }
    result.map(Some)
}

async fn send_due(pool: &PgPool, config: &Config, now: DateTime<Utc>) -> Result<usize, AppError> {
    let mut sent = 0;
    for (reservation_id, start_time) in claim_due(pool, now).await? {
        // Claimed before sending: a failed send is logged, not retried, which is better than
        // risking a second email
        match notify::send_reminder(pool, config, reservation_id, start_time).await {
            Ok(()) => sent += 1,
            Err(err) => tracing::error!(
                "Reminder email for reservation {reservation_id} at {start_time} failed: {err}"
            ),
        }
    }
    Ok(sent)
}

/// Records every booking that is due a reminder at `now` as reminded and returns them as
/// (reservation, start time).
pub async fn claim_due(
    pool: &PgPool,
    now: DateTime<Utc>,
) -> Result<Vec<(Uuid, DateTime<Utc>)>, AppError> {
    let globally_on = settings_db::reminders_enabled(pool).await?;
    let lead = Duration::hours(REMIND_BEFORE_HOURS);
    let rows = sqlx::query!(
        r#"
        INSERT INTO reservation_reminders (reservation_id, start_time, user_id)
        SELECT o.reservation_id, o.start_time, r.user_id
        FROM occurrences o
        JOIN reservations r ON r.id = o.reservation_id
        JOIN users u ON u.id = r.user_id AND u.deleted_at IS NULL
        JOIN resources res ON res.id = o.resource_id
        WHERE r.status = 'confirmed' AND r.deleted_at IS NULL AND r.source = 'kuutar'
          AND o.start_time > $2 AND o.start_time <= $3
        GROUP BY o.reservation_id, o.start_time, r.user_id
        HAVING bool_or(res.reminders = 'on' OR (res.reminders = 'default' AND $1))
           AND min(o.created_at) <= o.start_time - make_interval(hours => $4::int)
        ON CONFLICT (reservation_id, start_time) DO NOTHING
        RETURNING reservation_id, start_time
        "#,
        globally_on,
        now + Duration::minutes(MIN_LEAD_MINUTES),
        now + lead,
        REMIND_BEFORE_HOURS as i32,
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| (row.reservation_id, row.start_time))
        .collect())
}
