use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use super::models::Person;
use crate::errors::AppError;

/// People whose name matches `pattern` (an ILIKE pattern) and who have a confirmed booking
/// ending after `since` on a resource the caller can see (admins see every resource).
/// The same visibility rule as the calendar (`reservations::db::list_filtered`).
pub async fn search(
    pool: &PgPool,
    pattern: &str,
    is_admin: bool,
    group_ids: &[Uuid],
    since: DateTime<Utc>,
    limit: i64,
) -> Result<Vec<Person>, AppError> {
    let people = sqlx::query_as!(
        Person,
        r#"
        SELECT u.id, u.name
        FROM users u
        WHERE u.deleted_at IS NULL
          AND u.name <> ''
          AND u.name ILIKE $1
          AND EXISTS (
              SELECT 1
              FROM reservations r
              JOIN occurrences o ON o.reservation_id = r.id
              JOIN resources rs ON rs.id = o.resource_id
              WHERE r.user_id = u.id
                AND r.status = 'confirmed'
                AND r.deleted_at IS NULL
                AND o.end_time > $4
                AND ($2 OR rs.is_public
                     OR EXISTS (SELECT 1 FROM resource_visibility_groups vg
                                WHERE vg.resource_id = rs.id AND vg.group_id = ANY($3))
                     OR (rs.reservation_restricted AND EXISTS (
                         SELECT 1 FROM resource_groups rg
                         WHERE rg.resource_id = rs.id AND rg.group_id = ANY($3))))
          )
        ORDER BY u.name, u.id
        LIMIT $5
        "#,
        pattern,
        is_admin,
        group_ids,
        since,
        limit
    )
    .fetch_all(pool)
    .await?;
    Ok(people)
}

/// One person, if the caller may look them up: they have a visible booking ending after
/// `since`, or the caller is an admin
pub async fn find(
    pool: &PgPool,
    id: Uuid,
    is_admin: bool,
    group_ids: &[Uuid],
    since: DateTime<Utc>,
) -> Result<Option<Person>, AppError> {
    let person = sqlx::query_as!(
        Person,
        r#"
        SELECT u.id, u.name
        FROM users u
        WHERE u.id = $1
          AND u.deleted_at IS NULL
          AND ($2 OR EXISTS (
              SELECT 1
              FROM reservations r
              JOIN occurrences o ON o.reservation_id = r.id
              JOIN resources rs ON rs.id = o.resource_id
              WHERE r.user_id = u.id
                AND r.status = 'confirmed'
                AND r.deleted_at IS NULL
                AND o.end_time > $4
                AND (rs.is_public
                     OR EXISTS (SELECT 1 FROM resource_visibility_groups vg
                                WHERE vg.resource_id = rs.id AND vg.group_id = ANY($3))
                     OR (rs.reservation_restricted AND EXISTS (
                         SELECT 1 FROM resource_groups rg
                         WHERE rg.resource_id = rs.id AND rg.group_id = ANY($3))))
          ))
        "#,
        id,
        is_admin,
        group_ids,
        since
    )
    .fetch_optional(pool)
    .await?;
    Ok(person)
}
