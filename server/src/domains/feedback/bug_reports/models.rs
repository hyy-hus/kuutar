use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;
use validator::{Validate, ValidationError};

pub const MAX_MESSAGE_CHARS: u64 = 5000;
/// Largest accepted context, as serialized JSON
pub const MAX_CONTEXT_BYTES: usize = 16 * 1024;

/// A new bug report
#[derive(Debug, Deserialize, Validate, ToSchema)]
#[validate(schema(function = "validate_reply"))]
pub struct NewBugReport {
    /// What happened, in the reporter's words
    #[validate(length(min = 1, max = MAX_MESSAGE_CHARS))]
    pub message: String,
    /// The reporter wants an answer at `reply_email`
    #[serde(default)]
    pub wants_reply: bool,
    /// Where to send the answer; required when `wants_reply` is set, ignored otherwise
    pub reply_email: Option<String>,
    /// What the client knew when the report was sent: page, versions, recent errors…
    /// Stored as is; must be a JSON object of at most 16 KiB.
    #[serde(default)]
    #[schema(value_type = std::collections::HashMap<String, serde_json::Value>)]
    #[validate(custom(function = "validate_context"))]
    pub context: serde_json::Value,
}

impl NewBugReport {
    /// The reply address to store: trimmed, and only when a reply is wanted
    pub fn reply_email(&self) -> Option<String> {
        self.wants_reply
            .then(|| {
                self.reply_email
                    .as_deref()
                    .map(str::trim)
                    .map(str::to_string)
            })
            .flatten()
    }
}

fn validate_reply(report: &NewBugReport) -> Result<(), ValidationError> {
    if !report.wants_reply {
        return Ok(());
    }
    match report.reply_email.as_deref().map(str::trim) {
        Some(email) if validator::ValidateEmail::validate_email(&email) => Ok(()),
        _ => Err(ValidationError::new("reply_email")
            .with_message("A valid reply email is required when a reply is wanted.".into())),
    }
}

fn validate_context(context: &serde_json::Value) -> Result<(), ValidationError> {
    if !context.is_object() {
        return Err(ValidationError::new("context").with_message("Must be a JSON object.".into()));
    }
    if serde_json::to_vec(context).map_or(true, |bytes| bytes.len() > MAX_CONTEXT_BYTES) {
        return Err(ValidationError::new("context").with_message("Too large.".into()));
    }
    Ok(())
}

/// A bug report in the admin list
#[derive(Debug, Serialize, sqlx::FromRow, ToSchema)]
pub struct BugReportSummary {
    pub id: Uuid,
    pub created_at: DateTime<Utc>,
    /// None for guests and deleted users
    pub user_id: Option<Uuid>,
    pub user_name: Option<String>,
    pub user_email: Option<String>,
    pub message: String,
    pub wants_reply: bool,
    pub reply_email: Option<String>,
    /// The page the report was sent from (`context.href`)
    pub page: Option<String>,
    pub handled_at: Option<DateTime<Utc>>,
}

/// One page of bug reports
#[derive(Debug, Serialize, ToSchema)]
pub struct BugReportPage {
    pub items: Vec<BugReportSummary>,
    /// Matching reports across every page
    pub total: i64,
}

/// A bug report with everything that was captured
#[derive(Debug, Serialize, sqlx::FromRow, ToSchema)]
pub struct BugReport {
    pub id: Uuid,
    pub created_at: DateTime<Utc>,
    pub user_id: Option<Uuid>,
    pub user_name: Option<String>,
    pub user_email: Option<String>,
    pub message: String,
    pub wants_reply: bool,
    pub reply_email: Option<String>,
    #[schema(value_type = std::collections::HashMap<String, serde_json::Value>)]
    pub context: serde_json::Value,
    pub user_agent: Option<String>,
    /// Admin who sent the report while impersonating the user
    pub impersonator_id: Option<Uuid>,
    pub impersonator_name: Option<String>,
    pub handled_at: Option<DateTime<Utc>>,
    pub handled_by: Option<Uuid>,
    pub handled_by_name: Option<String>,
    pub admin_notes: Option<String>,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn report(wants_reply: bool, reply_email: Option<&str>) -> NewBugReport {
        NewBugReport {
            message: "Save button does nothing".into(),
            wants_reply,
            reply_email: reply_email.map(str::to_string),
            context: json!({ "href": "/reservations/create" }),
        }
    }

    #[test]
    fn reply_email_is_required_only_when_a_reply_is_wanted() {
        assert!(report(false, None).validate().is_ok());
        assert!(
            report(true, Some(" someone@example.test "))
                .validate()
                .is_ok()
        );
        assert!(report(true, None).validate().is_err());
        assert!(report(true, Some("not an email")).validate().is_err());
    }

    #[test]
    fn reply_email_is_dropped_without_a_reply() {
        assert_eq!(report(false, Some("a@example.test")).reply_email(), None);
        assert_eq!(
            report(true, Some(" a@example.test "))
                .reply_email()
                .as_deref(),
            Some("a@example.test")
        );
    }

    #[test]
    fn context_must_be_a_small_object() {
        let mut r = report(false, None);
        r.context = json!([1, 2]);
        assert!(r.validate().is_err());
        r.context = json!({ "big": "x".repeat(MAX_CONTEXT_BYTES) });
        assert!(r.validate().is_err());
        r.context = json!({});
        assert!(r.validate().is_ok());
    }

    #[test]
    fn empty_messages_are_rejected() {
        let mut r = report(false, None);
        r.message = String::new();
        assert!(r.validate().is_err());
    }
}
