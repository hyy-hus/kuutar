//! Finding a person and their upcoming bookings. Separate from the admin `users` domain so
//! that only names leave it, and only those of people with bookings the caller could see.

pub mod db;
pub mod models;
pub mod routes;

use axum::{Router, routing::get};

use crate::domains::auth::AuthState;

pub fn router(state: AuthState) -> Router {
    Router::new()
        .route("/", get(routes::search_people))
        .route("/{id}", get(routes::get_person))
        .route("/{id}/reservations", get(routes::list_person_reservations))
        .with_state(state)
}
