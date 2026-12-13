//! Feedback from the people who use Kuutar: bug reports, the satisfaction survey and
//! post-reservation feedback. Every kind shares the "handled" columns (`handled_at`,
//! `handled_by`, `admin_notes`) and the [`models::HandledUpdate`] input that sets them.

pub mod bug_reports;
pub mod models;
pub mod reservation;
pub mod routes;
pub mod settings;
pub mod survey;

use axum::{
    Router,
    routing::{get, patch, post},
};

use crate::domains::auth::AuthState;

pub fn router(state: AuthState) -> Router {
    use bug_reports::routes as bugs;
    use reservation::routes as bookings;
    use survey::routes as surveys;
    Router::new()
        .route("/counts", get(routes::feedback_counts))
        .route(
            "/settings",
            get(routes::get_feedback_settings).put(routes::update_feedback_settings),
        )
        .route(
            "/bug-reports",
            post(bugs::create_bug_report).get(bugs::list_bug_reports),
        )
        .route(
            "/bug-reports/{id}",
            get(bugs::get_bug_report).patch(bugs::update_bug_report),
        )
        .route("/survey", post(surveys::answer_survey))
        .route("/survey/prompt", get(surveys::survey_prompt))
        .route("/survey/dismiss", post(surveys::dismiss_survey))
        .route("/surveys", get(surveys::list_survey_responses))
        .route("/surveys/summary", get(surveys::survey_summary))
        .route("/surveys/{id}", patch(surveys::update_survey_response))
        .route(
            "/reservation-requests",
            get(bookings::pending_feedback_requests),
        )
        .route(
            "/reservation-requests/{id}",
            get(bookings::get_feedback_request).post(bookings::answer_feedback_request),
        )
        .route(
            "/reservation-requests/{id}/dismiss",
            post(bookings::dismiss_feedback_request),
        )
        .route("/reservations", get(bookings::list_reservation_feedback))
        .route(
            "/reservations/summary",
            get(bookings::reservation_feedback_summary),
        )
        .route(
            "/reservations/{id}",
            get(bookings::get_reservation_feedback).patch(bookings::update_reservation_feedback),
        )
        .with_state(state)
}
