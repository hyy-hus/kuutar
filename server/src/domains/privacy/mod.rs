//! Finding everything stored about a person, for GDPR access requests (admins only).
//!
//! The search looks at accounts (soft-deleted ones included) and at every free-text and
//! contact field that may name someone, such as booking descriptions, contact details on
//! other people's bookings, feedback and bug reports. The report lists everything linked to
//! one account and doubles as its JSON export. Every request is recorded in the audit log as
//! a read of personal data.
//!
//! An account can then be anonymized for an erasure request, and single stored fields
//! cleared; see [`anonymize`].

pub mod anonymize;
pub mod db;
pub mod inactivity;
pub mod models;
pub mod retention;
pub mod routes;

use axum::{
    Router,
    routing::{get, post},
};

use crate::domains::auth::AuthState;

pub fn router(state: AuthState) -> Router {
    Router::new()
        .route("/search", get(routes::search))
        .route("/users/{id}", get(routes::report))
        .route("/users/{id}/anonymize", post(routes::anonymize_user))
        .route("/clear-field", post(routes::clear_field))
        .with_state(state)
}
