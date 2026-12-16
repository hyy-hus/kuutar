use axum::{
    Json,
    extract::{Path, Query, State},
};
use chrono::Utc;
use uuid::Uuid;

use super::{
    db,
    models::{
        MAX_ACCOUNTS, MAX_MENTIONS, MIN_QUERY_CHARS, PrivacyReport, PrivacySearchQuery,
        PrivacySearchResult, ReportAudit,
    },
};
use crate::{
    domains::{
        audit::{db as audit_db, models::AuditQuery},
        auth::{AuthState, extractor::RequireAdmin},
        feedback::models::search_pattern,
    },
    errors::AppError,
};

#[utoipa::path(
    get,
    path = "/privacy/search",
    tag = "Privacy",
    security(("bearer_auth" = [])),
    params(PrivacySearchQuery),
    responses(
        (status = 200, description = "Accounts and other stored fields that contain the text", body = PrivacySearchResult),
        (status = 400, description = "The search is shorter than three characters"),
        (status = 403, description = "Admin required"),
    )
)]
pub async fn search(
    State(state): State<AuthState>,
    RequireAdmin(_admin): RequireAdmin,
    Query(query): Query<PrivacySearchQuery>,
) -> Result<Json<PrivacySearchResult>, AppError> {
    let q = query.q.trim();
    if q.chars().count() < MIN_QUERY_CHARS {
        return Err(AppError::BadRequest(format!(
            "Search with at least {MIN_QUERY_CHARS} characters."
        )));
    }
    let pattern = search_pattern(Some(q)).unwrap_or_default();
    let accounts = db::search_accounts(&state.pool, &pattern, MAX_ACCOUNTS).await?;
    let mut mentions = db::search_mentions(&state.pool, &pattern, MAX_MENTIONS + 1).await?;
    let more_mentions = mentions.len() as i64 > MAX_MENTIONS;
    mentions.truncate(MAX_MENTIONS as usize);
    Ok(Json(PrivacySearchResult {
        accounts,
        mentions,
        more_mentions,
    }))
}

#[utoipa::path(
    get,
    path = "/privacy/users/{id}",
    tag = "Privacy",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "User ID")),
    responses(
        (status = 200, description = "Everything stored about the account", body = PrivacyReport),
        (status = 403, description = "Admin required"),
        (status = 404, description = "No such account"),
    )
)]
pub async fn report(
    State(state): State<AuthState>,
    RequireAdmin(_admin): RequireAdmin,
    Path(id): Path<Uuid>,
) -> Result<Json<PrivacyReport>, AppError> {
    let pool = &state.pool;
    let profile = db::profile(pool, id).await?.ok_or(AppError::NotFound)?;
    let email = profile.email.clone();
    let audit = audit_db::list(
        pool,
        &AuditQuery {
            person: Some(id),
            ..Default::default()
        },
    )
    .await?;
    Ok(Json(PrivacyReport {
        generated_at: Utc::now(),
        tags: db::tags(pool, id).await?,
        moderates: db::moderates(pool, id).await?,
        reservations: db::reservations(pool, id).await?,
        contact_on_other_bookings: db::contact_on_other_bookings(pool, id, &email).await?,
        feedback: db::feedback(pool, id).await?,
        surveys: db::surveys(pool, id).await?,
        bug_reports: db::bug_reports(pool, id).await?,
        reminders: db::reminders(pool, id).await?,
        news_read_count: db::news_read_count(pool, id).await?,
        calendar_feed: db::calendar_feed(pool, id).await?,
        sessions: db::sessions(pool, id).await?,
        sign_in_codes: db::sign_in_codes(pool, &email).await?,
        failed_sign_in_codes: db::failed_sign_in_codes(pool, &email).await?,
        rate_limit_attempts: db::rate_limit_attempts(pool, id, &email).await?,
        audit: ReportAudit {
            total: audit.total,
            events: audit.events,
        },
        profile,
    }))
}
