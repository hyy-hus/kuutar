//! Satisfaction survey: "how do you like Kuutar, 1–5", with optional written feedback and
//! suggestions. Who is asked is decided here, on the server: a stable random share of the
//! users who have used Kuutar, re-drawn every quarter, and never anyone within the cooldown
//! of their last answer or dismissal.

pub mod db;
pub mod models;
pub mod routes;
pub mod sampling;
