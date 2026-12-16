use axum::{Json, extract::State};

use super::{
    db,
    models::{BookingSettings, ProfileSettings, UpdateBookingSettings},
    window,
};
use crate::{
    domains::auth::{
        AuthState,
        extractor::{AuthUser, RequireAdmin},
    },
    errors::AppError,
};

async fn current(state: &AuthState) -> Result<BookingSettings, AppError> {
    let booking_window = db::default_window(&state.pool).await?;
    Ok(BookingSettings {
        booking_window,
        booking_window_state: window::state(booking_window, chrono::Utc::now()),
        reminders_enabled: db::reminders_enabled(&state.pool).await?,
    })
}

#[utoipa::path(
    get,
    path = "/settings/booking",
    tag = "Settings",
    responses((status = 200, description = "System-wide booking settings", body = BookingSettings))
)]
pub async fn get_booking_settings(
    State(state): State<AuthState>,
) -> Result<Json<BookingSettings>, AppError> {
    Ok(Json(current(&state).await?))
}

#[utoipa::path(
    put,
    path = "/settings/booking",
    tag = "Settings",
    security(("bearer_auth" = [])),
    request_body = UpdateBookingSettings,
    responses(
        (status = 200, description = "Settings saved", body = BookingSettings),
        (status = 400, description = "Invalid booking window"),
        (status = 403, description = "Admin required")
    )
)]
pub async fn update_booking_settings(
    State(state): State<AuthState>,
    RequireAdmin(_admin): RequireAdmin,
    Json(payload): Json<UpdateBookingSettings>,
) -> Result<Json<BookingSettings>, AppError> {
    if let Some(rule) = payload.booking_window {
        db::save_default_window(&state.pool, rule).await?;
    }
    if let Some(enabled) = payload.reminders_enabled {
        db::save_reminders_enabled(&state.pool, enabled).await?;
    }
    Ok(Json(current(&state).await?))
}

#[utoipa::path(
    get,
    path = "/settings/profile",
    tag = "Settings",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "System-wide profile settings", body = ProfileSettings))
)]
pub async fn get_profile_settings(
    State(state): State<AuthState>,
    _user: AuthUser,
) -> Result<Json<ProfileSettings>, AppError> {
    Ok(Json(db::profile_settings(&state.pool).await?))
}

#[utoipa::path(
    put,
    path = "/settings/profile",
    tag = "Settings",
    security(("bearer_auth" = [])),
    request_body = ProfileSettings,
    responses(
        (status = 200, description = "Settings saved", body = ProfileSettings),
        (status = 400, description = "Invalid interval"),
        (status = 403, description = "Admin required")
    )
)]
pub async fn update_profile_settings(
    State(state): State<AuthState>,
    RequireAdmin(_admin): RequireAdmin,
    Json(payload): Json<ProfileSettings>,
) -> Result<Json<ProfileSettings>, AppError> {
    db::save_profile_settings(&state.pool, payload).await?;
    Ok(Json(db::profile_settings(&state.pool).await?))
}
