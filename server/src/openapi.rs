use utoipa::openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme};
use utoipa::{Modify, OpenApi};

use crate::domains::audit;
use crate::domains::auth;
use crate::domains::calendar;
use crate::domains::collections;
use crate::domains::contracts;
use crate::domains::email_templates;
use crate::domains::feedback;
use crate::domains::groups;
use crate::domains::moderation;
use crate::domains::news;
use crate::domains::outlook_sync;
use crate::domains::people;
use crate::domains::privacy;
use crate::domains::reservable_blocks;
use crate::domains::reservations;
use crate::domains::resources;
use crate::domains::restrictions;
use crate::domains::rounds;
use crate::domains::settings;
use crate::domains::stats;
use crate::domains::users;

pub struct SecurityAddon;

impl Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        if let Some(components) = openapi.components.as_mut() {
            components.add_security_scheme(
                "bearer_auth",
                SecurityScheme::Http(
                    HttpBuilder::new()
                        .scheme(HttpAuthScheme::Bearer)
                        .bearer_format("JWT")
                        .build(),
                ),
            );
        }
    }
}

#[derive(OpenApi)]
#[openapi(
    paths(
        // Health
        crate::health_check,

        // Auth
        auth::routes::register,
        auth::routes::login,
        auth::routes::refresh,
        auth::routes::logout,
        auth::routes::list_my_sessions,
        auth::routes::revoke_my_session,
        auth::routes::logout_other_sessions,
        auth::routes::start_impersonation,
        auth::routes::end_impersonation,
        auth::routes::request_otp,
    auth::routes::verify_otp,

        // Users
        audit::routes::list_events,
        calendar::routes::get_feed,
        calendar::routes::reset_feed,
        calendar::routes::get_feed_file,
        reservations::routes::get_reservation_ics,
        users::routes::list_users,
        users::routes::get_me,
        users::routes::get_user,
        users::routes::create_user,
        users::routes::update_me,
        users::routes::update_user,
        users::routes::delete_me,
        users::routes::delete_user,
        users::routes::request_profile_review,
        users::routes::list_user_sessions,
        users::routes::revoke_user_sessions,
        users::routes::revoke_user_session,

        // Collections
        collections::routes::list_collections,
        collections::routes::get_collection,
        collections::routes::create_collection,
        collections::routes::update_collection,
        collections::routes::delete_collection,
        collections::routes::get_collection_moderators,

        // Feedback
        feedback::routes::feedback_counts,
        feedback::bug_reports::routes::create_bug_report,
        feedback::bug_reports::routes::list_bug_reports,
        feedback::bug_reports::routes::get_bug_report,
        feedback::bug_reports::routes::update_bug_report,
        feedback::routes::get_feedback_settings,
        feedback::routes::update_feedback_settings,
        feedback::survey::routes::survey_prompt,
        feedback::survey::routes::answer_survey,
        feedback::survey::routes::dismiss_survey,
        feedback::survey::routes::list_survey_responses,
        feedback::survey::routes::survey_summary,
        feedback::survey::routes::update_survey_response,
        feedback::reservation::routes::pending_feedback_requests,
        feedback::reservation::routes::get_feedback_request,
        feedback::reservation::routes::answer_feedback_request,
        feedback::reservation::routes::dismiss_feedback_request,
        feedback::reservation::routes::list_reservation_feedback,
        feedback::reservation::routes::reservation_feedback_summary,
        feedback::reservation::routes::get_reservation_feedback,
        feedback::reservation::routes::update_reservation_feedback,

        // News
        news::routes::list_news,
        news::routes::list_highlights,
        news::routes::unread_count,
        news::routes::mark_all_read,
        news::routes::get_news,
        news::routes::mark_read,
        news::routes::create_news,
        news::routes::update_news,
        news::routes::delete_news,

        // Resources
        resources::routes::list_resources,
        resources::routes::get_resource,
        resources::routes::create_resource,
        resources::routes::update_resource,
        resources::routes::delete_resource,
        resources::routes::get_resource_moderators,

        // Groups
        groups::routes::list_groups,
        groups::routes::get_group,
        groups::routes::create_group,
        groups::routes::update_group,
        groups::routes::delete_group,

        // Reservations
        reservations::routes::list_reservations,
        reservations::routes::list_my_reservations,
        reservations::past::list_my_past_bookings,
        people::routes::search_people,
        people::routes::get_person,
        people::routes::list_person_reservations,
        privacy::routes::search,
        privacy::routes::report,
        privacy::routes::anonymize_user,
        privacy::routes::clear_field,
        reservations::routes::get_reservation,
        reservations::routes::create_reservation,
        reservations::routes::check_reservation_conflicts,
        reservations::routes::batch_import_reservations,
        reservations::routes::update_reservation,
        reservations::routes::delete_reservation,
        reservations::routes::cancel_reservation,
        reservations::routes::split_reservation,

        // Restrictions
        restrictions::routes::list_restrictions,
        restrictions::routes::get_restriction,
        restrictions::routes::create_restriction,
        restrictions::routes::update_restriction,
        restrictions::routes::split_restriction,
        restrictions::routes::delete_restriction,

        // Reservable blocks
        reservable_blocks::routes::list_reservable_blocks,
        reservable_blocks::routes::get_reservable_block,
        reservable_blocks::routes::create_reservable_block,
        reservable_blocks::routes::update_reservable_block,
        reservable_blocks::routes::split_reservable_block,
        reservable_blocks::routes::delete_reservable_block,
        rounds::routes::list_rounds,
        rounds::routes::list_open_rounds,
        rounds::routes::list_unfinished_rounds,
        rounds::routes::get_round,
        rounds::routes::create_round,
        rounds::routes::update_round,
        rounds::routes::delete_round,
        rounds::routes::set_priorities,
        rounds::routes::list_applications,
        rounds::routes::allocate_round,
        rounds::routes::get_allocation,
        rounds::routes::save_allocation,
        rounds::routes::complete_round,
        settings::routes::get_booking_settings,
        settings::routes::update_booking_settings,
        settings::routes::get_profile_settings,
        settings::routes::update_profile_settings,

        // Contracts
        contracts::routes::list_contracts,
        contracts::routes::get_contract,
        contracts::routes::create_contract,
        contracts::routes::update_contract,
        contracts::routes::delete_contract,
        contracts::routes::generate_upload_url,
        contracts::routes::generate_download_url,

        // Email templates
        email_templates::routes::list_templates,
        email_templates::routes::get_template,
        email_templates::routes::update_template,
        email_templates::routes::reset_template,
        email_templates::routes::preview_template,
        email_templates::routes::send_test,

        // Outlook sync
        outlook_sync::routes::get_status,
        outlook_sync::routes::run_sync,

        // Stats
        stats::routes::get_stats,
    ),
    components(
        schemas(
            crate::HealthStatus,
            auth::models::AuthTokens,
            auth::models::SessionInfo,
            auth::models::RegisterPayload,
            auth::models::LoginPayload,
            auth::models::RefreshPayload,
            auth::models::RequestOtpPayload,
        auth::models::VerifyOtpPayload,
            users::models::User,
            calendar::routes::CalendarFeed,
            audit::models::AuditPage,
            audit::models::AuditEvent,
            audit::models::AuditPerson,
            users::models::CreateUser,
            users::models::UpdateUser,
            users::models::MeResponse,
            users::models::Impersonator,
            collections::models::Collection,
            collections::models::CreateCollection,
            collections::models::UpdateCollection,
            feedback::models::FeedbackCounts,
            feedback::models::HandledFilter,
            feedback::models::HandledUpdate,
            feedback::bug_reports::models::NewBugReport,
            feedback::bug_reports::models::BugReport,
            feedback::bug_reports::models::BugReportSummary,
            feedback::bug_reports::models::BugReportPage,
            feedback::models::FeedbackSettings,
            feedback::models::UpdateFeedbackSettings,
            feedback::survey::models::SurveyPrompt,
            feedback::survey::models::SurveyAnswer,
            feedback::survey::models::SurveyResponse,
            feedback::survey::models::SurveyPage,
            feedback::survey::models::SurveySummary,
            feedback::reservation::models::FeedbackResource,
            feedback::reservation::models::FeedbackRequest,
            feedback::reservation::models::OwnAnswer,
            feedback::reservation::models::ReservationFeedbackAnswer,
            feedback::reservation::models::ReservationFeedback,
            feedback::reservation::models::ReservationFeedbackPage,
            feedback::reservation::models::ResourceFeedbackSummary,
            news::models::News,
            news::models::NewsSummary,
            news::models::NewsInput,
            news::models::NewsVisibility,
            news::models::UnreadNewsCount,
            resources::models::Resource,
            resources::models::CreateResource,
            resources::models::UpdateResource,
            groups::models::Group,
            groups::models::CreateGroup,
            groups::models::UpdateGroup,
            reservations::models::Reservation,
            reservations::models::Occurrence,
            reservations::models::ReservationStatus,
            reservations::models::CancelReservationPayload,
            reservations::models::SplitReservationPayload,
            reservations::models::ReservationWithOccurrences,
            reservations::past::BookingFeedbackState,
            reservations::past::PastBookingFeedback,
            reservations::past::PastBooking,
            reservations::past::PastBookingPage,
            people::models::Person,
            privacy::models::PrivacySearchResult,
            privacy::models::PrivacyAccount,
            privacy::models::PrivacyMention,
            privacy::models::MentionSource,
            privacy::models::PrivacyReport,
            privacy::models::ReportProfile,
            privacy::models::ReportReservation,
            privacy::models::ReportContactBooking,
            privacy::models::ReportFeedback,
            privacy::models::ReportSurvey,
            privacy::models::ReportBugReport,
            privacy::models::ReportReminder,
            privacy::models::ReportSession,
            privacy::models::ReportCalendarFeed,
            privacy::models::ReportSignInCode,
            privacy::models::ReportAttempt,
            privacy::models::ReportAudit,
            privacy::models::AnonymizePayload,
            privacy::models::AnonymizeResult,
            privacy::models::BookingRef,
            privacy::models::ClearFieldPayload,
            reservations::models::CreateReservationPayload,
            reservations::models::CreateOccurrencePayload,
            reservations::models::UpdateReservationPayload,
            reservations::models::PortableReservationImport,
            reservations::models::PortableOccurrenceImport,
            reservations::models::BatchImportReport,
            restrictions::models::Restriction,
            restrictions::models::CreateRestrictionPayload,
            restrictions::models::UpdateRestrictionPayload,
            restrictions::models::SplitRestrictionPayload,
            reservable_blocks::models::ReservableBlock,
            reservable_blocks::models::ReservableBlockOccurrence,
            reservable_blocks::models::ReservableBlockWithOccurrences,
            reservable_blocks::models::CreateReservableBlockPayload,
            reservable_blocks::models::CreateReservableBlockOccurrencePayload,
            reservable_blocks::models::UpdateReservableBlockPayload,
            reservable_blocks::models::SplitReservableBlockPayload,
            rounds::models::Round,
            rounds::models::RoundStatus,
            rounds::models::RoundPhase,
            rounds::models::CreateRoundPayload,
            rounds::models::UpdateRoundPayload,
            rounds::models::RoundApplication,
            rounds::models::SetPrioritiesPayload,
            rounds::models::AllocatePayload,
            rounds::models::AllocationProposal,
            rounds::models::Allocation,
            rounds::models::SaveAllocationPayload,
            rounds::models::CompleteRoundReport,
            settings::models::WindowRule,
            moderation::models::Moderators,
            settings::models::WindowState,
            settings::models::BookingSettings,
            settings::models::UpdateBookingSettings,
            settings::models::ProfileSettings,
            contracts::models::Contract,
            contracts::models::CreateContract,
            contracts::models::UpdateContract,
            contracts::models::PresignedUploadRequest,
            contracts::models::PresignedUploadResponse,
            contracts::models::PresignedDownloadResponse,
            email_templates::models::EmailTemplateKey,
            email_templates::models::EmailTemplate,
            email_templates::models::UpdateEmailTemplate,
            email_templates::models::PreviewEmailTemplate,
            email_templates::models::EmailPreview,
            outlook_sync::models::SyncStatus,
            outlook_sync::models::SyncLogEntry,
            outlook_sync::models::SyncRunReport,
            stats::models::StatsResponse,
            stats::models::Bucket,
            stats::models::UsageStats,
            stats::models::UsageTotals,
            stats::models::TrendPoint,
            stats::models::HeatCell,
            stats::models::ResourceUsage,
            stats::models::MyStats,
            stats::models::AdminStats,
            stats::models::ApprovalStats,
            stats::models::ApprovalTrendPoint,
            stats::models::CancellationStats,
            stats::models::LeadTimeStats,
            stats::models::GroupStat,
            stats::models::UserStat,
            stats::models::FeedbackStats,
            stats::models::BugReportStats,
            stats::models::SurveyStats,
            stats::models::BookingFeedbackStats,
            stats::models::ResourceFeedbackStat,
            stats::models::FeedbackTrendPoint,
        )
    ),
    tags(
        (name = "Auth", description = "Authentication & session management endpoints"),
        (name = "Users", description = "User management endpoints"),
        (name = "Audit", description = "Audit log of changes, sign-ins and reads of personal data"),
        (name = "Calendar", description = "Calendar feeds and files for calendar apps"),
        (name = "Collections", description = "Collection management endpoints"),
        (name = "News", description = "News items with visibility, scheduling, highlights and read tracking"),
        (name = "Resources", description = "Resource management endpoints"),
        (name = "Groups", description = "Group management endpoints"),
        (name = "Outlook sync", description = "Outlook calendar integration via Microsoft Graph"),
        (name = "Reservations", description = "Reservation and occurrence management endpoints"),
        (name = "Restrictions", description = "Time restriction and group exemption management endpoints"),
        (name = "Reservable blocks", description = "Reservable time block management for blocks-only resources"),
        (name = "Rounds", description = "Reservation rounds: applications, randomized allocation and completion"),
        (name = "Settings", description = "System-wide settings such as the default booking window"),
        (name = "Contracts", description = "Contract document management endpoints"),
        (name = "Email templates", description = "Editable notification email templates"),
        (name = "People", description = "Finding a person and their upcoming bookings"),
        (name = "Privacy", description = "Finding everything stored about a person (GDPR)"),
        (name = "Feedback", description = "Bug reports, satisfaction surveys and other feedback from users"),
        (name = "Stats", description = "System statistics and usage analytics endpoints")
    ),
    modifiers(&SecurityAddon)
)]
pub struct ApiDoc;
