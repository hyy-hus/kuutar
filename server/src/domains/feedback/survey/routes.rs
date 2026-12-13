use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use chrono::Utc;
use uuid::Uuid;
use validator::Validate;

use super::{
    db,
    models::{
        SurveyAnswer, SurveyListQuery, SurveyPage, SurveyPrompt, SurveyResponse, SurveySummary,
        SurveySummaryQuery,
    },
    sampling,
};
use crate::{
    domains::{
        auth::{
            AuthState,
            extractor::{AuthUser, RequireAdmin},
        },
        feedback::{models::HandledUpdate, settings},
    },
    errors::AppError,
};

/// Whether `user` should see the survey now
async fn should_ask(state: &AuthState, user: &AuthUser) -> Result<bool, AppError> {
    // An admin acting as someone must not answer for them
    if user.impersonator_id.is_some() {
        return Ok(false);
    }
    let settings = settings::get(&state.pool).await?;
    if !settings.survey_enabled {
        return Ok(false);
    }
    let schedule = sampling::Schedule {
        started_at: settings.survey_started_at,
        spread_days: settings.survey_spread_days,
        cooldown_days: settings.survey_cooldown_days,
    };
    let e = db::eligibility(&state.pool, user.id).await?;
    let due = sampling::due_at(user.id, schedule, e.last_response);
    Ok(e.has_used_kuutar && due.is_some_and(|due| due <= Utc::now()))
}

/// Refuses an answer or dismissal that the user was not asked for
async fn require_asked(state: &AuthState, user: &AuthUser) -> Result<(), AppError> {
    if user.impersonator_id.is_some() {
        return Err(AppError::Forbidden(
            "The survey cannot be answered while acting as another user.".into(),
        ));
    }
    if !should_ask(state, user).await? {
        return Err(AppError::Conflict(
            "The survey is not open for this user.".into(),
        ));
    }
    Ok(())
}

/// GET /feedback/survey/prompt
#[utoipa::path(
    get,
    path = "/feedback/survey/prompt",
    tag = "Feedback",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Whether to show the survey to the requester", body = SurveyPrompt),
        (status = 401, description = "Unauthorized"),
    )
)]
#[tracing::instrument(skip(state, user))]
pub async fn survey_prompt(
    State(state): State<AuthState>,
    user: AuthUser,
) -> Result<Json<SurveyPrompt>, AppError> {
    Ok(Json(SurveyPrompt {
        show: should_ask(&state, &user).await?,
    }))
}

/// POST /feedback/survey
#[utoipa::path(
    post,
    path = "/feedback/survey",
    tag = "Feedback",
    security(("bearer_auth" = [])),
    request_body = SurveyAnswer,
    responses(
        (status = 204, description = "Answer saved"),
        (status = 403, description = "Acting as another user"),
        (status = 409, description = "The survey is not open for this user"),
        (status = 422, description = "Invalid answer"),
    )
)]
#[tracing::instrument(skip(state, user, payload))]
pub async fn answer_survey(
    State(state): State<AuthState>,
    user: AuthUser,
    Json(payload): Json<SurveyAnswer>,
) -> Result<StatusCode, AppError> {
    payload.validate()?;
    require_asked(&state, &user).await?;
    db::insert_answer(&state.pool, user.id, &payload).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// POST /feedback/survey/dismiss
#[utoipa::path(
    post,
    path = "/feedback/survey/dismiss",
    tag = "Feedback",
    security(("bearer_auth" = [])),
    responses(
        (status = 204, description = "Not asked again until the cooldown has passed"),
        (status = 403, description = "Acting as another user"),
        (status = 409, description = "The survey is not open for this user"),
    )
)]
#[tracing::instrument(skip(state, user))]
pub async fn dismiss_survey(
    State(state): State<AuthState>,
    user: AuthUser,
) -> Result<StatusCode, AppError> {
    require_asked(&state, &user).await?;
    db::insert_dismissal(&state.pool, user.id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// GET /feedback/surveys
#[utoipa::path(
    get,
    path = "/feedback/surveys",
    tag = "Feedback",
    security(("bearer_auth" = [])),
    params(SurveyListQuery),
    responses(
        (status = 200, description = "Survey answers, newest first", body = SurveyPage),
        (status = 403, description = "Admin required"),
    )
)]
#[tracing::instrument(skip(state, _admin))]
pub async fn list_survey_responses(
    State(state): State<AuthState>,
    RequireAdmin(_admin): RequireAdmin,
    Query(query): Query<SurveyListQuery>,
) -> Result<Json<SurveyPage>, AppError> {
    Ok(Json(db::list(&state.pool, &query).await?))
}

/// GET /feedback/surveys/summary
#[utoipa::path(
    get,
    path = "/feedback/surveys/summary",
    tag = "Feedback",
    security(("bearer_auth" = [])),
    params(SurveySummaryQuery),
    responses(
        (status = 200, description = "Ratings over the period", body = SurveySummary),
        (status = 400, description = "Invalid period"),
        (status = 403, description = "Admin required"),
    )
)]
#[tracing::instrument(skip(state, _admin))]
pub async fn survey_summary(
    State(state): State<AuthState>,
    RequireAdmin(_admin): RequireAdmin,
    Query(query): Query<SurveySummaryQuery>,
) -> Result<Json<SurveySummary>, AppError> {
    let (from, to) = query.period(Utc::now())?;
    Ok(Json(db::summary(&state.pool, from, to).await?))
}

/// PATCH /feedback/surveys/{id}
#[utoipa::path(
    patch,
    path = "/feedback/surveys/{id}",
    tag = "Feedback",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "Survey answer UUID")),
    request_body = HandledUpdate,
    responses(
        (status = 200, description = "Updated answer", body = SurveyResponse),
        (status = 403, description = "Admin required"),
        (status = 404, description = "Not found"),
    )
)]
#[tracing::instrument(skip(state, admin, payload))]
pub async fn update_survey_response(
    State(state): State<AuthState>,
    RequireAdmin(admin): RequireAdmin,
    Path(id): Path<Uuid>,
    Json(payload): Json<HandledUpdate>,
) -> Result<Json<SurveyResponse>, AppError> {
    payload.validate()?;
    db::update(&state.pool, id, &payload, admin.id).await?;
    Ok(Json(db::find(&state.pool, id).await?))
}
