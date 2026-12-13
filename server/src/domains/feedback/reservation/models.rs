use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;
use validator::{Validate, ValidationError};

use crate::domains::feedback::models::HandledFilter;

/// Longest free-text answer, in characters
pub const MAX_TEXT_CHARS: u64 = 5000;
/// How long an unanswered request stays on the front page
pub const PENDING_DAYS: i64 = 14;

/// A resource of the booking
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, sqlx::FromRow)]
pub struct FeedbackResource {
    pub id: Uuid,
    pub name: String,
}

/// A booking its owner is asked about
#[derive(Debug, Serialize, ToSchema)]
pub struct FeedbackRequest {
    pub id: Uuid,
    pub reservation_id: Uuid,
    pub title: String,
    pub start_time: DateTime<Utc>,
    pub end_time: DateTime<Utc>,
    #[schema(value_type = Vec<FeedbackResource>)]
    pub resources: sqlx::types::Json<Vec<FeedbackResource>>,
    /// Already answered (only when fetched by id, e.g. from the email link)
    pub answered: bool,
    /// Dismissed without answering
    pub dismissed: bool,
    /// The requester's own answer, when answered (only when fetched by id). Never includes
    /// what staff noted about it.
    #[schema(value_type = Option<OwnAnswer>)]
    pub answer: Option<sqlx::types::Json<OwnAnswer>>,
}

/// What the booker answered, as they see it
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct OwnAnswer {
    pub answered_at: DateTime<Utc>,
    pub rating: i16,
    pub attendee_count: Option<i32>,
    pub had_issues: Option<bool>,
    pub issue_description: Option<String>,
    pub issue_resource_ids: Vec<Uuid>,
    pub had_damage: Option<bool>,
    pub damage_description: Option<String>,
    pub comments: Option<String>,
}

fn validate_text(text: &str) -> Result<(), ValidationError> {
    if text.chars().count() as u64 > MAX_TEXT_CHARS {
        return Err(ValidationError::new("too_long"));
    }
    Ok(())
}

/// How the booking went
#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct ReservationFeedbackAnswer {
    /// 1–5
    #[validate(range(min = 1, max = 5))]
    pub rating: i16,
    /// How many people came
    #[validate(range(min = 0, max = 100000))]
    pub attendee_count: Option<i32>,
    /// Were there problems with the space or equipment
    pub had_issues: Option<bool>,
    #[validate(custom(function = "validate_text"))]
    pub issue_description: Option<String>,
    /// Which of the booking's resources the problems were with
    #[serde(default)]
    pub issue_resource_ids: Vec<Uuid>,
    /// Did something break
    pub had_damage: Option<bool>,
    #[validate(custom(function = "validate_text"))]
    pub damage_description: Option<String>,
    #[validate(custom(function = "validate_text"))]
    pub comments: Option<String>,
}

/// Trimmed text, or None when empty
pub fn clean(text: &Option<String>) -> Option<String> {
    text.as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_string)
}

impl ReservationFeedbackAnswer {
    /// Problem details only when the matching question was answered yes
    pub fn normalized(&self, booking_resources: &[Uuid]) -> NormalizedAnswer {
        let issues = self.had_issues == Some(true);
        let damage = self.had_damage == Some(true);
        NormalizedAnswer {
            issue_description: clean(&self.issue_description).filter(|_| issues),
            issue_resource_ids: if issues {
                self.issue_resource_ids
                    .iter()
                    .copied()
                    .filter(|id| booking_resources.contains(id))
                    .collect()
            } else {
                vec![]
            },
            damage_description: clean(&self.damage_description).filter(|_| damage),
            comments: clean(&self.comments),
        }
    }
}

pub struct NormalizedAnswer {
    pub issue_description: Option<String>,
    pub issue_resource_ids: Vec<Uuid>,
    pub damage_description: Option<String>,
    pub comments: Option<String>,
}

/// An answer, as staff see it
#[derive(Debug, Serialize, ToSchema)]
pub struct ReservationFeedback {
    pub id: Uuid,
    pub reservation_id: Uuid,
    pub title: String,
    pub start_time: DateTime<Utc>,
    pub end_time: DateTime<Utc>,
    #[schema(value_type = Vec<FeedbackResource>)]
    pub resources: sqlx::types::Json<Vec<FeedbackResource>>,
    pub user_id: Option<Uuid>,
    pub user_name: Option<String>,
    pub answered_at: DateTime<Utc>,
    pub rating: i16,
    pub attendee_count: Option<i32>,
    pub had_issues: Option<bool>,
    pub issue_description: Option<String>,
    pub issue_resource_ids: Vec<Uuid>,
    pub had_damage: Option<bool>,
    pub damage_description: Option<String>,
    pub comments: Option<String>,
    pub handled_at: Option<DateTime<Utc>>,
    pub handled_by_name: Option<String>,
    pub admin_notes: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ReservationFeedbackPage {
    pub items: Vec<ReservationFeedback>,
    pub total: i64,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ReservationFeedbackListQuery {
    /// open (default), handled or all
    #[serde(default)]
    pub status: HandledFilter,
    /// Only answers that report problems or damage
    #[serde(default)]
    pub problems_only: bool,
    /// Only bookings that include this resource
    pub resource_id: Option<Uuid>,
    /// Only the bookings of this reservation
    pub reservation_id: Option<Uuid>,
    /// Search in the title, the booker's name and the answers
    pub q: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

/// Answers per resource over a period
#[derive(Debug, Serialize, ToSchema)]
pub struct ResourceFeedbackSummary {
    pub resource_id: Uuid,
    pub name: String,
    pub answers: i64,
    pub average_rating: Option<f64>,
    pub average_attendees: Option<f64>,
    /// Answers that report problems or damage
    pub problems: i64,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ReservationFeedbackSummaryQuery {
    /// Days back from now, 1–1095 (default 90)
    pub days: Option<i64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer() -> ReservationFeedbackAnswer {
        ReservationFeedbackAnswer {
            rating: 4,
            attendee_count: Some(12),
            had_issues: Some(false),
            issue_description: Some("projector".into()),
            issue_resource_ids: vec![Uuid::from_u128(1)],
            had_damage: None,
            damage_description: Some("  ".into()),
            comments: Some(" nice ".into()),
        }
    }

    #[test]
    fn details_are_kept_only_for_a_yes() {
        let n = answer().normalized(&[Uuid::from_u128(1)]);
        assert_eq!(n.issue_description, None);
        assert!(n.issue_resource_ids.is_empty());
        assert_eq!(n.damage_description, None);
        assert_eq!(n.comments.as_deref(), Some("nice"));

        let mut yes = answer();
        yes.had_issues = Some(true);
        yes.issue_resource_ids.push(Uuid::from_u128(9));
        let n = yes.normalized(&[Uuid::from_u128(1)]);
        assert_eq!(n.issue_description.as_deref(), Some("projector"));
        assert_eq!(
            n.issue_resource_ids,
            vec![Uuid::from_u128(1)],
            "only the booking's own"
        );
    }

    #[test]
    fn rating_and_lengths_are_checked() {
        let mut a = answer();
        a.rating = 6;
        assert!(a.validate().is_err());
        let mut a = answer();
        a.comments = Some("x".repeat(5001));
        assert!(a.validate().is_err());
        assert!(answer().validate().is_ok());
    }
}
