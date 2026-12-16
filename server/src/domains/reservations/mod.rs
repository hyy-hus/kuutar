pub mod db;
pub mod models;
pub mod past;
pub mod reminders;
pub mod routes;

use crate::domains::auth::AuthState;
use axum::{
    Router,
    routing::{get, post},
};

pub fn router(state: AuthState) -> Router {
    Router::new()
        .route(
            "/",
            get(routes::list_reservations).post(routes::create_reservation),
        )
        .route("/me", get(routes::list_my_reservations))
        .route("/me/past", get(past::list_my_past_bookings))
        .route(
            "/check-conflicts",
            post(routes::check_reservation_conflicts),
        )
        .route("/batch-import", post(routes::batch_import_reservations))
        .route(
            "/{id}",
            get(routes::get_reservation)
                .patch(routes::update_reservation)
                .delete(routes::delete_reservation),
        )
        .route("/{id}/calendar.ics", get(routes::get_reservation_ics))
        .route("/{id}/cancel", post(routes::cancel_reservation))
        .route("/{id}/split", post(routes::split_reservation))
        .with_state(state)
}
