use sqlx::PgPool;
use uuid::Uuid;

use super::models::{
    MAX_MENTION_CHARS, MentionSource, PrivacyAccount, PrivacyMention, ReportAttempt,
    ReportBugReport, ReportCalendarFeed, ReportContactBooking, ReportEmail, ReportEmails,
    ReportFeedback, ReportProfile, ReportReminder, ReportReservation, ReportSession,
    ReportSignInCode, ReportSurvey,
};
use crate::errors::AppError;

/// Accounts whose name, email or default contact details match `pattern` (an ILIKE pattern),
/// soft-deleted ones included
pub async fn search_accounts(
    pool: &PgPool,
    pattern: &str,
    limit: i64,
) -> Result<Vec<PrivacyAccount>, AppError> {
    Ok(sqlx::query_as!(
        PrivacyAccount,
        r#"
        SELECT u.id, u.name, u.email, u.role::text AS "role!", u.deleted_at, u.anonymized_at,
            (SELECT COUNT(*) FROM reservations r WHERE r.user_id = u.id) AS "reservation_count!"
        FROM users u
        WHERE u.name ILIKE $1
           OR u.email ILIKE $1
           OR u.default_contact_person ILIKE $1
           OR u.default_contact_email ILIKE $1
           OR u.default_contact_phone ILIKE $1
        ORDER BY u.deleted_at IS NOT NULL, u.name, u.email, u.id
        LIMIT $2
        "#,
        pattern,
        limit
    )
    .fetch_all(pool)
    .await?)
}

/// Fields outside the accounts themselves that match `pattern` (an ILIKE pattern), newest
/// first. Returns at most `limit` rows.
pub async fn search_mentions(
    pool: &PgPool,
    pattern: &str,
    limit: i64,
) -> Result<Vec<PrivacyMention>, AppError> {
    let rows = sqlx::query!(
        r#"
        WITH fields (source, id, field, text, reservation_id, user_id, created_at) AS (
            SELECT 'reservation', r.id, f.field, f.text, r.id, r.user_id, r.created_at
            FROM reservations r
            CROSS JOIN LATERAL (VALUES
                ('title', r.title),
                ('description', r.description),
                ('description_rich', (
                    SELECT string_agg(t #>> '{}', ' ')
                    FROM jsonb_path_query(r.description_rich, 'strict $.**.text') t)),
                ('message_to_admins', r.message_to_admins),
                ('admin_notes', r.admin_notes),
                ('cancel_reason', r.cancel_reason),
                ('contact_person', r.contact_person::text),
                ('contact_email', r.contact_email::text),
                ('contact_phone', r.contact_phone::text)
            ) AS f (field, text)
            UNION ALL
            SELECT 'reservation_feedback', rf.id, f.field, f.text, rf.reservation_id,
                rf.user_id, rf.created_at
            FROM reservation_feedback rf
            CROSS JOIN LATERAL (VALUES
                ('issue_description', rf.issue_description),
                ('damage_description', rf.damage_description),
                ('comments', rf.comments),
                ('admin_notes', rf.admin_notes)
            ) AS f (field, text)
            UNION ALL
            SELECT 'survey_response', s.id, f.field, f.text, NULL::uuid, s.user_id, s.created_at
            FROM survey_responses s
            CROSS JOIN LATERAL (VALUES
                ('feedback', s.feedback),
                ('suggestions', s.suggestions),
                ('admin_notes', s.admin_notes)
            ) AS f (field, text)
            UNION ALL
            SELECT 'bug_report', b.id, f.field, f.text, NULL::uuid, b.user_id, b.created_at
            FROM bug_reports b
            CROSS JOIN LATERAL (VALUES
                ('message', b.message),
                ('reply_email', b.reply_email),
                ('context', b.context::text),
                ('admin_notes', b.admin_notes)
            ) AS f (field, text)
            UNION ALL
            SELECT 'outlook_sync_log', o.id, f.field, f.text, o.reservation_id, NULL::uuid,
                o.created_at
            FROM outlook_sync_log o
            CROSS JOIN LATERAL (VALUES
                ('subject', o.subject),
                ('detail', o.detail)
            ) AS f (field, text)
        )
        SELECT source AS "source!", id AS "id!", field AS "field!",
            left(text, $3) AS "text!", reservation_id, user_id, created_at AS "created_at!"
        FROM fields
        WHERE text ILIKE $1
        ORDER BY created_at DESC, id, field
        LIMIT $2
        "#,
        pattern,
        limit,
        MAX_MENTION_CHARS
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|r| {
            Some(PrivacyMention {
                source: MentionSource::from_db(&r.source)?,
                id: r.id,
                field: r.field,
                text: r.text,
                reservation_id: r.reservation_id,
                user_id: r.user_id,
                created_at: r.created_at,
            })
        })
        .collect())
}

pub async fn profile(pool: &PgPool, id: Uuid) -> Result<Option<ReportProfile>, AppError> {
    Ok(sqlx::query_as!(
        ReportProfile,
        r#"
        SELECT u.id, u.name, u.email, u.role::text AS "role!", u.language,
            (SELECT g.name FROM groups g WHERE g.id = u.group_id) AS group_name,
            u.default_contact_person, u.default_contact_email, u.default_contact_phone,
            u.created_at, u.updated_at, u.deleted_at, u.anonymized_at, u.profile_reviewed_at
        FROM users u
        WHERE u.id = $1
        "#,
        id
    )
    .fetch_optional(pool)
    .await?)
}

pub async fn tags(pool: &PgPool, id: Uuid) -> Result<Vec<String>, AppError> {
    Ok(sqlx::query_scalar!(
        r#"
        SELECT g.name FROM user_groups ug JOIN groups g ON g.id = ug.group_id
        WHERE ug.user_id = $1
        ORDER BY g.name
        "#,
        id
    )
    .fetch_all(pool)
    .await?)
}

pub async fn moderates(pool: &PgPool, id: Uuid) -> Result<Vec<String>, AppError> {
    Ok(sqlx::query_scalar!(
        r#"
        SELECT COALESCE(r.name, c.name) AS "name!"
        FROM moderators m
        LEFT JOIN resources r ON r.id = m.resource_id
        LEFT JOIN collections c ON c.id = m.collection_id
        WHERE m.user_id = $1 AND COALESCE(r.name, c.name) IS NOT NULL
        ORDER BY 1
        "#,
        id
    )
    .fetch_all(pool)
    .await?)
}

pub async fn reservations(pool: &PgPool, id: Uuid) -> Result<Vec<ReportReservation>, AppError> {
    Ok(sqlx::query_as!(
        ReportReservation,
        r#"
        SELECT r.id, r.title, r.description,
            (SELECT string_agg(t #>> '{}', ' ')
             FROM jsonb_path_query(r.description_rich, 'strict $.**.text') t)
                AS description_text,
            r.message_to_admins, r.admin_notes,
            r.contact_person::text AS contact_person, r.contact_email::text AS contact_email,
            r.contact_phone::text AS contact_phone,
            r.status::text AS "status!", r.source, r.rrule,
            COALESCE((SELECT array_agg(DISTINCT rs.name ORDER BY rs.name)
                      FROM occurrences o JOIN resources rs ON rs.id = o.resource_id
                      WHERE o.reservation_id = r.id), '{}') AS "resources!",
            (SELECT COUNT(DISTINCT o.start_time) FROM occurrences o
             WHERE o.reservation_id = r.id) AS "occurrence_count!",
            (SELECT MIN(o.start_time) FROM occurrences o WHERE o.reservation_id = r.id)
                AS first_start,
            (SELECT MAX(o.end_time) FROM occurrences o WHERE o.reservation_id = r.id)
                AS last_end,
            r.cancelled_at, r.cancel_reason, r.created_at, r.deleted_at
        FROM reservations r
        WHERE r.user_id = $1
        ORDER BY first_start DESC NULLS LAST, r.created_at DESC
        "#,
        id
    )
    .fetch_all(pool)
    .await?)
}

/// Other accounts' bookings whose contact email is `email`
pub async fn contact_on_other_bookings(
    pool: &PgPool,
    id: Uuid,
    email: &str,
) -> Result<Vec<ReportContactBooking>, AppError> {
    Ok(sqlx::query_as!(
        ReportContactBooking,
        r#"
        SELECT r.id, r.title, r.user_id AS booker_id,
            r.contact_person::text AS contact_person, r.contact_email::text AS contact_email,
            r.contact_phone::text AS contact_phone,
            (SELECT MIN(o.start_time) FROM occurrences o WHERE o.reservation_id = r.id)
                AS first_start
        FROM reservations r
        WHERE r.user_id <> $1 AND LOWER(r.contact_email) = LOWER($2)
        ORDER BY first_start DESC NULLS LAST
        "#,
        id,
        email
    )
    .fetch_all(pool)
    .await?)
}

pub async fn feedback(pool: &PgPool, id: Uuid) -> Result<Vec<ReportFeedback>, AppError> {
    Ok(sqlx::query_as!(
        ReportFeedback,
        r#"
        SELECT id, reservation_id, start_time, created_at, answered_at, rating,
            attendee_count, issue_description, damage_description, comments, admin_notes
        FROM reservation_feedback
        WHERE user_id = $1
        ORDER BY start_time DESC
        "#,
        id
    )
    .fetch_all(pool)
    .await?)
}

pub async fn surveys(pool: &PgPool, id: Uuid) -> Result<Vec<ReportSurvey>, AppError> {
    Ok(sqlx::query_as!(
        ReportSurvey,
        r#"
        SELECT id, created_at, outcome, rating, feedback, suggestions, admin_notes
        FROM survey_responses
        WHERE user_id = $1
        ORDER BY created_at DESC
        "#,
        id
    )
    .fetch_all(pool)
    .await?)
}

pub async fn bug_reports(pool: &PgPool, id: Uuid) -> Result<Vec<ReportBugReport>, AppError> {
    Ok(sqlx::query_as!(
        ReportBugReport,
        r#"
        SELECT id, created_at, message, reply_email, user_agent, context, admin_notes
        FROM bug_reports
        WHERE user_id = $1
        ORDER BY created_at DESC
        "#,
        id
    )
    .fetch_all(pool)
    .await?)
}

pub async fn reminders(pool: &PgPool, id: Uuid) -> Result<Vec<ReportReminder>, AppError> {
    Ok(sqlx::query_as!(
        ReportReminder,
        r#"
        SELECT reservation_id, start_time, sent_at
        FROM reservation_reminders
        WHERE user_id = $1
        ORDER BY start_time DESC
        "#,
        id
    )
    .fetch_all(pool)
    .await?)
}

/// Emails sent to the account or to its current address
pub async fn emails(pool: &PgPool, id: Uuid, email: &str) -> Result<ReportEmails, AppError> {
    let total = sqlx::query_scalar!(
        r#"SELECT COUNT(*) AS "n!" FROM email_log WHERE user_id = $1 OR recipient = LOWER($2)"#,
        id,
        email
    )
    .fetch_one(pool)
    .await?;
    let latest = sqlx::query_as!(
        ReportEmail,
        r#"
        SELECT sent_at, kind, recipient, subject, status, delivered_at, details
        FROM email_log
        WHERE user_id = $1 OR recipient = LOWER($2)
        ORDER BY sent_at DESC
        LIMIT 50
        "#,
        id,
        email
    )
    .fetch_all(pool)
    .await?;
    let blocked_since = crate::domains::email_log::blocks::problem_for(pool, email)
        .await?
        .map(|problem| problem.since);
    Ok(ReportEmails {
        total,
        latest,
        blocked_since,
    })
}

pub async fn news_read_count(pool: &PgPool, id: Uuid) -> Result<i64, AppError> {
    Ok(sqlx::query_scalar!(
        r#"SELECT COUNT(*) AS "n!" FROM news_reads WHERE user_id = $1"#,
        id
    )
    .fetch_one(pool)
    .await?)
}

pub async fn calendar_feed(
    pool: &PgPool,
    id: Uuid,
) -> Result<Option<ReportCalendarFeed>, AppError> {
    Ok(sqlx::query_as!(
        ReportCalendarFeed,
        "SELECT created_at, last_fetched_at FROM calendar_feeds WHERE user_id = $1",
        id
    )
    .fetch_optional(pool)
    .await?)
}

/// Sessions of the account, one row per session (its latest token)
pub async fn sessions(pool: &PgPool, id: Uuid) -> Result<Vec<ReportSession>, AppError> {
    Ok(sqlx::query_as!(
        ReportSession,
        r#"
        SELECT DISTINCT ON (session_id) session_id, session_started_at, expires_at,
            revoked_at, revoked_reason, ip, user_agent,
            impersonator_id IS NOT NULL AS "impersonated!"
        FROM refresh_tokens
        WHERE user_id = $1
        ORDER BY session_id, created_at DESC
        "#,
        id
    )
    .fetch_all(pool)
    .await?)
}

pub async fn sign_in_codes(pool: &PgPool, email: &str) -> Result<Vec<ReportSignInCode>, AppError> {
    Ok(sqlx::query_as!(
        ReportSignInCode,
        r#"
        SELECT created_at, expires_at, used_at FROM otp_codes
        WHERE LOWER(email) = LOWER($1)
        ORDER BY created_at DESC
        "#,
        email
    )
    .fetch_all(pool)
    .await?)
}

pub async fn failed_sign_in_codes(
    pool: &PgPool,
    email: &str,
) -> Result<Vec<chrono::DateTime<chrono::Utc>>, AppError> {
    Ok(sqlx::query_scalar!(
        r#"
        SELECT attempted_at FROM otp_fails
        WHERE LOWER(email) = LOWER($1)
        ORDER BY attempted_at DESC
        "#,
        email
    )
    .fetch_all(pool)
    .await?)
}

/// Rate-limit counters kept under the email or the account id
pub async fn rate_limit_attempts(
    pool: &PgPool,
    id: Uuid,
    email: &str,
) -> Result<Vec<ReportAttempt>, AppError> {
    Ok(sqlx::query_as!(
        ReportAttempt,
        r#"
        SELECT action, attempted_at FROM auth_attempts
        WHERE LOWER(key) = LOWER($2) OR key = $1
        ORDER BY attempted_at DESC
        "#,
        id.to_string(),
        email
    )
    .fetch_all(pool)
    .await?)
}
