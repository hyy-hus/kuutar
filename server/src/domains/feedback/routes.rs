use axum::{Json, extract::State};
use validator::Validate;

use super::{
    bug_reports,
    models::{FeedbackCounts, FeedbackSettings, UpdateFeedbackSettings},
    reservation, settings, survey,
};
use crate::{
    domains::{
        auth::{
            AuthState,
            extractor::{AuthUser, RequireAdmin},
        },
        moderation::viewer::Viewer,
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
    let viewer = Viewer::load(&state.pool, Some(&user)).await?;
    let reservation_feedback_open = if viewer.is_staff() {
        reservation::db::open_count(&state.pool, &(&viewer).into()).await?
    } else {
        0
    };
    if user.role != Role::Admin {
        return Ok(Json(FeedbackCounts {
            bug_reports_open: 0,
            surveys_unread: 0,
            reservation_feedback_open,
        }));
    }
    Ok(Json(FeedbackCounts {
        bug_reports_open: bug_reports::db::open_count(&state.pool).await?,
        surveys_unread: survey::db::unread_count(&state.pool).await?,
        reservation_feedback_open,
    }))
}

/// GET /feedback/settings
#[utoipa::path(
    get,
    path = "/feedback/settings",
    tag = "Feedback",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Feedback settings", body = FeedbackSettings),
        (status = 403, description = "Admin required"),
    )
)]
pub async fn get_feedback_settings(
    State(state): State<AuthState>,
    RequireAdmin(_admin): RequireAdmin,
) -> Result<Json<FeedbackSettings>, AppError> {
    Ok(Json(settings::get(&state.pool).await?))
}

/// PUT /feedback/settings
#[utoipa::path(
    put,
    path = "/feedback/settings",
    tag = "Feedback",
    security(("bearer_auth" = [])),
    request_body = UpdateFeedbackSettings,
    responses(
        (status = 200, description = "Settings saved", body = FeedbackSettings),
        (status = 403, description = "Admin required"),
        (status = 422, description = "Out of range"),
    )
)]
pub async fn update_feedback_settings(
    State(state): State<AuthState>,
    RequireAdmin(_admin): RequireAdmin,
    Json(payload): Json<UpdateFeedbackSettings>,
) -> Result<Json<FeedbackSettings>, AppError> {
    payload.validate()?;
    settings::save(&state.pool, &payload).await?;
    Ok(Json(settings::get(&state.pool).await?))
}
