use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// One recorded request, before it is saved
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewAuditEvent {
    pub actor_id: Option<Uuid>,
    pub impersonator_id: Option<Uuid>,
    pub session_id: Option<Uuid>,
    pub method: String,
    pub route: String,
    pub target_type: Option<String>,
    pub target_id: Option<String>,
    pub status: u16,
    pub ip: Option<String>,
    pub user_agent: Option<String>,
    pub fields: Vec<String>,
}

/// A person in the log, by the account's current name and email; both are null when the
/// account has been removed
#[derive(Debug, Serialize, ToSchema)]
pub struct AuditPerson {
    pub id: Uuid,
    pub name: Option<String>,
    pub email: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AuditEvent {
    pub id: i64,
    pub at: DateTime<Utc>,
    /// Who did it; null for requests without a signed-in user (e.g. a failed sign-in)
    pub actor: Option<AuditPerson>,
    /// The admin behind the session when they acted as the actor
    pub impersonator: Option<AuditPerson>,
    pub method: String,
    /// The route pattern, e.g. `/reservations/{id}/cancel`
    pub route: String,
    /// The route's first segment, e.g. `reservations`
    pub target_type: Option<String>,
    pub target_id: Option<String>,
    /// The target's name, when it is a user, reservation or resource that still exists
    pub target_label: Option<String>,
    /// HTTP status of the response; 400 and up failed
    pub status: i16,
    pub ip: Option<String>,
    pub user_agent: Option<String>,
    /// Names of the fields sent (never their values)
    pub fields: Vec<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AuditPage {
    pub events: Vec<AuditEvent>,
    /// Events matching the filters, across all pages
    pub total: i64,
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AuditQuery {
    /// Events by this user, by an admin acting as them, or targeting their account
    pub person: Option<Uuid>,
    /// Route's first segment, e.g. `reservations`
    pub target_type: Option<String>,
    pub target_id: Option<String>,
    /// From this time on
    pub from: Option<DateTime<Utc>>,
    /// Before this time
    pub to: Option<DateTime<Utc>>,
    /// Only requests that failed (status 400 and up)
    #[serde(default)]
    pub failed: bool,
    /// Page number, from 1; 50 events a page
    pub page: Option<i64>,
}
