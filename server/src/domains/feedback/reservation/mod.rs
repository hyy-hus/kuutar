//! Post-reservation feedback: once a booking has ended, its owner is asked how it went, how
//! many came, and whether anything was wrong or broke. A request is a row in
//! `reservation_feedback`, made by the [`scheduler`] for each booking (a reservation's
//! occurrences that share a start time, one per resource) and emailed the next morning.
//! Admins see every answer; moderators see those about the resources they moderate.

pub mod db;
pub mod models;
pub mod routes;
pub mod scheduler;
