use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use chrono::{Duration, Utc};
use uuid::Uuid;
use validator::Validate;

use super::{
    db::{self, Scope},
    models::{
        FeedbackRequest, ReservationFeedback, ReservationFeedbackAnswer,
        ReservationFeedbackListQuery, ReservationFeedbackPage, ReservationFeedbackSummaryQuery,
        ResourceFeedbackSummary,
    },
};
use crate::{
    domains::{
        auth::{AuthState, extractor::AuthUser},
        feedback::{models::HandledUpdate, settings},
        moderation::viewer::Viewer,
    },
    errors::AppError,
};

/// The caller's scope, or 403 unless they are an admin or a moderator
async fn staff_scope(state: &AuthState, user: &AuthUser) -> Result<Scope, AppError> {
    let viewer = Viewer::load(&state.pool, Some(user)).await?;
    if !viewer.is_staff() {
        return Err(AppError::Forbidden(
            "Only admins and moderators can see booking feedback.".into(),
        ));
    }
    Ok(Scope::from(&viewer))
}

/// The request, if it belongs to the caller; 404 otherwise, so ids reveal nothing
async fn own_request(
    state: &AuthState,
    user: &AuthUser,
    id: Uuid,
) -> Result<FeedbackRequest, AppError> {
    let (request, owner) = db::find_request(&state.pool, id).await?;
    if owner != Some(user.id) {
        return Err(AppError::NotFound);
    }
    Ok(request)
}

fn refuse_impersonation(user: &AuthUser) -> Result<(), AppError> {
    if user.impersonator_id.is_some() {
        return Err(AppError::Forbidden(
            "Feedback cannot be given while acting as another user.".into(),
        ));
    }
    Ok(())
}

/// GET /feedback/reservation-requests
#[utoipa::path(
    get,
    path = "/feedback/reservation-requests",
    tag = "Feedback",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "The requester's ended bookings that are waiting for feedback, newest first", body = Vec<FeedbackRequest>),
        (status = 401, description = "Unauthorized"),
    )
)]
#[tracing::instrument(skip(state, user))]
pub async fn pending_feedback_requests(
    State(state): State<AuthState>,
    user: AuthUser,
) -> Result<Json<Vec<FeedbackRequest>>, AppError> {
    if user.impersonator_id.is_some() {
        return Ok(Json(vec![]));
    }
    if !settings::get(&state.pool)
        .await?
        .reservation_feedback_enabled
    {
        return Ok(Json(vec![]));
    }
    Ok(Json(
        db::pending_for_user(&state.pool, user.id, Utc::now()).await?,
    ))
}

/// GET /feedback/reservation-requests/{id}
#[utoipa::path(
    get,
    path = "/feedback/reservation-requests/{id}",
    tag = "Feedback",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "Feedback request UUID")),
    responses(
        (status = 200, description = "One of the requester's own requests, e.g. from the email link", body = FeedbackRequest),
        (status = 404, description = "Not found, or not the requester's"),
    )
)]
#[tracing::instrument(skip(state, user))]
pub async fn get_feedback_request(
    State(state): State<AuthState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<FeedbackRequest>, AppError> {
    Ok(Json(own_request(&state, &user, id).await?))
}

/// POST /feedback/reservation-requests/{id}
#[utoipa::path(
    post,
    path = "/feedback/reservation-requests/{id}",
    tag = "Feedback",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "Feedback request UUID")),
    request_body = ReservationFeedbackAnswer,
    responses(
        (status = 204, description = "Answer saved"),
        (status = 403, description = "Acting as another user"),
        (status = 404, description = "Not found, or not the requester's"),
        (status = 409, description = "Already answered"),
        (status = 422, description = "Invalid answer"),
    )
)]
#[tracing::instrument(skip(state, user, payload))]
pub async fn answer_feedback_request(
    State(state): State<AuthState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Json(payload): Json<ReservationFeedbackAnswer>,
) -> Result<StatusCode, AppError> {
    payload.validate()?;
    refuse_impersonation(&user)?;
    let request = own_request(&state, &user, id).await?;
    let resource_ids: Vec<Uuid> = request.resources.iter().map(|r| r.id).collect();
    let normalized = payload.normalized(&resource_ids);
    if !db::answer(&state.pool, id, &payload, &normalized).await? {
        return Err(AppError::Conflict(
            "This booking already has feedback.".into(),
        ));
    }
    Ok(StatusCode::NO_CONTENT)
}

/// POST /feedback/reservation-requests/{id}/dismiss
#[utoipa::path(
    post,
    path = "/feedback/reservation-requests/{id}/dismiss",
    tag = "Feedback",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "Feedback request UUID")),
    responses(
        (status = 204, description = "No longer shown on the front page"),
        (status = 403, description = "Acting as another user"),
        (status = 404, description = "Not found, or not the requester's"),
    )
)]
#[tracing::instrument(skip(state, user))]
pub async fn dismiss_feedback_request(
    State(state): State<AuthState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    refuse_impersonation(&user)?;
    own_request(&state, &user, id).await?;
    db::dismiss(&state.pool, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// GET /feedback/reservations
#[utoipa::path(
    get,
    path = "/feedback/reservations",
    tag = "Feedback",
    security(("bearer_auth" = [])),
    params(ReservationFeedbackListQuery),
    responses(
        (status = 200, description = "Booking feedback on resources the requester moderates (all for admins), newest first", body = ReservationFeedbackPage),
        (status = 403, description = "Admin or moderator required"),
    )
)]
#[tracing::instrument(skip(state, user))]
pub async fn list_reservation_feedback(
    State(state): State<AuthState>,
    user: AuthUser,
    Query(query): Query<ReservationFeedbackListQuery>,
) -> Result<Json<ReservationFeedbackPage>, AppError> {
    let scope = staff_scope(&state, &user).await?;
    Ok(Json(db::list(&state.pool, &scope, &query).await?))
}

/// GET /feedback/reservations/summary
#[utoipa::path(
    get,
    path = "/feedback/reservations/summary",
    tag = "Feedback",
    security(("bearer_auth" = [])),
    params(ReservationFeedbackSummaryQuery),
    responses(
        (status = 200, description = "Answers per resource over the period", body = Vec<ResourceFeedbackSummary>),
        (status = 400, description = "Invalid period"),
        (status = 403, description = "Admin or moderator required"),
    )
)]
#[tracing::instrument(skip(state, user))]
pub async fn reservation_feedback_summary(
    State(state): State<AuthState>,
    user: AuthUser,
    Query(query): Query<ReservationFeedbackSummaryQuery>,
) -> Result<Json<Vec<ResourceFeedbackSummary>>, AppError> {
    let days = query.days.unwrap_or(90);
    if !(1..=1095).contains(&days) {
        return Err(AppError::BadRequest("days must be 1–1095".into()));
    }
    let scope = staff_scope(&state, &user).await?;
    let from = Utc::now() - Duration::days(days);
    Ok(Json(db::summary(&state.pool, &scope, from).await?))
}

/// GET /feedback/reservations/{id}
#[utoipa::path(
    get,
    path = "/feedback/reservations/{id}",
    tag = "Feedback",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "Feedback UUID")),
    responses(
        (status = 200, description = "One answer", body = ReservationFeedback),
        (status = 403, description = "Admin or moderator required"),
        (status = 404, description = "Not found, or about resources the requester does not moderate"),
    )
)]
#[tracing::instrument(skip(state, user))]
pub async fn get_reservation_feedback(
    State(state): State<AuthState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ReservationFeedback>, AppError> {
    let scope = staff_scope(&state, &user).await?;
    Ok(Json(db::find(&state.pool, &scope, id).await?))
}

/// PATCH /feedback/reservations/{id}
#[utoipa::path(
    patch,
    path = "/feedback/reservations/{id}",
    tag = "Feedback",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "Feedback UUID")),
    request_body = HandledUpdate,
    responses(
        (status = 200, description = "Updated answer", body = ReservationFeedback),
        (status = 403, description = "Admin or moderator required"),
        (status = 404, description = "Not found, or about resources the requester does not moderate"),
    )
)]
#[tracing::instrument(skip(state, user, payload))]
pub async fn update_reservation_feedback(
    State(state): State<AuthState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Json(payload): Json<HandledUpdate>,
) -> Result<Json<ReservationFeedback>, AppError> {
    payload.validate()?;
    let scope = staff_scope(&state, &user).await?;
    // Checks the scope before changing anything
    db::find(&state.pool, &scope, id).await?;
    db::update(&state.pool, id, &payload, user.id).await?;
    Ok(Json(db::find(&state.pool, &scope, id).await?))
}
