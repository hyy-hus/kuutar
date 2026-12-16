//! Calendar files (#31): a personal feed of the user's own bookings behind a secret link that
//! calendar apps subscribe to, and the `.ics` builder the "Add to calendar" download uses.

pub mod db;
pub mod ics;
pub mod routes;

use axum::{
    Router,
    routing::{get, post},
};

use crate::domains::auth::AuthState;

pub fn router(state: AuthState) -> Router {
    Router::new()
        .route("/feed", get(routes::get_feed))
        .route("/feed/reset", post(routes::reset_feed))
        .route("/feeds/{file}", get(routes::get_feed_file))
        .with_state(state)
}
