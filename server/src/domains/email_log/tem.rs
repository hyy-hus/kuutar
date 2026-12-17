//! Delivery statuses from Scaleway Transactional Email (TEM). Each recipient of a message is
//! its own email there, with a status (`new`, `sending`, `sent`, `failed`, `canceled`) and the
//! receiving server's last reply. An email is found by the message id that TEM's SMTP reply
//! named, or else by recipient and sending time.

use chrono::{DateTime, Duration, Utc};
use serde::Deserialize;
use sqlx::PgPool;

use super::{blocks, db, models::SyncReport};
use crate::{config::Config, errors::AppError};

/// Older rows are no longer asked about, and still-unknown ones become `unknown`
const MAX_AGE_DAYS: i64 = 14;
/// Rows asked about in one run, each one API request
const BATCH: i64 = 200;
/// The daily run skips when a sync happened more recently than this
const STALE_AFTER_HOURS: i64 = 6;
/// How far from our sending time TEM's record may be, when matched by recipient
const MATCH_WINDOW_SECONDS: i64 = 300;

#[derive(Debug, Deserialize)]
struct EmailList {
    #[serde(default)]
    emails: Vec<TemEmail>,
}

#[derive(Debug, Deserialize)]
struct TemEmail {
    #[serde(default)]
    mail_rcpt: Option<String>,
    #[serde(default)]
    rcpt_to: Option<String>,
    #[serde(default)]
    subject: Option<String>,
    status: String,
    /// Why the service gave up, e.g. a blocklist reason
    #[serde(default)]
    status_details: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: Option<DateTime<Utc>>,
    #[serde(default)]
    last_tries: Vec<TemTry>,
}

#[derive(Debug, Deserialize)]
struct TemTry {
    tried_at: Option<DateTime<Utc>>,
    code: Option<i64>,
    #[serde(default)]
    message: String,
}

impl TemEmail {
    fn recipient(&self) -> String {
        self.mail_rcpt
            .as_deref()
            .or(self.rcpt_to.as_deref())
            .unwrap_or_default()
            .trim()
            .to_lowercase()
    }

    fn last_try(&self) -> Option<&TemTry> {
        self.last_tries.last()
    }

    fn details(&self) -> Option<String> {
        self.last_try().map(|t| match t.code {
            Some(code) => format!("{code} {}", t.message).trim().to_string(),
            None => t.message.clone(),
        })
    }
}

struct Client {
    http: reqwest::Client,
    url: String,
    key: String,
    project_id: String,
}

impl Client {
    fn from_config(config: &Config) -> Option<Self> {
        Some(Self {
            http: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(20))
                .build()
                .ok()?,
            url: format!(
                "{}/transactional-email/v1alpha1/regions/{}/emails",
                config.tem_api_url.trim_end_matches('/'),
                config.tem_region
            ),
            key: config.tem_secret_key.clone()?,
            project_id: config.tem_project_id.clone()?,
        })
    }

    async fn list(&self, query: &[(&str, String)]) -> Result<Vec<TemEmail>, AppError> {
        let response = self
            .http
            .get(&self.url)
            .header("X-Auth-Token", &self.key)
            .query(&[("project_id", self.project_id.as_str())])
            .query(query)
            .send()
            .await
            .map_err(|e| AppError::InternalServerError(format!("TEM request failed: {e}")))?;
        let status = response.status();
        if !status.is_success() {
            return Err(AppError::InternalServerError(format!(
                "TEM answered {status}"
            )));
        }
        let list: EmailList = response
            .json()
            .await
            .map_err(|e| AppError::InternalServerError(format!("Unexpected TEM reply: {e}")))?;
        Ok(list.emails)
    }

    /// TEM's record for one row
    async fn find(&self, row: &db::Pending) -> Result<Option<TemEmail>, AppError> {
        let candidates = match &row.tem_message_id {
            Some(id) => self.list(&[("message_id", id.clone())]).await?,
            None => {
                let window = Duration::seconds(MATCH_WINDOW_SECONDS);
                self.list(&[
                    ("mail_rcpt", row.recipient.clone()),
                    ("since", (row.sent_at - window).to_rfc3339()),
                    ("until", (row.sent_at + window).to_rfc3339()),
                    ("page_size", "50".to_string()),
                ])
                .await?
            }
        };
        Ok(best_match(candidates, row))
    }
}

/// The candidate for this recipient with the same subject, closest in time
fn best_match(candidates: Vec<TemEmail>, row: &db::Pending) -> Option<TemEmail> {
    candidates
        .into_iter()
        .filter(|e| e.recipient() == row.recipient)
        .filter(|e| e.subject.as_deref().is_none_or(|s| s == row.subject))
        .min_by_key(|e| (e.created_at - row.sent_at).num_seconds().abs())
}

/// Reads the outcome of every pending row and stores it
pub async fn sync(
    pool: &PgPool,
    config: &Config,
    now: DateTime<Utc>,
) -> Result<SyncReport, AppError> {
    let Some(client) = Client::from_config(config) else {
        return Err(AppError::BadRequest(
            "Delivery statuses are not configured (TEM_SECRET_KEY, TEM_PROJECT_ID)".to_string(),
        ));
    };
    let result = run(pool, &client, now).await;
    let error = result.as_ref().err().map(ToString::to_string);
    db::save_sync_state(pool, now, error.as_deref()).await?;
    result
}

async fn run(pool: &PgPool, client: &Client, now: DateTime<Utc>) -> Result<SyncReport, AppError> {
    let max_age = Duration::days(MAX_AGE_DAYS);
    let mut report = SyncReport::default();
    for row in db::pending(pool, now, max_age, BATCH).await? {
        report.checked += 1;
        let Some(email) = client.find(&row).await? else {
            continue;
        };
        match email.status.as_str() {
            "sent" => {
                let at = email
                    .last_try()
                    .and_then(|t| t.tried_at)
                    .or(email.updated_at)
                    .unwrap_or(email.created_at);
                db::set_outcome(
                    pool,
                    row.id,
                    "delivered",
                    Some(at),
                    email.details().as_deref(),
                    now,
                )
                .await?;
                report.delivered += 1;
                // A delivered email (a sign-in code, say) shows the address works again
                if blocks::unblock(pool, &row.recipient).await? {
                    report.unblocked += 1;
                }
            }
            "failed" | "canceled" => {
                let details = email.details();
                db::set_outcome(pool, row.id, "failed", None, details.as_deref(), now).await?;
                report.failed += 1;
                if blocks::is_dead_address(details.as_deref(), email.status_details.as_deref())
                    && blocks::block(pool, &row.recipient, details.as_deref(), row.id, now).await?
                {
                    report.blocked += 1;
                }
            }
            // Still being delivered: ask again next time
            _ => {}
        }
    }
    report.unknown = db::expire_pending(pool, now, max_age).await? as usize;
    Ok(report)
}

/// The daily run: syncs unless it is off or was done within the last few hours. Errors are
/// logged, not returned, so the caller's own work goes on.
pub async fn sync_if_stale(pool: &PgPool, config: &Config, now: DateTime<Utc>) {
    if !config.tem_enabled() {
        return;
    }
    match db::sync_state(pool).await {
        Ok(state)
            if state
                .synced_at
                .is_some_and(|at| now - at < Duration::hours(STALE_AFTER_HOURS)) =>
        {
            return;
        }
        Ok(_) => {}
        Err(err) => {
            tracing::error!("Could not read the email sync state: {err}");
            return;
        }
    }
    match sync(pool, config, now).await {
        Ok(report) if report != SyncReport::default() => tracing::info!(
            "Email statuses: {} checked, {} delivered, {} failed, {} unknown, {} blocked, {} unblocked",
            report.checked,
            report.delivered,
            report.failed,
            report.unknown,
            report.blocked,
            report.unblocked
        ),
        Ok(_) => {}
        Err(err) => tracing::error!("Email status sync failed: {err}"),
    }
}
