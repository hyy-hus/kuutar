use std::time::Duration;

use sqlx::PgPool;

use super::{db, rate_limit};
use crate::{
    domains::{
        audit::db as audit_db,
        email_log::db as email_log_db,
        privacy::{inactivity, retention},
    },
    errors::AppError,
};

/// Starts a background loop that daily deletes long-expired and long-revoked refresh tokens,
/// old sign-in codes, rate limit counters and audit events, and applies the retention rules
/// for bookings and feedback ([`retention`]) and inactive accounts ([`inactivity`]).
pub fn spawn(pool: PgPool) {
    tokio::spawn(async move {
        loop {
            match db::purge_stale_tokens(&pool).await {
                Ok(0) => {}
                Ok(n) => tracing::info!("Purged {n} stale refresh tokens"),
                Err(err) => tracing::error!("Refresh token purge failed: {err}"),
            }
            match db::purge_old_otp_codes(&pool).await {
                Ok(0) => {}
                Ok(n) => tracing::info!("Purged {n} expired sign-in codes"),
                Err(err) => tracing::error!("Sign-in code purge failed: {err}"),
            }
            if let Err(err) = rate_limit::purge_old_attempts(&pool).await {
                tracing::error!("Rate limit counter purge failed: {err}");
            }
            match audit_db::purge_old_events(&pool).await {
                Ok(0) => {}
                Ok(n) => tracing::info!("Purged {n} audit events older than a year"),
                Err(err) => tracing::error!("Audit event purge failed: {err}"),
            }
            match email_log_db::purge_old(&pool).await {
                Ok(0) => {}
                Ok(n) => tracing::info!("Purged {n} email log rows"),
                Err(err) => tracing::error!("Email log purge failed: {err}"),
            }
            match run_retention(&pool).await {
                Ok(r) if r == retention::RetentionResult::default() => {}
                Ok(r) => tracing::info!(
                    "Retention: anonymized {} bookings; deleted {} bug reports, {} survey \
                     answers, {} booking feedback rows",
                    r.bookings_anonymized,
                    r.bug_reports_deleted,
                    r.survey_responses_deleted,
                    r.booking_feedback_deleted
                ),
                Err(err) => tracing::error!("Retention run failed: {err}"),
            }
            match inactivity::anonymize_inactive(&pool, chrono::Utc::now()).await {
                Ok(0) => {}
                Ok(n) => tracing::info!("Anonymized {n} inactive accounts"),
                Err(err) => tracing::error!("Inactive account run failed: {err}"),
            }
            tokio::time::sleep(Duration::from_secs(24 * 60 * 60)).await;
        }
    });
}

async fn run_retention(pool: &PgPool) -> Result<retention::RetentionResult, AppError> {
    let mut tx = pool.begin().await?;
    let result = retention::run(&mut tx, chrono::Utc::now()).await?;
    tx.commit().await?;
    Ok(result)
}
