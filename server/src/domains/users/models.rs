use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;
use validator::{Validate, ValidateEmail};

use crate::utils::{
    redact::{Redacted, redact_option},
    trim::{deserialize_trimmed_option_string, deserialize_trimmed_string},
};
use std::fmt;

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct User {
    pub id: Uuid,
    /// Groups the user belongs to (any number, including none)
    pub group_ids: Vec<Uuid>,
    pub role: Role,
    pub name: String,
    pub email: String,
    pub default_contact_person: Option<String>,
    pub default_contact_email: Option<String>,
    pub default_contact_phone: Option<String>,
    /// Preferred language code (`fi`, `sv` or `en`), used for emails.
    pub language: String,
    /// When the user last checked and confirmed their profile; null if never
    pub profile_reviewed_at: Option<DateTime<Utc>>,
    /// Reminder emails the day before a booking
    pub email_reminders: bool,
    /// Emails asking for feedback after a booking (the request can still be answered in the app)
    pub email_feedback_requests: bool,
    /// Copies of booking emails when someone names this user's email as the contact
    pub email_contact_copies: bool,
    /// The last sign-in (at day precision), or the account's creation if never signed in.
    /// Inactive accounts are anonymized three years after it.
    pub last_seen_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// The admin acting as the current user (impersonation)
#[derive(Debug, Serialize, ToSchema)]
pub struct Impersonator {
    pub id: Uuid,
    pub name: String,
    pub email: String,
}

/// The current user, plus the admin behind the session when an admin is acting as them
#[derive(Debug, Serialize, ToSchema)]
pub struct MeResponse {
    #[serde(flatten)]
    pub user: User,
    pub impersonator: Option<Impersonator>,
    /// Resources whose reservations this user decides as a moderator (empty for admins,
    /// who decide all of them, and for everyone else)
    pub moderated_resource_ids: Vec<uuid::Uuid>,
    /// The user has to check their profile before using the app. Never true while an admin
    /// acts as the user.
    pub profile_review_due: bool,
    /// Emails to the account's address cannot be delivered (it does not exist), so only
    /// sign-in codes are sent there. The user is asked to fix or confirm it. Never set while
    /// an admin acts as the user.
    pub email_problem: Option<crate::domains::email_log::blocks::EmailProblem>,
}

#[derive(Deserialize, Validate, ToSchema)]
pub struct CreateUser {
    /// Groups the user joins; none is fine
    #[serde(default)]
    pub group_ids: Vec<Uuid>,

    #[serde(deserialize_with = "deserialize_trimmed_string")]
    #[validate(length(min = 1, message = "Name is required"))]
    pub name: String,

    #[serde(deserialize_with = "deserialize_trimmed_string")]
    #[validate(email(message = "Invalid email address format"))]
    pub email: String,

    #[validate(length(min = 8, message = "Password must be at least 8 characters"))]
    pub password: String,

    /// Preferred language code (`fi`, `sv` or `en`); defaults to `fi`.
    #[validate(custom(function = "crate::utils::lang::validate_language"))]
    pub language: Option<String>,
}

#[derive(Deserialize, Validate, ToSchema)]
pub struct UpdateUser {
    #[serde(default, deserialize_with = "deserialize_trimmed_option_string")]
    pub name: Option<String>,

    #[serde(default, deserialize_with = "deserialize_trimmed_option_string")]
    #[validate(email(message = "Invalid email address format"))]
    pub email: Option<String>,

    #[serde(default)]
    #[validate(length(min = 8, message = "Password must be at least 8 characters"))]
    pub password: Option<String>,

    /// Replaces the user's groups when given
    pub group_ids: Option<Vec<Uuid>>,

    /// Empty string clears the value; omitted leaves it unchanged.
    #[serde(default, deserialize_with = "deserialize_trimmed_option_string")]
    #[validate(length(max = 255))]
    pub default_contact_person: Option<String>,

    /// Empty string clears the value; omitted leaves it unchanged.
    #[serde(default, deserialize_with = "deserialize_trimmed_option_string")]
    #[validate(custom(function = "validate_optional_email"))]
    pub default_contact_email: Option<String>,

    /// Empty string clears the value; omitted leaves it unchanged.
    #[serde(default, deserialize_with = "deserialize_trimmed_option_string")]
    #[validate(length(max = 64))]
    pub default_contact_phone: Option<String>,

    /// Preferred language code: `fi`, `sv` or `en`.
    #[validate(custom(function = "crate::utils::lang::validate_language"))]
    pub language: Option<String>,

    /// Omitted leaves the setting unchanged
    #[serde(default)]
    pub email_reminders: Option<bool>,
    #[serde(default)]
    pub email_feedback_requests: Option<bool>,
    #[serde(default)]
    pub email_contact_copies: Option<bool>,
}

// Hand-written so passwords never reach the logs
impl fmt::Debug for CreateUser {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CreateUser")
            .field("group_ids", &self.group_ids)
            .field("name", &self.name)
            .field("email", &self.email)
            .field("password", &Redacted)
            .field("language", &self.language)
            .finish()
    }
}

impl fmt::Debug for UpdateUser {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UpdateUser")
            .field("name", &self.name)
            .field("email", &self.email)
            .field("password", &redact_option(&self.password))
            .field("group_ids", &self.group_ids)
            .field("default_contact_person", &self.default_contact_person)
            .field("default_contact_email", &self.default_contact_email)
            .field("default_contact_phone", &self.default_contact_phone)
            .field("language", &self.language)
            .field("email_reminders", &self.email_reminders)
            .field("email_feedback_requests", &self.email_feedback_requests)
            .field("email_contact_copies", &self.email_contact_copies)
            .finish()
    }
}

fn validate_optional_email(value: &str) -> Result<(), validator::ValidationError> {
    if value.is_empty() || value.validate_email() {
        Ok(())
    } else {
        Err(validator::ValidationError::new("email"))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[sqlx(type_name = "user_role", rename_all = "lowercase")]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Admin,
    User,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_redacts_passwords() {
        let create = CreateUser {
            group_ids: vec![],
            name: "Test".into(),
            email: "user@example.test".into(),
            password: "hunter2-secret".into(),
            language: None,
        };
        let update = UpdateUser {
            name: None,
            email: None,
            password: Some("hunter2-secret".into()),
            group_ids: None,
            default_contact_person: None,
            default_contact_email: None,
            default_contact_phone: None,
            language: None,
            email_reminders: None,
            email_feedback_requests: None,
            email_contact_copies: None,
        };
        let out = format!("{create:?} {update:?}");
        assert!(!out.contains("hunter2-secret"), "{out}");
        assert!(out.contains("password: Some(<redacted>)"), "{out}");
    }
}
