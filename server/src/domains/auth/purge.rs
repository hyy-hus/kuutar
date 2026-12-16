use std::time::Duration;

use sqlx::PgPool;

use super::{db, rate_limit};
use crate::domains::{audit::db as audit_db, email_log::db as email_log_db};

/// Starts a background loop that daily deletes long-expired and long-revoked refresh tokens
/// and old rate limit counters and audit events.
pub fn spawn(pool: PgPool) {
    tokio::spawn(async move {
        loop {
            match db::purge_stale_tokens(&pool).await {
                Ok(0) => {}
                Ok(n) => tracing::info!("Purged {n} stale refresh tokens"),
                Err(err) => tracing::error!("Refresh token purge failed: {err}"),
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
            tokio::time::sleep(Duration::from_secs(24 * 60 * 60)).await;
        }
    });
}
