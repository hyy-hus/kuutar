//! Reminder emails (#101): every morning at [`SEND_HOUR`]:00 Helsinki time, the bookers of
//! the next day's bookings (a reservation's occurrences that share a start time) get a
//! reminder. The task sleeps until then instead of polling. It also runs once at startup, so
//! a server that was not running at nine (e.g. scaled to zero) sends the day's reminders when
//! it starts. Driven by the database, and one instance at a time (a Postgres advisory lock),
//! so nothing is sent twice.
//!
//! A booking is reminded when
//! - its reservation is a confirmed Kuutar reservation and its owner's account exists,
//! - reminders are on for at least one of its resources: the resource says `on`, or it says
//!   `default` and they are on system-wide,
//! - it starts tomorrow (Helsinki time), and
//! - it was booked before today's send time; whoever books after that knows about it.

use std::time::Duration as StdDuration;

use chrono::{DateTime, Duration, NaiveDate, NaiveTime, TimeZone, Utc};
use chrono_tz::Europe::Helsinki;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    config::Config,
    domains::{
        email_log, email_templates::notify, privacy::inactivity, settings::db as settings_db,
    },
    errors::AppError,
};

/// Arbitrary key for the advisory lock that keeps a single instance sending
const LOCK_KEY: i64 = 0x4b55_5554_5245_4d31;
/// The reminders go out from this local hour on
pub const SEND_HOUR: u32 = 9;

/// Starts the background task: once now, then every day at the send time
pub fn spawn(pool: PgPool, config: Config) {
    tokio::spawn(async move {
        loop {
            let now = Utc::now();
            match run_cycle(&pool, &config, now).await {
                Ok(Some(sent)) if sent > 0 => tracing::info!("Sent {sent} booking reminders"),
                Ok(_) => {}
                Err(err) => tracing::error!("Booking reminder run failed: {err}"),
            }
            let wait = (next_send_time(now) - Utc::now())
                .to_std()
                .unwrap_or(StdDuration::ZERO);
            tokio::time::sleep(wait).await;
        }
    });
}

/// Local midnight of `date` and of the day after, in UTC
fn day_bounds(date: NaiveDate) -> (DateTime<Utc>, DateTime<Utc>) {
    let midnight = |date: NaiveDate| local(date, NaiveTime::MIN);
    (midnight(date), midnight(date + Duration::days(1)))
}

fn local(date: NaiveDate, time: NaiveTime) -> DateTime<Utc> {
    Helsinki
        .from_local_datetime(&date.and_time(time))
        .earliest()
        .expect("midnight and 09:00 exist in Helsinki")
        .with_timezone(&Utc)
}

/// Today's send time (Helsinki), in UTC
pub fn send_time(now: DateTime<Utc>) -> DateTime<Utc> {
    let today = now.with_timezone(&Helsinki).date_naive();
    local(today, NaiveTime::from_hms_opt(SEND_HOUR, 0, 0).unwrap())
}

/// The first send time after `now`
pub fn next_send_time(now: DateTime<Utc>) -> DateTime<Utc> {
    let today = send_time(now);
    if now < today {
        today
    } else {
        let tomorrow = now.with_timezone(&Helsinki).date_naive() + Duration::days(1);
        local(tomorrow, NaiveTime::from_hms_opt(SEND_HOUR, 0, 0).unwrap())
    }
}

/// One run at `now`: before the send time it does nothing; after it, it claims the bookings
/// of tomorrow that are due a reminder and emails them. Returns how many emails went out, or
/// `None` when another instance holds the lock.
pub async fn run_cycle(
    pool: &PgPool,
    config: &Config,
    now: DateTime<Utc>,
) -> Result<Option<usize>, AppError> {
    if config.smtp_host.is_none() || now < send_time(now) {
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

    // Statuses first, once a day, so the morning's emails are sent knowing yesterday's
    email_log::tem::sync_if_stale(pool, config, now).await;
    let result = send_due(pool, config, now).await;
    // Inactive accounts' warnings go out at the same time (privacy notice, section 6)
    match inactivity::send_warnings(pool, config, now).await {
        Ok(0) => {}
        Ok(n) => tracing::info!("Sent {n} inactive account warnings"),
        Err(err) => tracing::error!("Inactive account warnings failed: {err}"),
    }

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
/// (reservation, start time). Nothing is due before today's send time.
pub async fn claim_due(
    pool: &PgPool,
    now: DateTime<Utc>,
) -> Result<Vec<(Uuid, DateTime<Utc>)>, AppError> {
    let sent_at = send_time(now);
    if now < sent_at {
        return Ok(vec![]);
    }
    let globally_on = settings_db::reminders_enabled(pool).await?;
    let tomorrow = now.with_timezone(&Helsinki).date_naive() + Duration::days(1);
    let (from, until) = day_bounds(tomorrow);
    let rows = sqlx::query!(
        r#"
        INSERT INTO reservation_reminders (reservation_id, start_time, user_id, sent_at)
        SELECT o.reservation_id, o.start_time, r.user_id, $5
        FROM occurrences o
        JOIN reservations r ON r.id = o.reservation_id
        -- Bookers who turned reminders off are never claimed
        JOIN users u ON u.id = r.user_id AND u.deleted_at IS NULL AND u.email_reminders
        JOIN resources res ON res.id = o.resource_id
        WHERE r.status = 'confirmed' AND r.deleted_at IS NULL AND r.source = 'kuutar'
          AND o.start_time >= $2 AND o.start_time < $3
        GROUP BY o.reservation_id, o.start_time, r.user_id
        HAVING bool_or(res.reminders = 'on' OR (res.reminders = 'default' AND $1))
           AND min(o.created_at) < $4
        ON CONFLICT (reservation_id, start_time) DO NOTHING
        RETURNING reservation_id, start_time
        "#,
        globally_on,
        from,
        until,
        sent_at,
        now,
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| (row.reservation_id, row.start_time))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sends_at_nine_helsinki_time() {
        // 07:00 UTC is 09:00 in Helsinki in winter (UTC+2)
        let before = Utc.with_ymd_and_hms(2026, 12, 14, 6, 59, 0).unwrap();
        let nine = Utc.with_ymd_and_hms(2026, 12, 14, 7, 0, 0).unwrap();
        assert_eq!(send_time(before), nine);
        assert_eq!(next_send_time(before), nine);
        // At or after nine, the next one is tomorrow's
        let tomorrow = Utc.with_ymd_and_hms(2026, 12, 15, 7, 0, 0).unwrap();
        assert_eq!(next_send_time(nine), tomorrow);
        // Summer time (UTC+3)
        let summer = Utc.with_ymd_and_hms(2026, 6, 15, 12, 0, 0).unwrap();
        assert_eq!(
            send_time(summer),
            Utc.with_ymd_and_hms(2026, 6, 15, 6, 0, 0).unwrap()
        );
    }

    #[test]
    fn the_next_send_time_crosses_a_clock_change() {
        // Summer time starts on 2027-03-28; 09:00 that day is 06:00 UTC
        let evening = Utc.with_ymd_and_hms(2027, 3, 27, 18, 0, 0).unwrap();
        assert_eq!(
            next_send_time(evening),
            Utc.with_ymd_and_hms(2027, 3, 28, 6, 0, 0).unwrap()
        );
    }

    #[test]
    fn a_day_runs_from_local_midnight() {
        let (from, until) = day_bounds(NaiveDate::from_ymd_opt(2026, 12, 15).unwrap());
        assert_eq!(from, Utc.with_ymd_and_hms(2026, 12, 14, 22, 0, 0).unwrap());
        assert_eq!(until, Utc.with_ymd_and_hms(2026, 12, 15, 22, 0, 0).unwrap());
    }
}
