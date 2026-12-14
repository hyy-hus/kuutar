use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::errors::AppError;

/// Longest period one request may cover
pub const MAX_PERIOD_DAYS: i64 = 366;
/// Period used when the request gives none: the last 90 days
const DEFAULT_PERIOD_DAYS: i64 = 90;

#[derive(Debug, Deserialize, IntoParams)]
pub struct StatsQuery {
    /// Start of the period (inclusive). Defaults to 90 days before `to`.
    pub from: Option<DateTime<Utc>>,
    /// End of the period (exclusive). Defaults to now.
    pub to: Option<DateTime<Utc>>,
    /// Comma-separated resource ids; omitted means every resource the section covers
    pub resources: Option<String>,
}

/// A validated stats request
#[derive(Debug, Clone)]
pub struct Period {
    pub from: DateTime<Utc>,
    pub to: DateTime<Utc>,
    pub resource_ids: Option<Vec<Uuid>>,
    pub bucket: Bucket,
}

impl StatsQuery {
    pub fn period(&self) -> Result<Period, AppError> {
        let to = self.to.unwrap_or_else(Utc::now);
        let from = self
            .from
            .unwrap_or(to - Duration::days(DEFAULT_PERIOD_DAYS));
        if from >= to {
            return Err(AppError::BadRequest(
                "`from` must be before `to`.".to_string(),
            ));
        }
        if to - from > Duration::days(MAX_PERIOD_DAYS) {
            return Err(AppError::BadRequest(format!(
                "The period can be at most {MAX_PERIOD_DAYS} days."
            )));
        }
        let resource_ids = match self.resources.as_deref() {
            None => None,
            Some(list) => Some(
                list.split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(|s| {
                        Uuid::parse_str(s)
                            .map_err(|_| AppError::BadRequest(format!("Invalid resource id: {s}")))
                    })
                    .collect::<Result<Vec<_>, _>>()?,
            ),
        };
        Ok(Period {
            from,
            to,
            resource_ids,
            bucket: Bucket::for_span(to - from),
        })
    }
}

/// Size of one step in the trend charts, chosen from the length of the period
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Bucket {
    Day,
    Week,
    Month,
}

impl Bucket {
    pub fn for_span(span: Duration) -> Self {
        if span <= Duration::days(31) {
            Bucket::Day
        } else if span <= Duration::days(93) {
            Bucket::Week
        } else {
            Bucket::Month
        }
    }

    /// Unit for Postgres `date_trunc` and intervals
    pub fn unit(self) -> &'static str {
        match self {
            Bucket::Day => "day",
            Bucket::Week => "week",
            Bucket::Month => "month",
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct UsageTotals {
    /// Confirmed occurrences that overlap the period
    pub occurrences: i64,
    /// Booked hours inside the period (occurrences crossing its edges are clipped)
    pub hours: f64,
    pub resources_used: i64,
    /// Resources the figures cover (after the resource filter)
    pub resources_in_scope: i64,
    /// Booked hours / (resources in scope × hours in the period), 0..1; absent for a single user
    pub occupancy: Option<f64>,
    /// Distinct users with a booking in the period
    pub bookers: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TrendPoint {
    /// First day of the bucket, `YYYY-MM-DD` in Europe/Helsinki
    pub start: String,
    pub count: i64,
    pub hours: f64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct HeatCell {
    /// 0 = Monday … 6 = Sunday
    pub weekday: i32,
    /// 0–23 in Europe/Helsinki
    pub hour: i32,
    /// Booked hours that fall in this weekday-hour, summed over the period and resources
    pub hours: f64,
    /// `hours` / (times this weekday-hour occurs in the period × resources in scope), 0..1
    pub occupancy: f64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ResourceUsage {
    pub resource_id: Uuid,
    pub resource_name: String,
    pub color: Option<String>,
    pub count: i64,
    pub hours: f64,
    /// Booked hours / hours in the period, 0..1
    pub occupancy: f64,
}

/// Usage of a set of resources in the period
#[derive(Debug, Serialize, ToSchema)]
pub struct UsageStats {
    pub totals: UsageTotals,
    pub trend: Vec<TrendPoint>,
    /// Every weekday × hour, 168 cells
    pub busy_hours: Vec<HeatCell>,
    /// Every resource in scope, busiest first, including unused ones
    pub resources: Vec<ResourceUsage>,
}

/// The requesting user's own reservations
#[derive(Debug, Serialize, ToSchema)]
pub struct MyStats {
    pub totals: UsageTotals,
    pub trend: Vec<TrendPoint>,
    /// Up to five resources the user booked most in the period
    pub favourite_resources: Vec<ResourceUsage>,
    /// The user's requests waiting for a decision now, regardless of period
    pub pending_now: i64,
    /// The user's reservations with occurrences in the period that were cancelled
    pub cancelled: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ApprovalTrendPoint {
    /// First day of the bucket, `YYYY-MM-DD` in Europe/Helsinki
    pub start: String,
    /// Requests approved in the bucket
    pub approved: i64,
    pub median_hours: Option<f64>,
}

/// Decisions on requests made in the period; round applications are left out
#[derive(Debug, Serialize, ToSchema)]
pub struct ApprovalStats {
    pub approved: i64,
    /// Cancelled by staff while pending
    pub rejected: i64,
    /// Cancelled by the booker while pending
    pub withdrawn: i64,
    /// Created as confirmed (auto-confirm or created by staff)
    pub confirmed_on_creation: i64,
    /// Time from becoming pending to approval
    pub median_hours: Option<f64>,
    pub p90_hours: Option<f64>,
    pub trend: Vec<ApprovalTrendPoint>,
    /// When status history starts; earlier decisions are not known
    pub history_since: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CancellationStats {
    /// Reservations with an occurrence in the period, including cancelled ones
    pub reservations: i64,
    pub cancelled: i64,
    /// Cancelled less than 24 hours before one of their occurrences started
    pub late: i64,
}

/// How far ahead confirmed reservations starting in the period were made
#[derive(Debug, Serialize, ToSchema)]
pub struct LeadTimeStats {
    /// Less than a day ahead
    pub same_day: i64,
    /// 1–7 days ahead
    pub week: i64,
    /// 7–28 days ahead
    pub month: i64,
    /// More than 28 days ahead
    pub longer: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct GroupStat {
    pub group_id: Uuid,
    pub group_name: String,
    pub count: i64,
    pub hours: f64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct UserStat {
    pub user_id: Uuid,
    pub email: String,
    pub count: i64,
    pub hours: f64,
}

/// System-wide figures including private resources; admins only
#[derive(Debug, Serialize, ToSchema)]
pub struct AdminStats {
    /// Usage of every resource in the selection, private ones included
    pub usage: UsageStats,
    /// Requests waiting for a decision now, regardless of period
    pub pending_now: i64,
    pub oldest_pending_hours: Option<f64>,
    pub approvals: ApprovalStats,
    pub cancellations: CancellationStats,
    pub lead_time: LeadTimeStats,
    pub groups: Vec<GroupStat>,
    pub top_users: Vec<UserStat>,
    /// Users who signed up in the period
    pub new_users: i64,
    /// Bug reports, survey answers and booking feedback
    pub feedback: FeedbackStats,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct StatsResponse {
    pub from: DateTime<Utc>,
    pub to: DateTime<Utc>,
    /// Step of every `trend` in the response
    pub bucket: Bucket,
    /// Public resources only
    pub public: UsageStats,
    /// Present for authenticated users
    pub me: Option<MyStats>,
    /// Present for admins
    pub admin: Option<AdminStats>,
}

/// Bug reports filed in the period. Not tied to resources, so the resource filter is ignored.
#[derive(Debug, Serialize, ToSchema)]
pub struct BugReportStats {
    pub received: i64,
    /// Filed without signing in
    pub from_guests: i64,
    /// Asked for a reply by email
    pub wants_reply: i64,
    /// Of the reports received in the period, those marked handled by now
    pub handled: i64,
    /// Time from filing to being marked handled, for the handled ones
    pub median_handling_hours: Option<f64>,
    /// Unhandled reports now, regardless of period
    pub open_now: i64,
}

/// Satisfaction survey responses given in the period. Not tied to resources.
#[derive(Debug, Serialize, ToSchema)]
pub struct SurveyStats {
    pub answered: i64,
    /// Prompts closed without answering
    pub dismissed: i64,
    /// Mean rating; None without answers
    pub average_rating: Option<f64>,
    /// Answers per rating, from 1 to 5
    pub distribution: Vec<i64>,
    /// Answers with written feedback or suggestions
    pub with_text: i64,
    /// Answers with text that no admin has read, regardless of period
    pub unread_now: i64,
}

/// Booking feedback per resource
#[derive(Debug, Serialize, ToSchema)]
pub struct ResourceFeedbackStat {
    pub resource_id: Uuid,
    pub resource_name: String,
    pub answers: i64,
    pub average_rating: Option<f64>,
    /// Answers reporting issues with this resource (or with the booking, when no resource was named)
    pub issues: i64,
    /// Answers reporting damage in a booking that included this resource
    pub damage: i64,
}

/// Feedback asked about bookings that ended in the period (with the resource filter applied)
#[derive(Debug, Serialize, ToSchema)]
pub struct BookingFeedbackStats {
    /// Bookings that were asked about
    pub requested: i64,
    pub answered: i64,
    pub dismissed: i64,
    pub average_rating: Option<f64>,
    /// Answers per rating, from 1 to 5
    pub distribution: Vec<i64>,
    pub with_issues: i64,
    pub with_damage: i64,
    /// Attendees summed over the answers that gave a count
    pub attendees_total: i64,
    pub average_attendees: Option<f64>,
    /// Answers with issues, damage or comments that no admin has handled, regardless of period
    pub unhandled_now: i64,
    /// Resources with at least one answer, most answers first
    pub resources: Vec<ResourceFeedbackStat>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FeedbackTrendPoint {
    /// First day of the bucket, `YYYY-MM-DD` in Europe/Helsinki
    pub start: String,
    pub bug_reports: i64,
    pub survey_answers: i64,
    pub survey_average: Option<f64>,
    /// Answers about bookings that ended in the bucket
    pub booking_answers: i64,
    pub booking_average: Option<f64>,
}

/// Feedback from users in the period; admins only
#[derive(Debug, Serialize, ToSchema)]
pub struct FeedbackStats {
    pub survey_enabled: bool,
    pub booking_feedback_enabled: bool,
    pub bug_reports: BugReportStats,
    pub survey: SurveyStats,
    pub bookings: BookingFeedbackStats,
    pub trend: Vec<FeedbackTrendPoint>,
}
