//! Moderators (#34): users or groups who decide the reservations of given resources or
//! collections. Read from the database on every request, so a change applies at once.

pub mod db;
pub mod models;
pub mod viewer;

pub use viewer::Viewer;
