use axum::{
    Json,
    extract::{Query, State},
};

use super::{
    db,
    models::{AuditPage, AuditQuery},
};
use crate::{
    domains::auth::{AuthState, extractor::RequireAdmin},
    errors::AppError,
};

#[utoipa::path(
    get,
    path = "/audit",
    tag = "Audit",
    security(("bearer_auth" = [])),
    params(AuditQuery),
    responses(
        (status = 200, description = "Recorded events matching the filters, newest first, 50 a page", body = AuditPage),
        (status = 403, description = "Admin required")
    )
)]
pub async fn list_events(
    State(state): State<AuthState>,
    RequireAdmin(_admin): RequireAdmin,
    Query(query): Query<AuditQuery>,
) -> Result<Json<AuditPage>, AppError> {
    Ok(Json(db::list(&state.pool, &query).await?))
}
