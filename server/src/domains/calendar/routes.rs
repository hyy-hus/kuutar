use axum::{
    Json,
    extract::{Path, State},
    http::header,
    response::{IntoResponse, Response},
};
use chrono::{Duration, Utc};
use serde::Serialize;
use utoipa::ToSchema;

use super::{
    db,
    ics::{CalendarOptions, build_calendar},
};
use crate::{
    domains::auth::{AuthState, extractor::RequireOwnAccount},
    errors::AppError,
};

/// How far back the feed reaches; later bookings are all included
const FEED_HISTORY_DAYS: i64 = 90;

/// The secret part of the user's calendar feed link
#[derive(Debug, Serialize, ToSchema)]
pub struct CalendarFeed {
    /// The feed is at `/calendar/feeds/{token}.ics`
    pub token: String,
}

/// "Kuutar: omat varaukset" in the user's language
fn feed_name(app_name: &str, language: &str) -> String {
    let mine = match language {
        "sv" => "mina bokningar",
        "en" => "my bookings",
        _ => "omat varaukset",
    };
    format!("{app_name}: {mine}")
}

/// An `.ics` response; `download` names the file to save it as
pub(crate) fn ics_response(body: String, download: Option<&str>) -> Response {
    let mut response = (
        [
            (header::CONTENT_TYPE, "text/calendar; charset=utf-8"),
            (header::CACHE_CONTROL, "private, max-age=900"),
        ],
        body,
    )
        .into_response();
    if let Some(file) = download
        && let Ok(value) = format!("attachment; filename=\"{file}\"").parse()
    {
        response
            .headers_mut()
            .insert(header::CONTENT_DISPOSITION, value);
    }
    response
}

#[utoipa::path(
    get,
    path = "/calendar/feed",
    tag = "Calendar",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "The user's calendar feed, created on first use", body = CalendarFeed),
        (status = 403, description = "Not available while acting as another user")
    )
)]
pub async fn get_feed(
    State(state): State<AuthState>,
    RequireOwnAccount(user): RequireOwnAccount,
) -> Result<Json<CalendarFeed>, AppError> {
    let token = db::feed_token(&state.pool, user.id).await?;
    Ok(Json(CalendarFeed { token }))
}

#[utoipa::path(
    post,
    path = "/calendar/feed/reset",
    tag = "Calendar",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "A new link; the old one stops working", body = CalendarFeed),
        (status = 403, description = "Not available while acting as another user")
    )
)]
pub async fn reset_feed(
    State(state): State<AuthState>,
    RequireOwnAccount(user): RequireOwnAccount,
) -> Result<Json<CalendarFeed>, AppError> {
    let token = db::reset_token(&state.pool, user.id).await?;
    Ok(Json(CalendarFeed { token }))
}

#[utoipa::path(
    get,
    path = "/calendar/feeds/{file}",
    tag = "Calendar",
    params(("file" = String, Path, description = "The feed token followed by `.ics`")),
    responses(
        (status = 200, description = "The user's confirmed and pending bookings from 90 days ago on", content_type = "text/calendar", body = String),
        (status = 404, description = "Unknown or reset link")
    )
)]
pub async fn get_feed_file(
    State(state): State<AuthState>,
    Path(file): Path<String>,
) -> Result<Response, AppError> {
    let token = file.strip_suffix(".ics").unwrap_or(&file);
    let Some((user_id, language)) = db::user_for_token(&state.pool, token).await? else {
        return Err(AppError::NotFound);
    };
    let now = Utc::now();
    let bookings = db::own_bookings(
        &state.pool,
        user_id,
        now - Duration::days(FEED_HISTORY_DAYS),
    )
    .await?;
    let body = build_calendar(
        &CalendarOptions {
            name: &feed_name(&state.config.app_name, &language),
            app_base_url: &state.config.app_base_url,
            language: &language,
            now,
        },
        &bookings,
    );
    Ok(ics_response(body, None))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feed_name_follows_language() {
        assert_eq!(feed_name("Kuutar", "fi"), "Kuutar: omat varaukset");
        assert_eq!(feed_name("Kuutar", "sv"), "Kuutar: mina bokningar");
        assert_eq!(feed_name("Kuutar", "en"), "Kuutar: my bookings");
    }
}
