use sqlx::PgPool;
use uuid::Uuid;

use super::models::{AuditEvent, AuditPage, AuditPerson, AuditQuery, NewAuditEvent};
use crate::errors::AppError;

/// Events a page of the log shows
pub const PAGE_SIZE: i64 = 50;
/// How long events are kept
pub const RETENTION_DAYS: i32 = 365;

pub async fn insert(pool: &PgPool, event: &NewAuditEvent) -> Result<(), AppError> {
    sqlx::query!(
        r#"
        INSERT INTO audit_events (actor_id, impersonator_id, session_id, method, route,
            target_type, target_id, status, ip, user_agent, fields)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
        "#,
        event.actor_id,
        event.impersonator_id,
        event.session_id,
        event.method,
        event.route,
        event.target_type,
        event.target_id,
        event.status as i16,
        event.ip,
        event.user_agent,
        &event.fields
    )
    .execute(pool)
    .await?;
    Ok(())
}

/// The id of the active account with this email, for sign-ins
pub async fn user_id_by_email(pool: &PgPool, email: &str) -> Result<Option<Uuid>, AppError> {
    Ok(sqlx::query_scalar!(
        "SELECT id FROM users WHERE LOWER(email) = LOWER($1) AND deleted_at IS NULL",
        email
    )
    .fetch_optional(pool)
    .await?)
}

/// One page of events matching the filters, newest first
pub async fn list(pool: &PgPool, q: &AuditQuery) -> Result<AuditPage, AppError> {
    let page = q.page.unwrap_or(1).max(1);
    let rows = sqlx::query!(
        r#"
        SELECT e.id, e.at, e.actor_id, a.name AS "actor_name?", a.email AS "actor_email?",
            e.impersonator_id, i.name AS "impersonator_name?", i.email AS "impersonator_email?",
            e.method, e.route, e.target_type, e.target_id, e.status, e.ip, e.user_agent,
            e.fields,
            CASE e.target_type
                WHEN 'users' THEN (SELECT COALESCE(NULLIF(u.name, ''), u.email) FROM users u
                    WHERE u.id::text = e.target_id)
                WHEN 'people' THEN (SELECT COALESCE(NULLIF(u.name, ''), u.email) FROM users u
                    WHERE u.id::text = e.target_id)
                WHEN 'reservations' THEN (SELECT r.title FROM reservations r
                    WHERE r.id::text = e.target_id)
                WHEN 'resources' THEN (SELECT r.name FROM resources r
                    WHERE r.id::text = e.target_id)
            END AS target_label,
            COUNT(*) OVER () AS "total!"
        FROM audit_events e
        LEFT JOIN users a ON a.id = e.actor_id
        LEFT JOIN users i ON i.id = e.impersonator_id
        WHERE ($1::uuid IS NULL OR e.actor_id = $1 OR e.impersonator_id = $1
                OR (e.target_type IN ('users', 'people') AND e.target_id = $1::text))
          AND ($2::text IS NULL OR e.target_type = $2)
          AND ($3::text IS NULL OR e.target_id = $3)
          AND ($4::timestamptz IS NULL OR e.at >= $4)
          AND ($5::timestamptz IS NULL OR e.at < $5)
          AND (NOT $6 OR e.status >= 400)
        ORDER BY e.at DESC, e.id DESC
        LIMIT $7 OFFSET $8
        "#,
        q.person,
        q.target_type,
        q.target_id,
        q.from,
        q.to,
        q.failed,
        PAGE_SIZE,
        (page - 1) * PAGE_SIZE
    )
    .fetch_all(pool)
    .await?;

    let total = match rows.first() {
        Some(row) => row.total,
        // Past the last page: count without a window
        None if page > 1 => count(pool, q).await?,
        None => 0,
    };
    let person = |id: Option<Uuid>, name: Option<String>, email: Option<String>| {
        id.map(|id| AuditPerson { id, name, email })
    };
    let events = rows
        .into_iter()
        .map(|r| AuditEvent {
            id: r.id,
            at: r.at,
            actor: person(r.actor_id, r.actor_name, r.actor_email),
            impersonator: person(r.impersonator_id, r.impersonator_name, r.impersonator_email),
            method: r.method,
            route: r.route,
            target_type: r.target_type,
            target_id: r.target_id,
            target_label: r.target_label,
            status: r.status,
            ip: r.ip,
            user_agent: r.user_agent,
            fields: r.fields,
        })
        .collect();
    Ok(AuditPage { events, total })
}

async fn count(pool: &PgPool, q: &AuditQuery) -> Result<i64, AppError> {
    Ok(sqlx::query_scalar!(
        r#"
        SELECT COUNT(*) AS "n!" FROM audit_events e
        WHERE ($1::uuid IS NULL OR e.actor_id = $1 OR e.impersonator_id = $1
                OR (e.target_type IN ('users', 'people') AND e.target_id = $1::text))
          AND ($2::text IS NULL OR e.target_type = $2)
          AND ($3::text IS NULL OR e.target_id = $3)
          AND ($4::timestamptz IS NULL OR e.at >= $4)
          AND ($5::timestamptz IS NULL OR e.at < $5)
          AND (NOT $6 OR e.status >= 400)
        "#,
        q.person,
        q.target_type,
        q.target_id,
        q.from,
        q.to,
        q.failed
    )
    .fetch_one(pool)
    .await?)
}

/// Deletes events older than [`RETENTION_DAYS`]; returns how many
pub async fn purge_old_events(pool: &PgPool) -> Result<u64, AppError> {
    let deleted = sqlx::query!(
        "DELETE FROM audit_events WHERE at < now() - make_interval(days => $1)",
        RETENTION_DAYS
    )
    .execute(pool)
    .await?
    .rows_affected();
    Ok(deleted)
}
