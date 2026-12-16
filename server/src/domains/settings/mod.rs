//! System-wide settings: the default booking window (#36) and whether reminder emails are on
//! (#101), which resources follow unless they set their own, and the profile check interval
//! (#35).

pub mod db;
pub mod models;
pub mod routes;
pub mod window;

use axum::{Router, routing::get};

use crate::domains::auth::AuthState;

pub fn router(state: AuthState) -> Router {
    Router::new()
        .route(
            "/booking",
            get(routes::get_booking_settings).put(routes::update_booking_settings),
        )
        .route(
            "/profile",
            get(routes::get_profile_settings).put(routes::update_profile_settings),
        )
        .with_state(state)
}
