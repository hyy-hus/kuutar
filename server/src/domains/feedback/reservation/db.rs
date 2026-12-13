use chrono::{DateTime, Duration, Utc};
use sqlx::{PgPool, types::Json};
use uuid::Uuid;

use super::models::{
    FeedbackRequest, FeedbackResource, NormalizedAnswer, OwnAnswer, PENDING_DAYS,
    ReservationFeedback, ReservationFeedbackAnswer, ReservationFeedbackListQuery,
    ReservationFeedbackPage, ResourceFeedbackSummary,
};
use crate::{
    domains::{
        feedback::models::{HandledUpdate, page_limit, page_offset, search_pattern},
        moderation::viewer::Viewer,
    },
    errors::AppError,
};

/// Whose answers a staff member sees: every one for admins, otherwise those about bookings
/// that include a resource they moderate
pub struct Scope {
    pub all: bool,
    pub resource_ids: Vec<Uuid>,
}

impl From<&Viewer> for Scope {
    fn from(viewer: &Viewer) -> Self {
        Self {
            all: viewer.is_admin,
            resource_ids: viewer.moderated.iter().copied().collect(),
        }
    }
}

/// The signed-in user's open requests from the last [`PENDING_DAYS`], newest first
pub async fn pending_for_user(
    pool: &PgPool,
    user_id: Uuid,
    now: DateTime<Utc>,
) -> Result<Vec<FeedbackRequest>, AppError> {
    let since = now - Duration::days(PENDING_DAYS);
    let rows = sqlx::query_as!(
        FeedbackRequest,
        r#"
        SELECT f.id, f.reservation_id, r.title, f.start_time, f.end_time,
               (SELECT coalesce(json_agg(json_build_object('id', res.id, 'name', res.name)
                                         ORDER BY res.name), '[]'::json)
                FROM occurrences o JOIN resources res ON res.id = o.resource_id
                WHERE o.reservation_id = f.reservation_id AND o.start_time = f.start_time)
                   AS "resources!: Json<Vec<FeedbackResource>>",
               false AS "answered!", false AS "dismissed!",
               NULL::json AS "answer: Json<OwnAnswer>"
        FROM reservation_feedback f
        JOIN reservations r ON r.id = f.reservation_id
        WHERE f.user_id = $1 AND f.answered_at IS NULL AND f.dismissed_at IS NULL
          AND f.end_time > $2 AND f.end_time <= $3
          AND r.status = 'confirmed' AND r.deleted_at IS NULL
        ORDER BY f.end_time DESC
        LIMIT 20
        "#,
        user_id,
        since,
        now,
    )
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// One request with its owner, whatever its state
pub async fn find_request(
    pool: &PgPool,
    id: Uuid,
) -> Result<(FeedbackRequest, Option<Uuid>), AppError> {
    let row = sqlx::query!(
        r#"
        SELECT f.id, f.reservation_id, r.title, f.start_time, f.end_time, f.user_id,
               (SELECT coalesce(json_agg(json_build_object('id', res.id, 'name', res.name)
                                         ORDER BY res.name), '[]'::json)
                FROM occurrences o JOIN resources res ON res.id = o.resource_id
                WHERE o.reservation_id = f.reservation_id AND o.start_time = f.start_time)
                   AS "resources!: Json<Vec<FeedbackResource>>",
               f.answered_at IS NOT NULL AS "answered!",
               f.dismissed_at IS NOT NULL AS "dismissed!",
               CASE WHEN f.answered_at IS NOT NULL THEN json_build_object(
                   'answered_at', f.answered_at, 'rating', f.rating,
                   'attendee_count', f.attendee_count, 'had_issues', f.had_issues,
                   'issue_description', f.issue_description,
                   'issue_resource_ids', f.issue_resource_ids,
                   'had_damage', f.had_damage, 'damage_description', f.damage_description,
                   'comments', f.comments) END AS "answer: Json<OwnAnswer>"
        FROM reservation_feedback f
        JOIN reservations r ON r.id = f.reservation_id
        WHERE f.id = $1 AND r.deleted_at IS NULL
        "#,
        id
    )
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::NotFound)?;
    Ok((
        FeedbackRequest {
            id: row.id,
            reservation_id: row.reservation_id,
            title: row.title,
            start_time: row.start_time,
            end_time: row.end_time,
            resources: row.resources,
            answered: row.answered,
            dismissed: row.dismissed,
            answer: row.answer,
        },
        row.user_id,
    ))
}

/// Saves an answer. A dismissed request can still be answered (e.g. from the email); an
/// answered one cannot be answered again. Returns false when it already was.
pub async fn answer(
    pool: &PgPool,
    id: Uuid,
    answer: &ReservationFeedbackAnswer,
    normalized: &NormalizedAnswer,
) -> Result<bool, AppError> {
    let result = sqlx::query!(
        r#"
        UPDATE reservation_feedback SET
            answered_at = now(), dismissed_at = NULL,
            rating = $2, attendee_count = $3,
            had_issues = $4, issue_description = $5, issue_resource_ids = $6,
            had_damage = $7, damage_description = $8, comments = $9
        WHERE id = $1 AND answered_at IS NULL
        "#,
        id,
        answer.rating,
        answer.attendee_count,
        answer.had_issues,
        normalized.issue_description,
        &normalized.issue_resource_ids,
        answer.had_damage,
        normalized.damage_description,
        normalized.comments,
    )
    .execute(pool)
    .await?;
    Ok(result.rows_affected() == 1)
}

/// Hides an unanswered request from the front page
pub async fn dismiss(pool: &PgPool, id: Uuid) -> Result<(), AppError> {
    sqlx::query!(
        r#"
        UPDATE reservation_feedback SET dismissed_at = now()
        WHERE id = $1 AND answered_at IS NULL AND dismissed_at IS NULL
        "#,
        id
    )
    .execute(pool)
    .await?;
    Ok(())
}

/// Answers the scope covers, newest first
pub async fn list(
    pool: &PgPool,
    scope: &Scope,
    query: &ReservationFeedbackListQuery,
) -> Result<ReservationFeedbackPage, AppError> {
    let handled = query.status.as_handled();
    let pattern = search_pattern(query.q.as_deref());

    let items = sqlx::query_as!(
        ReservationFeedback,
        r#"
        SELECT f.id, f.reservation_id, r.title, f.start_time, f.end_time,
               (SELECT coalesce(json_agg(json_build_object('id', res.id, 'name', res.name)
                                         ORDER BY res.name), '[]'::json)
                FROM occurrences o JOIN resources res ON res.id = o.resource_id
                WHERE o.reservation_id = f.reservation_id AND o.start_time = f.start_time)
                   AS "resources!: Json<Vec<FeedbackResource>>",
               f.user_id, u.name AS "user_name?",
               f.answered_at AS "answered_at!", f.rating AS "rating!", f.attendee_count,
               f.had_issues, f.issue_description, f.issue_resource_ids,
               f.had_damage, f.damage_description, f.comments,
               f.handled_at, h.name AS "handled_by_name?", f.admin_notes
        FROM reservation_feedback f
        JOIN reservations r ON r.id = f.reservation_id
        LEFT JOIN users u ON u.id = f.user_id
        LEFT JOIN users h ON h.id = f.handled_by
        WHERE f.answered_at IS NOT NULL
          AND ($1 OR EXISTS (
                SELECT 1 FROM occurrences o
                WHERE o.reservation_id = f.reservation_id AND o.start_time = f.start_time
                  AND o.resource_id = ANY($2)))
          AND ($3::bool IS NULL OR (f.handled_at IS NOT NULL) = $3)
          AND (NOT $4 OR f.had_issues IS TRUE OR f.had_damage IS TRUE)
          AND ($5::uuid IS NULL OR EXISTS (
                SELECT 1 FROM occurrences o
                WHERE o.reservation_id = f.reservation_id AND o.start_time = f.start_time
                  AND o.resource_id = $5))
          AND ($6::text IS NULL OR r.title ILIKE $6 OR u.name ILIKE $6
               OR f.issue_description ILIKE $6 OR f.damage_description ILIKE $6
               OR f.comments ILIKE $6)
          AND ($9::uuid IS NULL OR f.reservation_id = $9)
        ORDER BY f.answered_at DESC, f.id
        LIMIT $7 OFFSET $8
        "#,
        scope.all,
        &scope.resource_ids,
        handled,
        query.problems_only,
        query.resource_id,
        pattern,
        page_limit(query.limit),
        page_offset(query.offset),
        query.reservation_id,
    )
    .fetch_all(pool)
    .await?;

    let total = sqlx::query_scalar!(
        r#"
        SELECT COUNT(*) AS "count!"
        FROM reservation_feedback f
        JOIN reservations r ON r.id = f.reservation_id
        LEFT JOIN users u ON u.id = f.user_id
        WHERE f.answered_at IS NOT NULL
          AND ($1 OR EXISTS (
                SELECT 1 FROM occurrences o
                WHERE o.reservation_id = f.reservation_id AND o.start_time = f.start_time
                  AND o.resource_id = ANY($2)))
          AND ($3::bool IS NULL OR (f.handled_at IS NOT NULL) = $3)
          AND (NOT $4 OR f.had_issues IS TRUE OR f.had_damage IS TRUE)
          AND ($5::uuid IS NULL OR EXISTS (
                SELECT 1 FROM occurrences o
                WHERE o.reservation_id = f.reservation_id AND o.start_time = f.start_time
                  AND o.resource_id = $5))
          AND ($6::text IS NULL OR r.title ILIKE $6 OR u.name ILIKE $6
               OR f.issue_description ILIKE $6 OR f.damage_description ILIKE $6
               OR f.comments ILIKE $6)
          AND ($7::uuid IS NULL OR f.reservation_id = $7)
        "#,
        scope.all,
        &scope.resource_ids,
        handled,
        query.problems_only,
        query.resource_id,
        pattern,
        query.reservation_id,
    )
    .fetch_one(pool)
    .await?;

    Ok(ReservationFeedbackPage { items, total })
}

/// One answer, if the scope covers it
pub async fn find(pool: &PgPool, scope: &Scope, id: Uuid) -> Result<ReservationFeedback, AppError> {
    let mut page = list_one(pool, scope, id).await?;
    page.pop().ok_or(AppError::NotFound)
}

async fn list_one(
    pool: &PgPool,
    scope: &Scope,
    id: Uuid,
) -> Result<Vec<ReservationFeedback>, AppError> {
    let rows = sqlx::query_as!(
        ReservationFeedback,
        r#"
        SELECT f.id, f.reservation_id, r.title, f.start_time, f.end_time,
               (SELECT coalesce(json_agg(json_build_object('id', res.id, 'name', res.name)
                                         ORDER BY res.name), '[]'::json)
                FROM occurrences o JOIN resources res ON res.id = o.resource_id
                WHERE o.reservation_id = f.reservation_id AND o.start_time = f.start_time)
                   AS "resources!: Json<Vec<FeedbackResource>>",
               f.user_id, u.name AS "user_name?",
               f.answered_at AS "answered_at!", f.rating AS "rating!", f.attendee_count,
               f.had_issues, f.issue_description, f.issue_resource_ids,
               f.had_damage, f.damage_description, f.comments,
               f.handled_at, h.name AS "handled_by_name?", f.admin_notes
        FROM reservation_feedback f
        JOIN reservations r ON r.id = f.reservation_id
        LEFT JOIN users u ON u.id = f.user_id
        LEFT JOIN users h ON h.id = f.handled_by
        WHERE f.answered_at IS NOT NULL
          AND f.id = $1
          AND ($2 OR EXISTS (
                SELECT 1 FROM occurrences o
                WHERE o.reservation_id = f.reservation_id AND o.start_time = f.start_time
                  AND o.resource_id = ANY($3)))
        "#,
        id,
        scope.all,
        &scope.resource_ids,
    )
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// Marks an answer handled or open and edits the notes. The caller has checked the scope.
pub async fn update(
    pool: &PgPool,
    id: Uuid,
    update: &HandledUpdate,
    staff_id: Uuid,
) -> Result<(), AppError> {
    let notes = update
        .admin_notes
        .as_deref()
        .map(str::trim)
        .map(|n| (!n.is_empty()).then(|| n.to_string()));
    let result = sqlx::query!(
        r#"
        UPDATE reservation_feedback SET
            handled_at = CASE
                WHEN $2::bool IS NULL THEN handled_at
                WHEN $2 THEN COALESCE(handled_at, now())
                ELSE NULL END,
            handled_by = CASE
                WHEN $2::bool IS NULL THEN handled_by
                WHEN $2 THEN COALESCE(handled_by, $3)
                ELSE NULL END,
            admin_notes = CASE WHEN $4 THEN $5 ELSE admin_notes END
        WHERE id = $1 AND answered_at IS NOT NULL
        "#,
        id,
        update.handled,
        staff_id,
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

/// Unhandled answers worth reading (problems, damage or comments) that the scope covers
pub async fn open_count(pool: &PgPool, scope: &Scope) -> Result<i64, AppError> {
    let count = sqlx::query_scalar!(
        r#"
        SELECT COUNT(*) AS "count!"
        FROM reservation_feedback f
        WHERE f.answered_at IS NOT NULL AND f.handled_at IS NULL
          AND (f.had_issues IS TRUE OR f.had_damage IS TRUE OR f.comments IS NOT NULL)
          AND ($1 OR EXISTS (
                SELECT 1 FROM occurrences o
                WHERE o.reservation_id = f.reservation_id AND o.start_time = f.start_time
                  AND o.resource_id = ANY($2)))
        "#,
        scope.all,
        &scope.resource_ids,
    )
    .fetch_one(pool)
    .await?;
    Ok(count)
}

/// Answers per resource since `from`, for the resources the scope covers
pub async fn summary(
    pool: &PgPool,
    scope: &Scope,
    from: DateTime<Utc>,
) -> Result<Vec<ResourceFeedbackSummary>, AppError> {
    let rows = sqlx::query_as!(
        ResourceFeedbackSummary,
        r#"
        SELECT res.id AS resource_id, res.name,
               COUNT(*) AS "answers!",
               AVG(f.rating)::float8 AS average_rating,
               AVG(f.attendee_count)::float8 AS average_attendees,
               COUNT(*) FILTER (WHERE f.had_issues IS TRUE OR f.had_damage IS TRUE)
                   AS "problems!"
        FROM reservation_feedback f
        JOIN occurrences o
            ON o.reservation_id = f.reservation_id AND o.start_time = f.start_time
        JOIN resources res ON res.id = o.resource_id
        WHERE f.answered_at IS NOT NULL AND f.answered_at >= $1
          AND ($2 OR o.resource_id = ANY($3))
        GROUP BY res.id, res.name
        ORDER BY COUNT(*) DESC, res.name
        "#,
        from,
        scope.all,
        &scope.resource_ids,
    )
    .fetch_all(pool)
    .await?;
    Ok(rows)
}
