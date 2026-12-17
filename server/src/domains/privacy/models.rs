use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::domains::audit::models::AuditEvent;

/// Shortest search the API answers
pub const MIN_QUERY_CHARS: usize = 3;
/// Most accounts one search returns
pub const MAX_ACCOUNTS: i64 = 50;
/// Most mentions one search returns
pub const MAX_MENTIONS: i64 = 200;
/// Longest text a mention returns; the match is looked for in the whole field
pub const MAX_MENTION_CHARS: i32 = 2000;

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PrivacySearchQuery {
    /// Part of a name, email or phone number, at least three characters
    pub q: String,
}

/// An account whose own details match the search; soft-deleted accounts included
#[derive(Debug, Serialize, ToSchema)]
pub struct PrivacyAccount {
    pub id: Uuid,
    pub name: String,
    pub email: String,
    pub role: String,
    pub deleted_at: Option<DateTime<Utc>>,
    /// The account's identifying details were overwritten (GDPR erasure)
    pub anonymized_at: Option<DateTime<Utc>>,
    /// Bookings made with the account, deleted ones included
    pub reservation_count: i64,
}

/// Where a mention was found
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MentionSource {
    Reservation,
    ReservationFeedback,
    SurveyResponse,
    BugReport,
    OutlookSyncLog,
}

impl MentionSource {
    /// The name the search query gives the source
    pub fn from_db(name: &str) -> Option<Self> {
        Some(match name {
            "reservation" => Self::Reservation,
            "reservation_feedback" => Self::ReservationFeedback,
            "survey_response" => Self::SurveyResponse,
            "bug_report" => Self::BugReport,
            "outlook_sync_log" => Self::OutlookSyncLog,
            _ => return None,
        })
    }
}

/// A field that contains the searched text, outside the accounts' own details
#[derive(Debug, Serialize, ToSchema)]
pub struct PrivacyMention {
    pub source: MentionSource,
    /// The row's id in its table
    pub id: Uuid,
    /// The column, e.g. `contact_email` or `comments`
    pub field: String,
    /// The field's text (rich text and JSON as plain text), at most 2000 characters
    pub text: String,
    /// The booking the row belongs to, for linking
    pub reservation_id: Option<Uuid>,
    /// The account the row belongs to (the booker, the one who answered or reported)
    pub user_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PrivacySearchResult {
    pub accounts: Vec<PrivacyAccount>,
    pub mentions: Vec<PrivacyMention>,
    /// More mentions matched than were returned
    pub more_mentions: bool,
}

/// The account itself
#[derive(Debug, Serialize, ToSchema)]
pub struct ReportProfile {
    pub id: Uuid,
    pub name: String,
    pub email: String,
    pub role: String,
    pub language: String,
    /// The user's group (the main group, not a tag)
    pub group_name: Option<String>,
    pub default_contact_person: Option<String>,
    pub default_contact_email: Option<String>,
    pub default_contact_phone: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
    pub anonymized_at: Option<DateTime<Utc>>,
    pub profile_reviewed_at: Option<DateTime<Utc>>,
}

/// A booking made with the account, with every field that may hold personal data
#[derive(Debug, Serialize, ToSchema)]
pub struct ReportReservation {
    pub id: Uuid,
    pub title: String,
    pub description: Option<String>,
    /// The rich description as plain text
    pub description_text: Option<String>,
    pub message_to_admins: Option<String>,
    pub admin_notes: Option<String>,
    pub contact_person: Option<String>,
    pub contact_email: Option<String>,
    pub contact_phone: Option<String>,
    pub status: String,
    /// `kuutar`, or `outlook` when imported from an Outlook calendar (copies exist there)
    pub source: String,
    pub rrule: Option<String>,
    pub resources: Vec<String>,
    pub occurrence_count: i64,
    pub first_start: Option<DateTime<Utc>>,
    pub last_end: Option<DateTime<Utc>>,
    pub cancelled_at: Option<DateTime<Utc>>,
    pub cancel_reason: Option<String>,
    pub created_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

/// Someone else's booking that names this account's email as its contact
#[derive(Debug, Serialize, ToSchema)]
pub struct ReportContactBooking {
    pub id: Uuid,
    pub title: String,
    pub booker_id: Uuid,
    pub contact_person: Option<String>,
    pub contact_email: Option<String>,
    pub contact_phone: Option<String>,
    pub first_start: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ReportFeedback {
    pub id: Uuid,
    pub reservation_id: Uuid,
    pub start_time: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
    pub answered_at: Option<DateTime<Utc>>,
    pub rating: Option<i16>,
    pub attendee_count: Option<i32>,
    pub issue_description: Option<String>,
    pub damage_description: Option<String>,
    pub comments: Option<String>,
    pub admin_notes: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ReportSurvey {
    pub id: Uuid,
    pub created_at: DateTime<Utc>,
    pub outcome: String,
    pub rating: Option<i16>,
    pub feedback: Option<String>,
    pub suggestions: Option<String>,
    pub admin_notes: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ReportBugReport {
    pub id: Uuid,
    pub created_at: DateTime<Utc>,
    pub message: String,
    pub reply_email: Option<String>,
    pub user_agent: Option<String>,
    /// Page and app details sent with the report
    #[schema(value_type = Object)]
    pub context: serde_json::Value,
    pub admin_notes: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ReportReminder {
    pub reservation_id: Uuid,
    pub start_time: DateTime<Utc>,
    pub sent_at: DateTime<Utc>,
}

/// An email sent to the account or to its address (latest 50)
#[derive(Debug, Serialize, ToSchema)]
pub struct ReportEmail {
    pub sent_at: DateTime<Utc>,
    pub kind: String,
    pub recipient: String,
    pub subject: String,
    pub status: String,
    pub delivered_at: Option<DateTime<Utc>>,
    pub details: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ReportEmails {
    pub total: i64,
    pub latest: Vec<ReportEmail>,
    /// When the address was blocked because it does not exist, if it is
    pub blocked_since: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ReportSession {
    pub session_id: Uuid,
    pub session_started_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub revoked_reason: Option<String>,
    pub ip: Option<String>,
    pub user_agent: Option<String>,
    /// An admin acted as this user in the session
    pub impersonated: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ReportCalendarFeed {
    pub created_at: DateTime<Utc>,
    pub last_fetched_at: Option<DateTime<Utc>>,
}

/// Sign-in codes sent to the email; the codes themselves are stored only as hashes
#[derive(Debug, Serialize, ToSchema)]
pub struct ReportSignInCode {
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub used_at: Option<DateTime<Utc>>,
}

/// A rate-limit counter row kept under the email or account id
#[derive(Debug, Serialize, ToSchema)]
pub struct ReportAttempt {
    pub action: String,
    pub attempted_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ReportAudit {
    /// Events by the person, by an admin acting as them, or about their account
    pub total: i64,
    /// The latest of them, newest first
    pub events: Vec<AuditEvent>,
}

/// Everything stored about one account; also the export for an access request
#[derive(Debug, Serialize, ToSchema)]
pub struct PrivacyReport {
    pub generated_at: DateTime<Utc>,
    pub profile: ReportProfile,
    /// Tags (user groups) the account has
    pub tags: Vec<String>,
    /// Resources and collections the account moderates
    pub moderates: Vec<String>,
    pub reservations: Vec<ReportReservation>,
    pub contact_on_other_bookings: Vec<ReportContactBooking>,
    pub feedback: Vec<ReportFeedback>,
    pub surveys: Vec<ReportSurvey>,
    pub bug_reports: Vec<ReportBugReport>,
    pub reminders: Vec<ReportReminder>,
    /// Emails sent to the account or to its address
    pub emails: ReportEmails,
    pub news_read_count: i64,
    pub calendar_feed: Option<ReportCalendarFeed>,
    pub sessions: Vec<ReportSession>,
    pub sign_in_codes: Vec<ReportSignInCode>,
    pub failed_sign_in_codes: Vec<DateTime<Utc>>,
    pub rate_limit_attempts: Vec<ReportAttempt>,
    pub audit: ReportAudit,
}

/// Name an anonymized account gets, followed by the start of its id
pub const ANONYMIZED_NAME: &str = "Poistettu käyttäjä";
/// Reason recorded on the bookings anonymization cancels
pub const ANONYMIZED_CANCEL_REASON: &str = "Käyttäjätiedot poistettu";
/// What a cleared required text field holds
pub const CLEARED_TEXT: &str = "[poistettu]";

/// The email address an anonymized account gets: unique, and never deliverable
pub fn anonymized_email(id: Uuid) -> String {
    format!("anonymized-{id}@anonymized.invalid")
}

/// The name an anonymized account gets, e.g. "Poistettu käyttäjä 3f2a9c"
pub fn anonymized_name(id: Uuid) -> String {
    format!("{ANONYMIZED_NAME} {}", &id.simple().to_string()[..6])
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AnonymizePayload {
    /// The account's current email, typed by the admin to confirm
    pub confirm_email: String,
}

/// A booking, by id and title
#[derive(Debug, Serialize, ToSchema)]
pub struct BookingRef {
    pub id: Uuid,
    pub title: String,
}

/// What anonymizing an account did
#[derive(Debug, Default, Serialize, ToSchema)]
pub struct AnonymizeResult {
    /// Bookings ahead in time that were cancelled (a series that had started has its remaining
    /// times split off and cancelled; its past times stay)
    pub cancelled_bookings: i64,
    /// The account's own bookings whose contact details and message to admins were removed
    pub own_bookings_cleared: i64,
    /// Other people's bookings that had the account's email as their contact
    pub other_bookings_cleared: i64,
    pub sessions_ended: i64,
    /// Upcoming bookings imported from Outlook: they are cancelled in Outlook, not here
    pub outlook_bookings: Vec<BookingRef>,
}

/// One stored field to clear, from the person data search
#[derive(Debug, Deserialize, ToSchema)]
pub struct ClearFieldPayload {
    pub source: MentionSource,
    pub id: Uuid,
    /// The column, as the search returned it
    pub field: String,
}
