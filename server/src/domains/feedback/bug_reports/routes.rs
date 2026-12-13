use axum::{
    Json,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header::USER_AGENT},
};
use uuid::Uuid;
use validator::Validate;

use super::{
    db::{self, Sender},
    models::{BugReport, BugReportPage, NewBugReport},
};
use crate::{
    domains::{
        auth::{
            AuthState,
            extractor::{ClientIp, OptionalAuthUser, RequireAdmin},
            rate_limit::{self, Limit},
        },
        feedback::models::{FeedbackListQuery, HandledUpdate},
    },
    errors::AppError,
};

/// Bug reports per IP from guests
const GUEST_LIMIT: Limit = Limit {
    action: "bug_report_ip",
    max: 5,
    window_secs: 60 * 60,
};
/// Bug reports per signed-in user
const USER_LIMIT: Limit = Limit {
    action: "bug_report_user",
    max: 20,
    window_secs: 60 * 60,
};

/// POST /feedback/bug-reports
#[utoipa::path(
    post,
    path = "/feedback/bug-reports",
    tag = "Feedback",
    request_body = NewBugReport,
    responses(
        (status = 204, description = "Report received"),
        (status = 400, description = "Invalid report"),
        (status = 429, description = "Too many reports; see Retry-After"),
    )
)]
#[tracing::instrument(skip(state, user, headers, payload))]
pub async fn create_bug_report(
    State(state): State<AuthState>,
    OptionalAuthUser(user): OptionalAuthUser,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Json(mut payload): Json<NewBugReport>,
) -> Result<StatusCode, AppError> {
    payload.message = payload.message.trim().to_string();
    payload.validate()?;

    let (limit, key) = match &user {
        Some(user) => (USER_LIMIT, Some(user.id.to_string())),
        None => (GUEST_LIMIT, ip),
    };
    rate_limit::check(&state.pool, limit, key.as_deref()).await?;
    rate_limit::record(&state.pool, limit, key.as_deref()).await?;

    let user_agent = headers
        .get(USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(|ua| ua.chars().take(200).collect());
    let sender = Sender {
        user_id: user.as_ref().map(|u| u.id),
        impersonator_id: user.as_ref().and_then(|u| u.impersonator_id),
        user_agent,
    };
    let id = db::create(&state.pool, &payload, sender).await?;
    tracing::info!(%id, "Bug report received");
    Ok(StatusCode::NO_CONTENT)
}

/// GET /feedback/bug-reports
#[utoipa::path(
    get,
    path = "/feedback/bug-reports",
    tag = "Feedback",
    security(("bearer_auth" = [])),
    params(FeedbackListQuery),
    responses(
        (status = 200, description = "Bug reports, newest first", body = BugReportPage),
        (status = 403, description = "Admin required"),
    )
)]
#[tracing::instrument(skip(state, _admin))]
pub async fn list_bug_reports(
    State(state): State<AuthState>,
    RequireAdmin(_admin): RequireAdmin,
    Query(query): Query<FeedbackListQuery>,
) -> Result<Json<BugReportPage>, AppError> {
    Ok(Json(db::list(&state.pool, &query).await?))
}

/// GET /feedback/bug-reports/{id}
#[utoipa::path(
    get,
    path = "/feedback/bug-reports/{id}",
    tag = "Feedback",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "Bug report UUID")),
    responses(
        (status = 200, description = "Bug report", body = BugReport),
        (status = 403, description = "Admin required"),
        (status = 404, description = "Not found"),
    )
)]
#[tracing::instrument(skip(state, _admin))]
pub async fn get_bug_report(
    State(state): State<AuthState>,
    RequireAdmin(_admin): RequireAdmin,
    Path(id): Path<Uuid>,
) -> Result<Json<BugReport>, AppError> {
    Ok(Json(db::find(&state.pool, id).await?))
}

/// PATCH /feedback/bug-reports/{id}
#[utoipa::path(
    patch,
    path = "/feedback/bug-reports/{id}",
    tag = "Feedback",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "Bug report UUID")),
    request_body = HandledUpdate,
    responses(
        (status = 200, description = "Updated bug report", body = BugReport),
        (status = 403, description = "Admin required"),
        (status = 404, description = "Not found"),
    )
)]
#[tracing::instrument(skip(state, admin, payload))]
pub async fn update_bug_report(
    State(state): State<AuthState>,
    RequireAdmin(admin): RequireAdmin,
    Path(id): Path<Uuid>,
    Json(payload): Json<HandledUpdate>,
) -> Result<Json<BugReport>, AppError> {
    payload.validate()?;
    db::update(&state.pool, id, &payload, admin.id).await?;
    Ok(Json(db::find(&state.pool, id).await?))
}
