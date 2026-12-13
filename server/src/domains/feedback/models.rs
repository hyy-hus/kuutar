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
        self.limit
            .unwrap_or(DEFAULT_PAGE_SIZE)
            .clamp(1, MAX_PAGE_SIZE)
    }

    pub fn offset(&self) -> i64 {
        self.offset.unwrap_or(0).max(0)
    }

    /// `q` as an ILIKE pattern, or None when it is empty
    pub fn pattern(&self) -> Option<String> {
        let q = self.q.as_deref().map(str::trim).filter(|q| !q.is_empty())?;
        let escaped = q
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_");
        Some(format!("%{escaped}%"))
    }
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
