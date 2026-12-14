use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// A person as other signed-in users see them: a name and nothing else
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, sqlx::FromRow)]
pub struct Person {
    pub id: Uuid,
    pub name: String,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct PeopleQuery {
    /// Part of the name, at least two characters
    pub q: String,
}

/// Shortest search the API answers, so it can't list everyone
pub const MIN_QUERY_CHARS: usize = 2;
/// Most people one search returns
pub const MAX_RESULTS: i64 = 8;
/// How far back a booking makes a person findable
pub const FINDABLE_DAYS: i64 = 365;
