use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;
use validator::Validate;

use crate::{domains::feedback::models::HandledFilter, errors::AppError};

pub const MAX_TEXT_CHARS: u64 = 5000;
const DEFAULT_SUMMARY_DAYS: i64 = 90;
const MAX_SUMMARY_DAYS: i64 = 3 * 366;

/// Whether to show the survey to the requester now
#[derive(Debug, Serialize, ToSchema)]
pub struct SurveyPrompt {
    pub show: bool,
}

/// An answer to the survey
#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct SurveyAnswer {
    /// 1 (poor) – 5 (excellent)
    #[validate(range(min = 1, max = 5))]
    pub rating: i16,
    /// Free-form feedback
    #[validate(length(max = MAX_TEXT_CHARS))]
    pub feedback: Option<String>,
    /// Changes or new features the user would like
    #[validate(length(max = MAX_TEXT_CHARS))]
    pub suggestions: Option<String>,
}

/// Trims text and turns an empty one into None
pub fn clean(text: &Option<String>) -> Option<String> {
    text.as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_string)
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct SurveyListQuery {
    /// Defaults to `open` (unread)
    #[serde(default)]
    #[param(inline)]
    pub status: HandledFilter,
    /// Only answers with written feedback or suggestions
    #[serde(default)]
    pub has_text: bool,
    pub min_rating: Option<i16>,
    pub max_rating: Option<i16>,
    /// Free-text search
    pub q: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

/// One answer, for admins
#[derive(Debug, Serialize, sqlx::FromRow, ToSchema)]
pub struct SurveyResponse {
    pub id: Uuid,
    pub created_at: DateTime<Utc>,
    /// None for deleted users
    pub user_id: Option<Uuid>,
    pub user_name: Option<String>,
    pub user_email: Option<String>,
    pub rating: i16,
    pub feedback: Option<String>,
    pub suggestions: Option<String>,
    /// When an admin marked it read
    pub handled_at: Option<DateTime<Utc>>,
    pub handled_by_name: Option<String>,
    pub admin_notes: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SurveyPage {
    pub items: Vec<SurveyResponse>,
    pub total: i64,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct SurveySummaryQuery {
    /// Start of the period (inclusive); defaults to 90 days before `to`
    pub from: Option<DateTime<Utc>>,
    /// End of the period (exclusive); defaults to now
    pub to: Option<DateTime<Utc>>,
}

impl SurveySummaryQuery {
    /// The period, defaulted and checked
    pub fn period(&self, now: DateTime<Utc>) -> Result<(DateTime<Utc>, DateTime<Utc>), AppError> {
        let to = self.to.unwrap_or(now);
        let from = self
            .from
            .unwrap_or(to - Duration::days(DEFAULT_SUMMARY_DAYS));
        if from >= to {
            return Err(AppError::BadRequest("`from` must be before `to`.".into()));
        }
        if to - from > Duration::days(MAX_SUMMARY_DAYS) {
            return Err(AppError::BadRequest("The period is too long.".into()));
        }
        Ok((from, to))
    }
}

/// Ratings over a period
#[derive(Debug, Serialize, ToSchema)]
pub struct SurveySummary {
    pub from: DateTime<Utc>,
    pub to: DateTime<Utc>,
    /// Answers given
    pub answered: i64,
    /// Prompts closed without answering
    pub dismissed: i64,
    /// Mean rating; None without answers
    pub average: Option<f64>,
    /// Answers per rating, from 1 to 5
    pub distribution: Vec<i64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_trimmed_and_blank_is_none() {
        assert_eq!(clean(&Some("  hi ".into())).as_deref(), Some("hi"));
        assert_eq!(clean(&Some("   ".into())), None);
        assert_eq!(clean(&None), None);
    }

    #[test]
    fn summary_period_defaults_and_limits() {
        let now = Utc::now();
        let q = SurveySummaryQuery {
            from: None,
            to: None,
        };
        assert_eq!(q.period(now).unwrap(), (now - Duration::days(90), now));
        let q = SurveySummaryQuery {
            from: Some(now),
            to: Some(now),
        };
        assert!(q.period(now).is_err());
        let q = SurveySummaryQuery {
            from: Some(now - Duration::days(5000)),
            to: None,
        };
        assert!(q.period(now).is_err());
    }

    #[test]
    fn ratings_are_one_to_five() {
        let answer = |rating| SurveyAnswer {
            rating,
            feedback: None,
            suggestions: None,
        };
        assert!(answer(1).validate().is_ok());
        assert!(answer(5).validate().is_ok());
        assert!(answer(0).validate().is_err());
        assert!(answer(6).validate().is_err());
    }
}
