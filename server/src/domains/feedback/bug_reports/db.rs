use sqlx::PgPool;
use uuid::Uuid;

use super::models::{BugReport, BugReportPage, BugReportSummary, NewBugReport};
use crate::{
    domains::feedback::models::{FeedbackListQuery, HandledUpdate},
    errors::AppError,
};

/// Who sent a report
pub struct Sender {
    pub user_id: Option<Uuid>,
    pub impersonator_id: Option<Uuid>,
    pub user_agent: Option<String>,
}

pub async fn create(
    pool: &PgPool,
    report: &NewBugReport,
    sender: Sender,
) -> Result<Uuid, AppError> {
    let id = sqlx::query_scalar!(
        r#"
        INSERT INTO bug_reports
            (user_id, message, wants_reply, reply_email, context, user_agent, impersonator_id)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        RETURNING id
        "#,
        sender.user_id,
        report.message,
        report.wants_reply,
        report.reply_email(),
        report.context,
        sender.user_agent,
        sender.impersonator_id,
    )
    .fetch_one(pool)
    .await?;
    Ok(id)
}

pub async fn list(pool: &PgPool, query: &FeedbackListQuery) -> Result<BugReportPage, AppError> {
    let handled = query.status.as_handled();
    let pattern = query.pattern();

    let items = sqlx::query_as!(
        BugReportSummary,
        r#"
        SELECT b.id, b.created_at, b.user_id,
               u.name AS "user_name?", u.email AS "user_email?",
               b.message, b.wants_reply, b.reply_email,
               b.context->>'href' AS page,
               b.handled_at
        FROM bug_reports b
        LEFT JOIN users u ON u.id = b.user_id
        WHERE ($1::bool IS NULL OR (b.handled_at IS NOT NULL) = $1)
          AND ($2::text IS NULL
               OR b.message ILIKE $2 OR b.reply_email ILIKE $2
               OR u.name ILIKE $2 OR u.email ILIKE $2)
        ORDER BY b.created_at DESC, b.id
        LIMIT $3 OFFSET $4
        "#,
        handled,
        pattern,
        query.limit(),
        query.offset(),
    )
    .fetch_all(pool)
    .await?;

    let total = sqlx::query_scalar!(
        r#"
        SELECT COUNT(*) AS "count!"
        FROM bug_reports b
        LEFT JOIN users u ON u.id = b.user_id
        WHERE ($1::bool IS NULL OR (b.handled_at IS NOT NULL) = $1)
          AND ($2::text IS NULL
               OR b.message ILIKE $2 OR b.reply_email ILIKE $2
               OR u.name ILIKE $2 OR u.email ILIKE $2)
        "#,
        handled,
        pattern,
    )
    .fetch_one(pool)
    .await?;

    Ok(BugReportPage { items, total })
}

pub async fn find(pool: &PgPool, id: Uuid) -> Result<BugReport, AppError> {
    let report = sqlx::query_as!(
        BugReport,
        r#"
        SELECT b.id, b.created_at, b.user_id,
               u.name AS "user_name?", u.email AS "user_email?",
               b.message, b.wants_reply, b.reply_email, b.context, b.user_agent,
               b.impersonator_id, i.name AS "impersonator_name?",
               b.handled_at, b.handled_by, h.name AS "handled_by_name?",
               b.admin_notes
        FROM bug_reports b
        LEFT JOIN users u ON u.id = b.user_id
        LEFT JOIN users i ON i.id = b.impersonator_id
        LEFT JOIN users h ON h.id = b.handled_by
        WHERE b.id = $1
        "#,
        id
    )
    .fetch_one(pool)
    .await?;
    Ok(report)
}

/// Applies `update`. Marking an already handled report handled keeps who handled it first.
pub async fn update(
    pool: &PgPool,
    id: Uuid,
    update: &HandledUpdate,
    admin_id: Uuid,
) -> Result<(), AppError> {
    let notes = update
        .admin_notes
        .as_deref()
        .map(str::trim)
        .map(|n| (!n.is_empty()).then(|| n.to_string()));
    let result = sqlx::query!(
        r#"
        UPDATE bug_reports SET
            handled_at = CASE
                WHEN $2::bool IS NULL THEN handled_at
                WHEN $2 THEN COALESCE(handled_at, now())
                ELSE NULL END,
            handled_by = CASE
                WHEN $2::bool IS NULL THEN handled_by
                WHEN $2 THEN COALESCE(handled_by, $3)
                ELSE NULL END,
            admin_notes = CASE WHEN $4 THEN $5 ELSE admin_notes END
        WHERE id = $1
        "#,
        id,
        update.handled,
        admin_id,
        notes.is_some(),
        notes.flatten(),
    )
    .execute(pool)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    Ok(())
}

pub async fn open_count(pool: &PgPool) -> Result<i64, AppError> {
    let count = sqlx::query_scalar!(
        r#"SELECT COUNT(*) AS "count!" FROM bug_reports WHERE handled_at IS NULL"#
    )
    .fetch_one(pool)
    .await?;
    Ok(count)
}
