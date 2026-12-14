use axum::{Json, extract::State};

use super::{
    db,
    models::{BookingSettings, UpdateBookingSettings},
    window,
};
use crate::{
    domains::auth::{AuthState, extractor::RequireAdmin},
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
