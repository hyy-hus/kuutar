use axum::{
    Json,
    extract::{Query, State},
    http::StatusCode,
};
use chrono::{Duration, Utc};

use super::{
    blocks::{self, BlockedAddress, UnblockRequest},
    db,
    models::{DeliveryQuery, DeliverySummary, MAX_DAYS, SyncReport},
    tem,
};
use crate::{
    domains::auth::{AuthState, extractor::RequireAdmin},
    errors::AppError,
};

/// How email delivery has gone
#[utoipa::path(
    get,
    path = "/email/delivery",
    tag = "Email",
    params(DeliveryQuery),
    security(("bearer_auth" = [])),
    responses((status = 200, body = DeliverySummary), (status = 403))
)]
pub async fn delivery(
    State(state): State<AuthState>,
    RequireAdmin(_admin): RequireAdmin,
    Query(query): Query<DeliveryQuery>,
) -> Result<Json<DeliverySummary>, AppError> {
    let days = query.days.unwrap_or(30).clamp(1, MAX_DAYS);
    let since = Utc::now() - Duration::days(days);
    let sync = db::sync_state(&state.pool).await?;
    Ok(Json(DeliverySummary {
        status_enabled: state.config.tem_enabled(),
        synced_at: sync.synced_at,
        sync_error: sync.last_error,
        days,
        totals: db::totals(&state.pool, since).await?,
        by_kind: db::by_kind(&state.pool, since).await?,
        problem_domains: db::problem_domains(&state.pool, since).await?,
        failures: db::recent_failures(&state.pool, since).await?,
    }))
}

/// Reads delivery statuses from the mail service now
#[utoipa::path(
    post,
    path = "/email/sync",
    tag = "Email",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, body = SyncReport),
        (status = 400, description = "Delivery statuses are not configured"),
        (status = 403)
    )
)]
pub async fn sync(
    State(state): State<AuthState>,
    RequireAdmin(_admin): RequireAdmin,
) -> Result<Json<SyncReport>, AppError> {
    Ok(Json(
        tem::sync(&state.pool, &state.config, Utc::now()).await?,
    ))
}

/// Addresses that are no longer emailed because they do not exist, newest first
#[utoipa::path(
    get,
    path = "/email/blocks",
    tag = "Email",
    security(("bearer_auth" = [])),
    responses((status = 200, body = Vec<BlockedAddress>), (status = 403))
)]
pub async fn list_blocks(
    State(state): State<AuthState>,
    RequireAdmin(_admin): RequireAdmin,
) -> Result<Json<Vec<BlockedAddress>>, AppError> {
    Ok(Json(blocks::list(&state.pool).await?))
}

/// Emails the address again. If it still does not exist, the next status sync blocks it again.
#[utoipa::path(
    post,
    path = "/email/blocks/remove",
    tag = "Email",
    request_body = UnblockRequest,
    security(("bearer_auth" = [])),
    responses((status = 204), (status = 403), (status = 404))
)]
pub async fn remove_block(
    State(state): State<AuthState>,
    RequireAdmin(_admin): RequireAdmin,
    Json(request): Json<UnblockRequest>,
) -> Result<StatusCode, AppError> {
    if blocks::unblock(&state.pool, &request.email).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(AppError::NotFound)
    }
}
