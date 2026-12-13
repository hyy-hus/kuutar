use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use super::models::{
    SurveyAnswer, SurveyListQuery, SurveyPage, SurveyResponse, SurveySummary, clean,
};
use crate::{
    domains::feedback::models::{HandledUpdate, page_limit, page_offset, search_pattern},
    errors::AppError,
};

/// What decides whether a user may be asked
pub struct Eligibility {
    /// Answered or dismissed within the cooldown
    pub recently_responded: bool,
    /// Has had a confirmed reservation that has already ended
    pub has_used_kuutar: bool,
}

pub async fn eligibility(
    pool: &PgPool,
    user_id: Uuid,
    cooldown_days: i16,
) -> Result<Eligibility, AppError> {
    let row = sqlx::query!(
        r#"
        SELECT
            EXISTS (
                SELECT 1 FROM survey_responses
                WHERE user_id = $1 AND created_at > now() - make_interval(days => $2)
            ) AS "recent!",
            EXISTS (
                SELECT 1 FROM reservations r
                JOIN occurrences o ON o.reservation_id = r.id
                WHERE r.user_id = $1 AND r.status = 'confirmed'
                  AND r.deleted_at IS NULL AND o.end_time < now()
            ) AS "used!"
        "#,
        user_id,
        cooldown_days as i32,
    )
    .fetch_one(pool)
    .await?;
    Ok(Eligibility {
        recently_responded: row.recent,
        has_used_kuutar: row.used,
    })
}

pub async fn insert_answer(
    pool: &PgPool,
    user_id: Uuid,
    answer: &SurveyAnswer,
) -> Result<(), AppError> {
    sqlx::query!(
        r#"
        INSERT INTO survey_responses (user_id, outcome, rating, feedback, suggestions)
        VALUES ($1, 'answered', $2, $3, $4)
        "#,
        user_id,
        answer.rating,
        clean(&answer.feedback),
        clean(&answer.suggestions),
    )
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn insert_dismissal(pool: &PgPool, user_id: Uuid) -> Result<(), AppError> {
    sqlx::query!(
        "INSERT INTO survey_responses (user_id, outcome) VALUES ($1, 'dismissed')",
        user_id
    )
    .execute(pool)
    .await?;
    Ok(())
}

/// Answers (never dismissals), newest first
pub async fn list(pool: &PgPool, query: &SurveyListQuery) -> Result<SurveyPage, AppError> {
    let handled = query.status.as_handled();
    let pattern = search_pattern(query.q.as_deref());

    let items = sqlx::query_as!(
        SurveyResponse,
        r#"
        SELECT s.id, s.created_at, s.user_id,
               u.name AS "user_name?", u.email AS "user_email?",
               s.rating AS "rating!", s.feedback, s.suggestions,
               s.handled_at, h.name AS "handled_by_name?", s.admin_notes
        FROM survey_responses s
        LEFT JOIN users u ON u.id = s.user_id
        LEFT JOIN users h ON h.id = s.handled_by
        WHERE s.outcome = 'answered'
          AND ($1::bool IS NULL OR (s.handled_at IS NOT NULL) = $1)
          AND (NOT $2 OR s.feedback IS NOT NULL OR s.suggestions IS NOT NULL)
          AND ($3::smallint IS NULL OR s.rating >= $3)
          AND ($4::smallint IS NULL OR s.rating <= $4)
          AND ($5::text IS NULL OR s.feedback ILIKE $5 OR s.suggestions ILIKE $5
               OR u.name ILIKE $5 OR u.email ILIKE $5)
        ORDER BY s.created_at DESC, s.id
        LIMIT $6 OFFSET $7
        "#,
        handled,
        query.has_text,
        query.min_rating,
        query.max_rating,
        pattern,
        page_limit(query.limit),
        page_offset(query.offset),
    )
    .fetch_all(pool)
    .await?;

    let total = sqlx::query_scalar!(
        r#"
        SELECT COUNT(*) AS "count!"
        FROM survey_responses s
        LEFT JOIN users u ON u.id = s.user_id
        WHERE s.outcome = 'answered'
          AND ($1::bool IS NULL OR (s.handled_at IS NOT NULL) = $1)
          AND (NOT $2 OR s.feedback IS NOT NULL OR s.suggestions IS NOT NULL)
          AND ($3::smallint IS NULL OR s.rating >= $3)
          AND ($4::smallint IS NULL OR s.rating <= $4)
          AND ($5::text IS NULL OR s.feedback ILIKE $5 OR s.suggestions ILIKE $5
               OR u.name ILIKE $5 OR u.email ILIKE $5)
        "#,
        handled,
        query.has_text,
        query.min_rating,
        query.max_rating,
        pattern,
    )
    .fetch_one(pool)
    .await?;

    Ok(SurveyPage { items, total })
}

pub async fn find(pool: &PgPool, id: Uuid) -> Result<SurveyResponse, AppError> {
    let item = sqlx::query_as!(
        SurveyResponse,
        r#"
        SELECT s.id, s.created_at, s.user_id,
               u.name AS "user_name?", u.email AS "user_email?",
               s.rating AS "rating!", s.feedback, s.suggestions,
               s.handled_at, h.name AS "handled_by_name?", s.admin_notes
        FROM survey_responses s
        LEFT JOIN users u ON u.id = s.user_id
        LEFT JOIN users h ON h.id = s.handled_by
        WHERE s.id = $1 AND s.outcome = 'answered'
        "#,
        id
    )
    .fetch_one(pool)
    .await?;
    Ok(item)
}

/// Same rules as bug reports: marking handled again keeps who handled it first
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
        UPDATE survey_responses SET
            handled_at = CASE
                WHEN $2::bool IS NULL THEN handled_at
                WHEN $2 THEN COALESCE(handled_at, now())
                ELSE NULL END,
            handled_by = CASE
                WHEN $2::bool IS NULL THEN handled_by
                WHEN $2 THEN COALESCE(handled_by, $3)
                ELSE NULL END,
            admin_notes = CASE WHEN $4 THEN $5 ELSE admin_notes END
        WHERE id = $1 AND outcome = 'answered'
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

pub async fn summary(
    pool: &PgPool,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> Result<SurveySummary, AppError> {
    let row = sqlx::query!(
        r#"
        SELECT
            COUNT(*) FILTER (WHERE outcome = 'answered') AS "answered!",
            COUNT(*) FILTER (WHERE outcome = 'dismissed') AS "dismissed!",
            AVG(rating)::float8 AS average,
            ARRAY[
                COUNT(*) FILTER (WHERE rating = 1),
                COUNT(*) FILTER (WHERE rating = 2),
                COUNT(*) FILTER (WHERE rating = 3),
                COUNT(*) FILTER (WHERE rating = 4),
                COUNT(*) FILTER (WHERE rating = 5)
            ] AS "distribution!"
        FROM survey_responses
        WHERE created_at >= $1 AND created_at < $2
        "#,
        from,
        to,
    )
    .fetch_one(pool)
    .await?;
    Ok(SurveySummary {
        from,
        to,
        answered: row.answered,
        dismissed: row.dismissed,
        average: row.average,
        distribution: row.distribution,
    })
}

/// Answers with text that no admin has read
pub async fn unread_count(pool: &PgPool) -> Result<i64, AppError> {
    let count = sqlx::query_scalar!(
        r#"
        SELECT COUNT(*) AS "count!" FROM survey_responses
        WHERE outcome = 'answered' AND handled_at IS NULL
          AND (feedback IS NOT NULL OR suggestions IS NOT NULL)
        "#
    )
    .fetch_one(pool)
    .await?;
    Ok(count)
}
