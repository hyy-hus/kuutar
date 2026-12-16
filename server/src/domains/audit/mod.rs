//! Audit log (#32): who changed what, signed in, acted as someone else or read personal data,
//! kept for a year.
//!
//! [`middleware::record`] writes one row per recorded request after the handler has run:
//! every POST, PUT, PATCH and DELETE, and GETs of the routes in
//! [`middleware::PERSONAL_DATA_READS`] by a signed-in user, except a few routine POSTs that
//! change nothing (refreshing a session, checking conflicts, previews, marking news read). It stores the matched route, the
//! actor from the bearer token (and the admin behind it when impersonating), the target (the
//! route's first segment and first path parameter, or the id of a created record), the
//! status, IP and user agent, and the **names** of the fields sent, never their values.
//!
//! Sign-ins carry no token, so the account is looked up from the email sent: a successful
//! sign-in records it as the actor, a failed one as the target. A failed audit insert is
//! logged and never fails the request.

pub mod db;
pub mod middleware;
pub mod models;
pub mod routes;

use axum::{Router, routing::get};

use crate::domains::auth::AuthState;

pub fn router(state: AuthState) -> Router {
    Router::new()
        .route("/", get(routes::list_events))
        .with_state(state)
}
