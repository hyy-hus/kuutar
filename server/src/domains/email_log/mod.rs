//! What happened to the emails Kuutar sends. Every email goes out through [`send`], which
//! records one row per recipient. Once a day (and when an admin asks) [`tem::sync`] reads from
//! Scaleway Transactional Email whether each one was delivered or failed, and the admin page
//! summarizes it. Without `TEM_SECRET_KEY` the rows stay "accepted". An address the
//! receiving server said does not exist is blocked ([`blocks`]) and no longer emailed.

pub mod blocks;
pub mod db;
pub mod models;
pub mod routes;
pub mod tem;

use axum::{
    Router,
    routing::{get, post},
};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{config::Config, domains::auth::AuthState, errors::AppError, utils::mail};

pub fn router(state: AuthState) -> Router {
    Router::new()
        .route("/delivery", get(routes::delivery))
        .route("/sync", post(routes::sync))
        .route("/blocks", get(routes::list_blocks))
        .route("/blocks/remove", post(routes::remove_block))
        .with_state(state)
}

/// What an email is and whom it concerns, for the log
#[derive(Debug, Clone, Copy)]
pub struct Outgoing {
    /// Template key, `sign_in_code` or `template_test`
    pub kind: &'static str,
    pub user_id: Option<Uuid>,
    pub reservation_id: Option<Uuid>,
}

/// Sends an email and records it. A failed send is recorded as failed and returned as an
/// error; a failure to record is only logged, since the email has gone out.
///
/// Blocked addresses are left out (except for sign-in codes): a blocked `cc` is dropped, and
/// when the `to` is blocked the `cc` gets the email alone. With nobody left nothing is sent.
#[allow(clippy::too_many_arguments)]
pub async fn send(
    pool: &PgPool,
    config: &Config,
    meta: Outgoing,
    to: &str,
    cc: Option<&str>,
    subject: &str,
    html: String,
    text: String,
) -> Result<(), AppError> {
    let mut recipients: Vec<(&str, &'static str)> = std::iter::once((to, "to"))
        .chain(cc.map(|cc| (cc, "cc")))
        .collect();
    if meta.kind != "sign_in_code" {
        let addresses: Vec<&str> = recipients.iter().map(|(address, _)| *address).collect();
        let blocked = blocks::blocked_among(pool, &addresses)
            .await
            .unwrap_or_else(|err| {
                tracing::error!("Could not read blocked addresses: {err}");
                Default::default()
            });
        let now = chrono::Utc::now();
        for (address, _) in &recipients {
            if blocked.contains(&address.trim().to_lowercase())
                && let Err(err) = blocks::count_skipped(pool, address, now).await
            {
                tracing::error!("Could not count a skipped email: {err}");
            }
        }
        recipients.retain(|(address, _)| !blocked.contains(&address.trim().to_lowercase()));
    }
    let Some(&(first, _)) = recipients.first() else {
        return Ok(());
    };
    let copy = recipients.get(1).map(|(address, _)| *address);

    let result = mail::send_email(config, first, copy, subject, html, text).await;
    let (reply, error) = match &result {
        Ok(None) => return Ok(()), // nothing was sent
        Ok(Some(reply)) => (Some(reply.as_str()), None),
        Err(err) => (None, Some(err.to_string())),
    };
    for (recipient, role) in recipients {
        if mail::is_undeliverable(recipient) {
            continue;
        }
        if let Err(err) = db::insert(
            pool,
            meta,
            recipient,
            role,
            subject,
            reply,
            error.as_deref(),
        )
        .await
        {
            tracing::error!("Could not record a sent email: {err}");
        }
    }
    result.map(|_| ())
}

/// Sends a sign-in code to the account's email
pub async fn send_sign_in_code(
    pool: &PgPool,
    config: &Config,
    user_id: Uuid,
    email: &str,
    code: &str,
) -> Result<(), AppError> {
    let (subject, html, text) = mail::otp_message(code);
    let meta = Outgoing {
        kind: "sign_in_code",
        user_id: Some(user_id),
        reservation_id: None,
    };
    send(pool, config, meta, email, None, subject, html, text).await
}
