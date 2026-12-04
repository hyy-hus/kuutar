//! System-wide settings. For now the default booking window (#36), which resources follow
//! unless they set their own.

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
        .with_state(state)
}
