use axum::{
    Json,
    extract::{Query, State},
};
use chrono::{Duration, Utc};

use super::{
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
