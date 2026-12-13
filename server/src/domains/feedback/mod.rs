//! Feedback from the people who use Kuutar: bug reports for now, later satisfaction surveys
//! and post-reservation feedback. Every kind shares the "handled" columns (`handled_at`,
//! `handled_by`, `admin_notes`) and the [`models::HandledUpdate`] input that sets them.

pub mod bug_reports;
pub mod models;
pub mod routes;

use axum::{
    Router,
    routing::{get, post},
};

use crate::domains::auth::AuthState;

pub fn router(state: AuthState) -> Router {
    Router::new()
        .route("/counts", get(routes::feedback_counts))
        .route(
            "/bug-reports",
            post(bug_reports::routes::create_bug_report).get(bug_reports::routes::list_bug_reports),
        )
        .route(
            "/bug-reports/{id}",
            get(bug_reports::routes::get_bug_report).patch(bug_reports::routes::update_bug_report),
        )
        .with_state(state)
}
