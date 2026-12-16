//! Finding everything stored about a person, for GDPR access requests (admins only).
//!
//! The search looks at accounts (soft-deleted ones included) and at every free-text and
//! contact field that may name someone, such as booking descriptions, contact details on
//! other people's bookings, feedback and bug reports. The report lists everything linked to
//! one account and doubles as its JSON export. Every request is recorded in the audit log as
//! a read of personal data.

pub mod db;
pub mod models;
pub mod routes;

use axum::{Router, routing::get};

use crate::domains::auth::AuthState;

pub fn router(state: AuthState) -> Router {
    Router::new()
        .route("/search", get(routes::search))
        .route("/users/{id}", get(routes::report))
        .with_state(state)
}
