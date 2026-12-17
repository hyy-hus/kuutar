use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// Delivered later than this counts as slow: a sign-in code is valid for 10 minutes
pub const SLOW_SECONDS: i64 = 600;
/// How far back the summary may look
pub const MAX_DAYS: i64 = 180;

#[derive(Debug, Deserialize, IntoParams)]
pub struct DeliveryQuery {
    /// Days to look back, 1 to 180 (default 30)
    pub days: Option<i64>,
}

/// Counts for a set of sent emails (one per recipient)
#[derive(Debug, Default, Serialize, ToSchema, PartialEq)]
pub struct DeliveryCounts {
    pub sent: i64,
    pub delivered: i64,
    pub failed: i64,
    /// Accepted by the mail service, outcome not known yet
    pub pending: i64,
    /// The mail service no longer knew the email when asked
    pub unknown: i64,
    /// Delivered, but later than ten minutes after sending
    pub slow: i64,
    /// Median time from sending to delivery, in seconds
    pub median_seconds: Option<f64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct KindCounts {
    /// Template key, `sign_in_code` or `template_test`
    pub kind: String,
    #[serde(flatten)]
    pub counts: DeliveryCounts,
}

/// A recipient domain with failures or slow delivery
#[derive(Debug, Serialize, ToSchema)]
pub struct DomainCounts {
    pub domain: String,
    #[serde(flatten)]
    pub counts: DeliveryCounts,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FailedEmail {
    pub id: Uuid,
    pub sent_at: DateTime<Utc>,
    pub kind: String,
    pub recipient: String,
    pub role: String,
    pub subject: String,
    /// The mail service's or SMTP server's reply
    pub details: Option<String>,
    pub user_id: Option<Uuid>,
    pub user_name: Option<String>,
    pub reservation_id: Option<Uuid>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DeliverySummary {
    /// Whether statuses are read from the mail service (`TEM_SECRET_KEY` and
    /// `TEM_PROJECT_ID` are set)
    pub status_enabled: bool,
    pub synced_at: Option<DateTime<Utc>>,
    pub sync_error: Option<String>,
    pub days: i64,
    pub totals: DeliveryCounts,
    pub by_kind: Vec<KindCounts>,
    /// Domains with failures or a median delivery over ten minutes, worst first
    pub problem_domains: Vec<DomainCounts>,
    /// The latest failures, newest first (at most 50)
    pub failures: Vec<FailedEmail>,
}

/// What one status sync did
#[derive(Debug, Default, Serialize, ToSchema, PartialEq, Eq)]
pub struct SyncReport {
    pub checked: usize,
    pub delivered: usize,
    pub failed: usize,
    pub unknown: usize,
    /// Addresses newly blocked because they do not exist
    pub blocked: usize,
    /// Blocked addresses that received an email after all
    pub unblocked: usize,
}
