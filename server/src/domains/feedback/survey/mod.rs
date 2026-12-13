//! Satisfaction survey: "how do you like Kuutar, 1–5", with optional written feedback and
//! suggestions. When to ask is decided here, on the server: everyone who has had a booking,
//! each at a random moment of their own within the spread period, and again once the
//! cooldown since their last answer or dismissal has passed (see [`sampling`]).

pub mod db;
pub mod models;
pub mod routes;
pub mod sampling;
