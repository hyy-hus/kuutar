use axum::{Json, extract::State};

use super::{bug_reports, models::FeedbackCounts};
use crate::{
    domains::{
        auth::{AuthState, extractor::AuthUser},
        users::models::Role,
    },
    errors::AppError,
};

/// GET /feedback/counts
#[utoipa::path(
    get,
    path = "/feedback/counts",
    tag = "Feedback",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Unhandled feedback the requester can see", body = FeedbackCounts),
        (status = 401, description = "Unauthorized"),
    )
)]
#[tracing::instrument(skip(state, user))]
pub async fn feedback_counts(
    State(state): State<AuthState>,
    user: AuthUser,
) -> Result<Json<FeedbackCounts>, AppError> {
    let bug_reports_open = if user.role == Role::Admin {
        bug_reports::db::open_count(&state.pool).await?
    } else {
        0
    };
    Ok(Json(FeedbackCounts { bug_reports_open }))
}
