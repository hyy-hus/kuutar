use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use validator::Validate;

/// Longest admin note, in characters
pub const MAX_ADMIN_NOTES_CHARS: u64 = 5000;
/// Most items one list request returns
pub const MAX_PAGE_SIZE: i64 = 200;
const DEFAULT_PAGE_SIZE: i64 = 50;

/// Which items a feedback list shows
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum HandledFilter {
    /// Not yet handled
    #[default]
    Open,
    /// Marked handled
    Handled,
    /// Everything
    All,
}

impl HandledFilter {
    /// The `handled` value to match in SQL; None matches everything
    pub fn as_handled(self) -> Option<bool> {
        match self {
            Self::Open => Some(false),
            Self::Handled => Some(true),
            Self::All => None,
        }
    }
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct FeedbackListQuery {
    /// Defaults to `open`
    #[serde(default)]
    #[param(inline)]
    pub status: HandledFilter,
    /// Free-text search
    pub q: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

impl FeedbackListQuery {
    pub fn limit(&self) -> i64 {
        page_limit(self.limit)
    }

    pub fn offset(&self) -> i64 {
        page_offset(self.offset)
    }

    /// `q` as an ILIKE pattern, or None when it is empty
    pub fn pattern(&self) -> Option<String> {
        search_pattern(self.q.as_deref())
    }
}

/// A requested page size, defaulted and clamped
pub fn page_limit(limit: Option<i64>) -> i64 {
    limit.unwrap_or(DEFAULT_PAGE_SIZE).clamp(1, MAX_PAGE_SIZE)
}

pub fn page_offset(offset: Option<i64>) -> i64 {
    offset.unwrap_or(0).max(0)
}

/// A free-text search as an ILIKE pattern, or None when it is empty
pub fn search_pattern(q: Option<&str>) -> Option<String> {
    let q = q.map(str::trim).filter(|q| !q.is_empty())?;
    let escaped = q
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    Some(format!("%{escaped}%"))
}

/// Marks a feedback item handled or open again, and/or changes its admin notes
#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct HandledUpdate {
    /// Omit to keep the current state
    pub handled: Option<bool>,
    /// Omit to keep the current notes; an empty string clears them
    #[validate(length(max = MAX_ADMIN_NOTES_CHARS))]
    pub admin_notes: Option<String>,
}

/// Unhandled feedback, for the admin menu badge
#[derive(Debug, Serialize, ToSchema)]
pub struct FeedbackCounts {
    /// Open bug reports (0 for non-admins)
    pub bug_reports_open: i64,
    /// Survey answers with written feedback that no admin has read yet (0 for non-admins)
    pub surveys_unread: i64,
    /// Unhandled booking feedback that reports problems or has comments, on resources the
    /// requester moderates (all for admins)
    pub reservation_feedback_open: i64,
}

/// Feedback settings, admin only
#[derive(Debug, Serialize, ToSchema)]
pub struct FeedbackSettings {
    /// Whether users are asked the satisfaction survey
    pub survey_enabled: bool,
    /// When the survey was last switched on
    pub survey_started_at: Option<DateTime<Utc>>,
    /// Days over which the first prompts are spread at random; 0 asks everyone at once
    pub survey_spread_days: i16,
    /// Days before a user who answered or dismissed the survey is asked again
    pub survey_cooldown_days: i16,
    /// Whether people are asked how their bookings went
    pub reservation_feedback_enabled: bool,
    /// When reservation feedback was last switched on; earlier bookings are never asked about
    pub reservation_feedback_started_at: Option<DateTime<Utc>>,
}

/// Changes the feedback settings; fields left out keep their value. Switching the survey on
/// starts a new round of first prompts, and switching reservation feedback on starts asking
/// about bookings that end from then on.
#[derive(Debug, Default, Deserialize, Validate, ToSchema)]
pub struct UpdateFeedbackSettings {
    pub survey_enabled: Option<bool>,
    /// 0–365
    #[validate(range(min = 0, max = 365))]
    pub survey_spread_days: Option<i16>,
    /// 1–730
    #[validate(range(min = 1, max = 730))]
    pub survey_cooldown_days: Option<i16>,
    pub reservation_feedback_enabled: Option<bool>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query(q: Option<&str>) -> FeedbackListQuery {
        FeedbackListQuery {
            status: HandledFilter::Open,
            q: q.map(str::to_string),
            limit: Some(10_000),
            offset: Some(-3),
        }
    }

    #[test]
    fn search_patterns_escape_wildcards() {
        assert_eq!(
            query(Some(" 50%_off ")).pattern().as_deref(),
            Some("%50\\%\\_off%")
        );
        assert_eq!(query(Some("   ")).pattern(), None);
        assert_eq!(query(None).pattern(), None);
    }

    #[test]
    fn paging_is_clamped() {
        let q = query(None);
        assert_eq!(q.limit(), MAX_PAGE_SIZE);
        assert_eq!(q.offset(), 0);
    }
}
