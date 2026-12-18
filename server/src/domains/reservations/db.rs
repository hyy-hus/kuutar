use std::collections::HashMap;

use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use super::models::{
    CreateOccurrencePayload, CreateReservationPayload, Occurrence, Reservation, ReservationStatus,
    ReservationWithOccurrences, UpdateReservationPayload,
};
use crate::{
    domains::reservations::models::{
        BatchImportReport, PortableDescription, PortableReservationImport,
    },
    errors::AppError,
    utils::rich_text,
};

/// Lists reservations overlapping the window. Occurrences on non-public resources the viewer
/// cannot see (`viewer_group_ids`) are left out, except in the owner's own listing
/// (`target_user_id`) and for admins.
pub async fn list_filtered(
    pool: &PgPool,
    start_date: DateTime<Utc>,
    end_date: DateTime<Utc>,
    resource_id: Option<Uuid>,
    status: Option<ReservationStatus>,
    round_id: Option<Uuid>,
    is_admin: bool,
    target_user_id: Option<Uuid>,
    viewer_group_ids: &[Uuid],
    // Only reservations touching one of these; all their occurrences in the range are still
    // returned, so callers can tell whether every resource is in the set (moderators)
    touching: Option<&[Uuid]>,
    // Only this person's reservations, without widening what the caller sees (unlike
    // `target_user_id`, which is the caller asking for their own)
    owner_id: Option<Uuid>,
) -> Result<Vec<ReservationWithOccurrences>, AppError> {
    let sees_all = is_admin || target_user_id.is_some();
    let reservation_ids = sqlx::query_scalar!(
        r#"
        SELECT DISTINCT r.id
        FROM reservations r
        LEFT JOIN occurrences o ON o.reservation_id = r.id
        WHERE r.deleted_at IS NULL
          AND o.start_time < $2
          AND o.end_time > $1
          AND ($3::uuid IS NULL OR o.resource_id = $3)
          AND ($4::reservation_status IS NULL OR r.status = $4)
          AND ($5::uuid IS NULL OR r.user_id = $5)
          AND ($8::uuid IS NULL OR r.round_id = $8)
          AND ($9::uuid[] IS NULL OR o.resource_id = ANY($9))
          AND ($10::uuid IS NULL OR r.user_id = $10)
          AND ($6 OR EXISTS (
              SELECT 1 FROM resources rs
              WHERE rs.id = o.resource_id
                AND (rs.is_public
                     OR EXISTS (SELECT 1 FROM resource_visibility_groups vg WHERE vg.resource_id = rs.id AND vg.group_id = ANY($7))
                     OR (rs.reservation_restricted AND EXISTS (
                         SELECT 1 FROM resource_groups rg WHERE rg.resource_id = rs.id AND rg.group_id = ANY($7)
                     )))
          ))
        "#,
        start_date,
        end_date,
        resource_id,
        status as Option<ReservationStatus>,
        target_user_id,
        sees_all,
        viewer_group_ids,
        round_id,
        touching,
        owner_id
    )
    .fetch_all(pool)
    .await?;

    if reservation_ids.is_empty() {
        return Ok(Vec::new());
    }

    let reservations = sqlx::query_as!(
        Reservation,
        r#"
        SELECT 
            r.id, 
            r.user_id,
            u.name AS "user_name?",
            u.email AS "user_email?",
            r.title, 
            r.description_rich AS description,
            r.message_to_admins,
            r.admin_notes,
            r.contact_person, 
            r.contact_email, 
            r.contact_phone,
            r.rrule, 
            r.status AS "status: ReservationStatus",
            r.source,
            r.contract_id, 
            r.contract_printed_at,
            r.cancelled_at,
            r.cancelled_by,
            r.cancel_reason,
            r.round_id,
            rr.name AS "round_name?",
            r.round_priority,
            r.created_at, 
            r.updated_at
        FROM reservations r
        LEFT JOIN users u ON u.id = r.user_id
        LEFT JOIN reservation_rounds rr ON rr.id = r.round_id
        WHERE r.id = ANY($1) AND r.deleted_at IS NULL
        ORDER BY r.created_at DESC
        "#,
        &reservation_ids
    )
    .fetch_all(pool)
    .await?;

    // All occurrences of the listed reservations in one query, grouped in Rust
    let occurrence_rows = sqlx::query_as!(
        Occurrence,
        r#"
        SELECT o.id, o.reservation_id, o.resource_id, o.start_time, o.end_time, o.created_at
        FROM occurrences o
        WHERE o.reservation_id = ANY($1)
          AND o.start_time < $3
          AND o.end_time > $2
          AND ($4::uuid IS NULL OR o.resource_id = $4)
          AND ($5 OR EXISTS (
              SELECT 1 FROM resources rs
              WHERE rs.id = o.resource_id
                AND (rs.is_public
                     OR EXISTS (SELECT 1 FROM resource_visibility_groups vg WHERE vg.resource_id = rs.id AND vg.group_id = ANY($6))
                     OR (rs.reservation_restricted AND EXISTS (
                         SELECT 1 FROM resource_groups rg WHERE rg.resource_id = rs.id AND rg.group_id = ANY($6)
                     )))
          ))
        ORDER BY o.start_time ASC, o.id
        "#,
        &reservation_ids,
        start_date,
        end_date,
        resource_id,
        sees_all,
        viewer_group_ids
    )
    .fetch_all(pool)
    .await?;

    let mut occurrences_by_reservation: HashMap<Uuid, Vec<Occurrence>> = HashMap::new();
    for occurrence in occurrence_rows {
        occurrences_by_reservation
            .entry(occurrence.reservation_id)
            .or_default()
            .push(occurrence);
    }

    let mut result = Vec::with_capacity(reservations.len());

    for mut reservation in reservations {
        // Strip admin-only fields if requestor is not an admin
        if !is_admin {
            reservation.user_email = None;
            reservation.admin_notes = None;
            // Owners (the "my reservations" listing) may see their own contact details
            if target_user_id != Some(reservation.user_id) {
                reservation.message_to_admins = None;
                reservation.contact_person = None;
                reservation.contact_email = None;
                reservation.contact_phone = None;
            }
        }

        let occurrences = occurrences_by_reservation
            .remove(&reservation.id)
            .unwrap_or_default();

        result.push(ReservationWithOccurrences {
            reservation,
            occurrences,
        });
    }

    Ok(result)
}

/// Which of `ids` have an occurrence ending after `after` (a request still ahead in time)
pub async fn ids_with_occurrences_after(
    pool: &PgPool,
    ids: &[Uuid],
    after: DateTime<Utc>,
) -> Result<std::collections::HashSet<Uuid>, AppError> {
    if ids.is_empty() {
        return Ok(Default::default());
    }
    let rows = sqlx::query_scalar!(
        "SELECT DISTINCT reservation_id FROM occurrences WHERE reservation_id = ANY($1) AND end_time > $2",
        ids,
        after
    )
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().collect())
}

pub async fn find_by_id(
    pool: &PgPool,
    id: Uuid,
    is_admin: bool,
) -> Result<ReservationWithOccurrences, AppError> {
    let mut reservation = sqlx::query_as!(
        Reservation,
        r#"
        SELECT 
            r.id, 
            r.user_id,
            u.name AS "user_name?",
            u.email AS "user_email?",
            r.title, 
            r.description_rich AS description,
            r.message_to_admins,
            r.admin_notes,
            r.contact_person, 
            r.contact_email, 
            r.contact_phone,
            r.rrule, 
            r.status AS "status: ReservationStatus",
            r.source,
            r.contract_id, 
            r.contract_printed_at,
            r.cancelled_at,
            r.cancelled_by,
            r.cancel_reason,
            r.round_id,
            rr.name AS "round_name?",
            r.round_priority,
            r.created_at, 
            r.updated_at
        FROM reservations r
        LEFT JOIN users u ON u.id = r.user_id
        LEFT JOIN reservation_rounds rr ON rr.id = r.round_id
        WHERE r.id = $1 AND r.deleted_at IS NULL
        "#,
        id
    )
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::NotFound)?;

    if !is_admin {
        reservation.user_email = None;
        reservation.admin_notes = None;
        reservation.message_to_admins = None;
        reservation.contact_person = None;
        reservation.contact_email = None;
        reservation.contact_phone = None;
    }

    let occurrences = fetch_occurrences_for_reservation(pool, reservation.id).await?;

    Ok(ReservationWithOccurrences {
        reservation,
        occurrences,
    })
}

pub async fn create(
    pool: &PgPool,
    user_id: Uuid,
    dto: CreateReservationPayload,
    enforce_blocks: bool,
) -> Result<ReservationWithOccurrences, AppError> {
    let mut tx = pool.begin().await?;

    if enforce_blocks {
        validate_block_only_occurrences(
            &mut tx,
            None,
            dto.rrule.as_deref(),
            &dto.occurrences,
            dto.round_id,
        )
        .await?;
    }

    // Applications in a round get a priority and are validated against the round's rules
    let round_priority = match dto.round_id {
        Some(round_id) => Some(
            crate::domains::rounds::db::prepare_application(
                &mut tx,
                round_id,
                user_id,
                !enforce_blocks,
                &dto.occurrences,
            )
            .await?,
        ),
        None => None,
    };

    let initial_status = dto.status.unwrap_or(ReservationStatus::Pending);

    let reservation_id = sqlx::query_scalar!(
        r#"
        INSERT INTO reservations (
            user_id, title, description_rich, admin_notes, 
            contact_person, contact_email, contact_phone, 
            rrule, status, contract_id, message_to_admins, round_id, round_priority
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, NULLIF(btrim($11), ''), $12, $13)
        RETURNING id
        "#,
        user_id,
        dto.title,
        dto.description
            .filter(|doc| !doc.is_empty())
            .map(rich_text::to_json),
        dto.admin_notes,
        dto.contact_person,
        dto.contact_email,
        dto.contact_phone,
        dto.rrule,
        initial_status as ReservationStatus,
        dto.contract_id,
        dto.message_to_admins,
        dto.round_id,
        round_priority
    )
    .fetch_one(&mut *tx)
    .await?;

    let (resource_ids, starts, ends) = occurrence_columns(&dto.occurrences);
    insert_occurrences(&mut tx, reservation_id, &resource_ids, &starts, &ends).await?;

    tx.commit().await?;

    find_by_id(pool, reservation_id, true).await
}

pub async fn update(
    pool: &PgPool,
    id: Uuid,
    dto: UpdateReservationPayload,
    enforce_blocks: bool,
) -> Result<ReservationWithOccurrences, AppError> {
    let mut tx = pool.begin().await?;
    update_in_tx(&mut tx, id, dto, enforce_blocks).await?;
    tx.commit().await?;

    find_by_id(pool, id, true).await
}

/// [`update`] inside the caller's transaction
pub async fn update_in_tx(
    conn: &mut sqlx::PgConnection,
    id: Uuid,
    dto: UpdateReservationPayload,
    enforce_blocks: bool,
) -> Result<(), AppError> {
    if enforce_blocks && let Some(new_occurrences) = &dto.occurrences {
        validate_block_only_occurrences(
            &mut *conn,
            Some(id),
            dto.rrule.as_deref(),
            new_occurrences,
            None,
        )
        .await?;
    }

    let result = sqlx::query!(
        r#"
        UPDATE reservations
        SET 
            title = COALESCE($1, title),
            -- An empty document clears the description, null keeps it
            description_rich = CASE
                WHEN $2::jsonb IS NULL THEN description_rich
                WHEN $2::jsonb = '{}'::jsonb THEN NULL
                ELSE $2::jsonb
            END,
            message_to_admins = CASE
                WHEN $13::text IS NULL THEN message_to_admins
                ELSE NULLIF(btrim($13), '')
            END,
            -- Null keeps the value, an empty string clears it
            admin_notes = CASE WHEN $3::text IS NULL THEN admin_notes WHEN btrim($3) = '' THEN NULL ELSE $3 END,
            contact_person = CASE WHEN $4::text IS NULL THEN contact_person WHEN btrim($4) = '' THEN NULL ELSE $4 END,
            contact_email = CASE WHEN $5::text IS NULL THEN contact_email WHEN btrim($5) = '' THEN NULL ELSE $5 END,
            contact_phone = CASE WHEN $6::text IS NULL THEN contact_phone WHEN btrim($6) = '' THEN NULL ELSE $6 END,
            -- Occurrences are replaced together with their rule, so a missing rule clears it
            rrule = CASE WHEN $12 THEN $7 ELSE COALESCE($7, rrule) END,
            status = COALESCE($8, status),
            cancelled_at = CASE WHEN $8 IS NOT NULL AND $8 <> 'cancelled'::reservation_status THEN NULL ELSE cancelled_at END,
            cancelled_by = CASE WHEN $8 IS NOT NULL AND $8 <> 'cancelled'::reservation_status THEN NULL ELSE cancelled_by END,
            cancel_reason = CASE WHEN $8 IS NOT NULL AND $8 <> 'cancelled'::reservation_status THEN NULL ELSE cancel_reason END,
            contract_id = COALESCE($9, contract_id),
            contract_printed_at = CASE 
                WHEN $10 = TRUE THEN NOW() 
                WHEN $10 = FALSE THEN NULL
                ELSE contract_printed_at 
            END,
            updated_at = NOW()
        WHERE id = $11 AND deleted_at IS NULL
        "#,
        dto.title,
        dto.description.map(rich_text::to_json),
        dto.admin_notes,
        dto.contact_person,
        dto.contact_email,
        dto.contact_phone,
        dto.rrule,
        dto.status as Option<ReservationStatus>,
        dto.contract_id,
        dto.mark_printed,
        id,
        dto.occurrences.is_some(),
        dto.message_to_admins
    )
    .execute(&mut *conn)
    .await?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }

    if let Some(new_occurrences) = dto.occurrences {
        sqlx::query!(r#"DELETE FROM occurrences WHERE reservation_id = $1"#, id)
            .execute(&mut *conn)
            .await?;

        let (resource_ids, starts, ends) = occurrence_columns(&new_occurrences);
        insert_occurrences(conn, id, &resource_ids, &starts, &ends).await?;
    }

    Ok(())
}

/// Moves the given occurrences of a reservation into a new reservation that has no rule, and
/// sets the rule of the original. The new reservation is a copy of the original in every other
/// way. Returns the new reservation.
pub async fn split(
    pool: &PgPool,
    id: Uuid,
    occurrence_ids: Vec<Uuid>,
    rrule: Option<String>,
) -> Result<ReservationWithOccurrences, AppError> {
    let mut tx = pool.begin().await?;
    let new_id = split_in_tx(&mut tx, id, occurrence_ids, rrule).await?;
    tx.commit().await?;

    find_by_id(pool, new_id, true).await
}

/// [`split`] inside the caller's transaction. Returns the new reservation's id.
///
/// Every row at a moved time must move: a booking on several resources has one row per resource
/// at each time, and reminders and feedback are kept per (reservation, start time), so they
/// follow the moved time to the new reservation.
pub async fn split_in_tx(
    conn: &mut sqlx::PgConnection,
    id: Uuid,
    occurrence_ids: Vec<Uuid>,
    rrule: Option<String>,
) -> Result<Uuid, AppError> {
    let mut occurrence_ids = occurrence_ids;
    occurrence_ids.sort();
    occurrence_ids.dedup();

    // The copy keeps its creation time (lead-time statistics), its place in a round and the
    // printed state of its contract
    let new_id = sqlx::query_scalar!(
        r#"
        INSERT INTO reservations (
            user_id, title, description, description_rich, message_to_admins, admin_notes,
            contact_person, contact_email, contact_phone,
            rrule, status, contract_id, contract_printed_at,
            cancelled_at, cancelled_by, cancel_reason,
            round_id, round_priority, created_at
        )
        SELECT
            user_id, title, description, description_rich, message_to_admins, admin_notes,
            contact_person, contact_email, contact_phone,
            NULL, status, contract_id, contract_printed_at,
            cancelled_at, cancelled_by, cancel_reason,
            round_id, round_priority, created_at
        FROM reservations
        WHERE id = $1 AND deleted_at IS NULL
        RETURNING id
        "#,
        id
    )
    .fetch_optional(&mut *conn)
    .await?
    .ok_or(AppError::NotFound)?;

    let moved_starts = sqlx::query_scalar!(
        r#"
        UPDATE occurrences
        SET reservation_id = $1
        WHERE reservation_id = $2 AND id = ANY($3)
        RETURNING start_time
        "#,
        new_id,
        id,
        &occurrence_ids
    )
    .fetch_all(&mut *conn)
    .await?;

    if moved_starts.len() != occurrence_ids.len() {
        return Err(AppError::BadRequest(
            "Occurrence does not belong to this reservation".to_string(),
        ));
    }

    let remaining = sqlx::query!(
        r#"
        SELECT
            COUNT(*) AS "count!",
            COUNT(*) FILTER (WHERE start_time = ANY($2)) AS "at_moved_times!"
        FROM occurrences
        WHERE reservation_id = $1
        "#,
        id,
        &moved_starts
    )
    .fetch_one(&mut *conn)
    .await?;

    if remaining.count == 0 {
        return Err(AppError::BadRequest(
            "Cannot split off every occurrence of a reservation".to_string(),
        ));
    }
    if remaining.at_moved_times > 0 {
        return Err(AppError::BadRequest(
            "Split off every resource of a time, not only some of them".to_string(),
        ));
    }

    sqlx::query!(
        r#"UPDATE reservation_reminders SET reservation_id = $1 WHERE reservation_id = $2 AND start_time = ANY($3)"#,
        new_id,
        id,
        &moved_starts
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!(
        r#"UPDATE reservation_feedback SET reservation_id = $1 WHERE reservation_id = $2 AND start_time = ANY($3)"#,
        new_id,
        id,
        &moved_starts
    )
    .execute(&mut *conn)
    .await?;
    // A saved allocation draft that grants the series grants the split-off time too
    sqlx::query!(
        r#"
        INSERT INTO reservation_round_allocations (round_id, reservation_id)
        SELECT round_id, $1 FROM reservation_round_allocations WHERE reservation_id = $2
        "#,
        new_id,
        id
    )
    .execute(&mut *conn)
    .await?;

    sqlx::query!(
        r#"UPDATE reservations SET rrule = $2, updated_at = NOW() WHERE id = $1"#,
        id,
        rrule
    )
    .execute(&mut *conn)
    .await?;

    Ok(new_id)
}

/// Marks a reservation as cancelled and records who did it and why.
/// Returns `Conflict` if it is already cancelled.
pub async fn cancel(
    pool: &PgPool,
    id: Uuid,
    cancelled_by: Uuid,
    reason: Option<String>,
) -> Result<ReservationWithOccurrences, AppError> {
    let mut conn = pool.acquire().await?;
    cancel_in_tx(&mut conn, id, Some(cancelled_by), reason).await?;
    drop(conn);

    find_by_id(pool, id, true).await
}

/// [`cancel`] inside the caller's transaction. `cancelled_by` is `None` when the system
/// cancels (an inactive account being anonymized).
pub async fn cancel_in_tx(
    conn: &mut sqlx::PgConnection,
    id: Uuid,
    cancelled_by: Option<Uuid>,
    reason: Option<String>,
) -> Result<(), AppError> {
    let reason = reason
        .map(|r| r.trim().to_string())
        .filter(|r| !r.is_empty());

    let result = sqlx::query!(
        r#"
        UPDATE reservations
        SET status = 'cancelled',
            cancelled_at = NOW(),
            cancelled_by = $2,
            cancel_reason = $3,
            updated_at = NOW()
        WHERE id = $1 AND deleted_at IS NULL AND status <> 'cancelled'
        "#,
        id,
        cancelled_by,
        reason
    )
    .execute(&mut *conn)
    .await?;

    if result.rows_affected() == 0 {
        return Err(AppError::Conflict("Varaus on jo peruttu.".to_string()));
    }

    Ok(())
}

pub async fn soft_delete(pool: &PgPool, id: Uuid) -> Result<(), AppError> {
    let result = sqlx::query!(
        r#"
        UPDATE reservations
        SET deleted_at = NOW()
        WHERE id = $1 AND deleted_at IS NULL
        "#,
        id
    )
    .execute(pool)
    .await?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }

    Ok(())
}

async fn fetch_occurrences_for_reservation(
    pool: &PgPool,
    reservation_id: Uuid,
) -> Result<Vec<Occurrence>, AppError> {
    let occurrences = sqlx::query_as!(
        Occurrence,
        r#"
        SELECT id, reservation_id, resource_id, start_time, end_time, created_at
        FROM occurrences
        WHERE reservation_id = $1
        ORDER BY start_time ASC
        "#,
        reservation_id
    )
    .fetch_all(pool)
    .await?;

    Ok(occurrences)
}

pub async fn check_conflicts(
    pool: &PgPool,
    proposed_occurrences: &[CreateOccurrencePayload],
    exclude_reservation_id: Option<Uuid>,
    include_pending: bool,
) -> Result<Vec<Occurrence>, AppError> {
    if proposed_occurrences.is_empty() {
        return Ok(Vec::new());
    }
    let (resource_ids, starts, ends) = occurrence_columns(proposed_occurrences);

    // One row per (proposed, existing) overlap, in the order of the proposed occurrences
    let conflicts = sqlx::query_as!(
        Occurrence,
        r#"
        SELECT
            o.id AS "id!",
            o.reservation_id AS "reservation_id!",
            o.resource_id AS "resource_id!",
            o.start_time AS "start_time!",
            o.end_time AS "end_time!",
            o.created_at AS "created_at!"
        FROM UNNEST($1::uuid[], $2::timestamptz[], $3::timestamptz[])
            WITH ORDINALITY AS p(resource_id, start_time, end_time, idx)
        JOIN occurrences o
          ON o.resource_id = p.resource_id
         AND o.start_time < p.end_time
         AND o.end_time > p.start_time
        JOIN reservations r ON r.id = o.reservation_id
        WHERE r.deleted_at IS NULL
          AND (r.status = 'confirmed' OR ($5 AND r.status = 'pending'))
          AND ($4::uuid IS NULL OR r.id <> $4)
        ORDER BY p.idx, o.start_time, o.id
        "#,
        &resource_ids,
        &starts,
        &ends,
        exclude_reservation_id,
        include_pending
    )
    .fetch_all(pool)
    .await?;

    Ok(conflicts)
}

/// Inserts all occurrences of a reservation in one statement (parallel arrays, same length)
pub(crate) async fn insert_occurrences(
    conn: &mut sqlx::PgConnection,
    reservation_id: Uuid,
    resource_ids: &[Uuid],
    starts: &[DateTime<Utc>],
    ends: &[DateTime<Utc>],
) -> Result<(), AppError> {
    if resource_ids.is_empty() {
        return Ok(());
    }
    sqlx::query!(
        r#"
        INSERT INTO occurrences (reservation_id, resource_id, start_time, end_time)
        SELECT $1, p.resource_id, p.start_time, p.end_time
        FROM UNNEST($2::uuid[], $3::timestamptz[], $4::timestamptz[])
            WITH ORDINALITY AS p(resource_id, start_time, end_time, idx)
        ORDER BY p.idx
        "#,
        reservation_id,
        resource_ids,
        starts,
        ends
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Splits occurrences into parallel arrays for `UNNEST($1::uuid[], $2::timestamptz[], $3::timestamptz[])`
pub(crate) fn occurrence_columns(
    occurrences: &[CreateOccurrencePayload],
) -> (Vec<Uuid>, Vec<DateTime<Utc>>, Vec<DateTime<Utc>>) {
    let mut resource_ids = Vec::with_capacity(occurrences.len());
    let mut starts = Vec::with_capacity(occurrences.len());
    let mut ends = Vec::with_capacity(occurrences.len());
    for occ in occurrences {
        resource_ids.push(occ.resource_id);
        starts.push(occ.start_time);
        ends.push(occ.end_time);
    }
    (resource_ids, starts, ends)
}

pub async fn validate_occurrence_restrictions(
    pool: &PgPool,
    user_id: Uuid,
    is_admin: bool,
    occurrences: &[CreateOccurrencePayload],
) -> Result<(), AppError> {
    if is_admin || occurrences.is_empty() {
        return Ok(());
    }

    let user_exists = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM users WHERE id = $1 AND deleted_at IS NULL) AS "e!""#,
        user_id
    )
    .fetch_one(pool)
    .await?;
    if !user_exists {
        return Err(AppError::Unauthorized("Käyttäjää ei löytynyt.".to_string()));
    }

    let (resource_ids, starts, ends) = occurrence_columns(occurrences);

    // The first restriction hit, in the order of the proposed occurrences
    let violation = sqlx::query_scalar!(
        r#"
        SELECT r.title
        FROM UNNEST($1::uuid[], $2::timestamptz[], $3::timestamptz[])
            WITH ORDINALITY AS p(resource_id, start_time, end_time, idx)
        JOIN restriction_occurrences ro
          ON ro.start_time < p.end_time
         AND ro.end_time > p.start_time
         AND (ro.resource_id IS NULL OR ro.resource_id = p.resource_id)
        JOIN restrictions r ON r.id = ro.restriction_id
        WHERE r.deleted_at IS NULL
          AND NOT EXISTS (
              SELECT 1
              FROM restriction_exemptions re
              JOIN user_groups ug ON ug.group_id = re.group_id
              WHERE re.restriction_id = r.id AND ug.user_id = $4
          )
        ORDER BY p.idx, ro.start_time, r.id
        LIMIT 1
        "#,
        &resource_ids,
        &starts,
        &ends,
        user_id
    )
    .fetch_optional(pool)
    .await?;

    if let Some(title) = violation {
        return Err(AppError::Forbidden(format!(
            "Varaus osuu rajoitetulle ajanjaksolle: '{title}'"
        )));
    }

    Ok(())
}

/// Enforces `reservation_restricted` resources: non-admins may only reserve them when their
/// group is listed in `resource_groups`. Resources in `existing_resource_ids` (already on the
/// reservation being edited) are skipped, so revoking access never blocks edits to existing
/// reservations. Admins bypass this check.
pub async fn validate_resource_group_access(
    pool: &PgPool,
    user_id: Uuid,
    is_admin: bool,
    existing_resource_ids: &[Uuid],
    occurrences: &[CreateOccurrencePayload],
) -> Result<(), AppError> {
    if is_admin || occurrences.is_empty() {
        return Ok(());
    }

    let resource_ids: Vec<Uuid> = occurrences
        .iter()
        .map(|o| o.resource_id)
        .filter(|id| !existing_resource_ids.contains(id))
        .collect();
    if resource_ids.is_empty() {
        return Ok(());
    }

    let denied = sqlx::query_scalar!(
        r#"
        SELECT r.name
        FROM resources r
        JOIN users u ON u.id = $1 AND u.deleted_at IS NULL
        WHERE r.id = ANY($2)
          AND r.deleted_at IS NULL
          AND r.reservation_restricted = TRUE
          AND NOT EXISTS (
              SELECT 1 FROM resource_groups rg
              WHERE rg.resource_id = r.id AND rg.group_id IN (SELECT ug.group_id FROM user_groups ug WHERE ug.user_id = u.id)
          )
        ORDER BY r.name
        LIMIT 1
        "#,
        user_id,
        &resource_ids
    )
    .fetch_optional(pool)
    .await?;

    if let Some(name) = denied {
        return Err(AppError::Forbidden(format!(
            "Ryhmälläsi ei ole oikeutta varata resurssia '{name}'."
        )));
    }

    Ok(())
}

/// Rejects non-admins reserving non-public resources they cannot see (not in the resource's
/// visibility groups nor its reserving groups). Resources in `existing_resource_ids` are
/// skipped, as in `validate_resource_group_access`. Admins bypass this check.
pub async fn validate_resource_visibility(
    pool: &PgPool,
    user_id: Uuid,
    is_admin: bool,
    existing_resource_ids: &[Uuid],
    occurrences: &[CreateOccurrencePayload],
) -> Result<(), AppError> {
    if is_admin || occurrences.is_empty() {
        return Ok(());
    }

    let resource_ids: Vec<Uuid> = occurrences
        .iter()
        .map(|o| o.resource_id)
        .filter(|id| !existing_resource_ids.contains(id))
        .collect();
    if resource_ids.is_empty() {
        return Ok(());
    }

    let hidden = sqlx::query_scalar!(
        r#"
        SELECT r.id
        FROM resources r
        JOIN users u ON u.id = $1 AND u.deleted_at IS NULL
        WHERE r.id = ANY($2)
          AND r.deleted_at IS NULL
          AND r.is_public = FALSE
          AND NOT EXISTS (
              SELECT 1 FROM resource_visibility_groups vg
              WHERE vg.resource_id = r.id AND vg.group_id IN (SELECT ug.group_id FROM user_groups ug WHERE ug.user_id = u.id)
          )
          AND NOT (r.reservation_restricted AND EXISTS (
              SELECT 1 FROM resource_groups rg
              WHERE rg.resource_id = r.id AND rg.group_id IN (SELECT ug.group_id FROM user_groups ug WHERE ug.user_id = u.id)
          ))
        LIMIT 1
        "#,
        user_id,
        &resource_ids
    )
    .fetch_optional(pool)
    .await?;

    if hidden.is_some() {
        return Err(AppError::NotFound);
    }

    Ok(())
}

/// Whether a non-admin user's reservation of `resource_ids` may be confirmed immediately:
/// every resource must be `auto_confirm`, and where it lists auto-confirm groups the user's
/// group must be one of them. An empty resource list never auto-confirms.
pub async fn should_auto_confirm(
    pool: &PgPool,
    user_id: Uuid,
    resource_ids: &[Uuid],
) -> Result<bool, AppError> {
    if resource_ids.is_empty() {
        return Ok(false);
    }

    let blocking = sqlx::query_scalar!(
        r#"
        SELECT COUNT(*) AS "count!"
        FROM resources r
        LEFT JOIN users u ON u.id = $1 AND u.deleted_at IS NULL
        WHERE r.id = ANY($2)
          AND (
              r.deleted_at IS NOT NULL
              OR r.auto_confirm = FALSE
              OR (
                  EXISTS (SELECT 1 FROM resource_auto_confirm_groups ag WHERE ag.resource_id = r.id)
                  AND NOT EXISTS (
                      SELECT 1 FROM resource_auto_confirm_groups ag
                      WHERE ag.resource_id = r.id AND ag.group_id IN (SELECT ug.group_id FROM user_groups ug WHERE ug.user_id = u.id)
                  )
              )
          )
        "#,
        user_id,
        resource_ids
    )
    .fetch_one(pool)
    .await?;

    Ok(blocking == 0)
}

/// Checks each occurrence against its resource's minimum and maximum duration, then, with
/// `apply_window`, against its booking window. Admins bypass both. Resources are loaded in
/// one query.
pub async fn validate_resource_limits(
    pool: &PgPool,
    is_admin: bool,
    apply_window: bool,
    occurrences: &[CreateOccurrencePayload],
) -> Result<(), AppError> {
    if is_admin || occurrences.is_empty() {
        return Ok(());
    }

    let resource_ids: Vec<Uuid> = occurrences.iter().map(|o| o.resource_id).collect();
    let limits: HashMap<Uuid, _> = sqlx::query!(
        r#"
        SELECT id, name, min_duration_minutes, max_duration_minutes
        FROM resources
        WHERE id = ANY($1) AND deleted_at IS NULL
        "#,
        &resource_ids
    )
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|row| (row.id, row))
    .collect();

    // Durations first for every occurrence, then the date boundary
    for occ in occurrences {
        let Some(res) = limits.get(&occ.resource_id) else {
            continue;
        };
        let minutes = (occ.end_time - occ.start_time).num_minutes();

        if let Some(min) = res.min_duration_minutes
            && minutes < i64::from(min)
        {
            return Err(AppError::BadRequest(format!(
                "Resurssin '{}' varauksen vähimmäiskesto on {}.",
                res.name,
                format_duration(min)
            )));
        }
        if let Some(max) = res.max_duration_minutes
            && minutes > i64::from(max)
        {
            return Err(AppError::BadRequest(format!(
                "Resurssin '{}' varauksen enimmäiskesto on {}.",
                res.name,
                format_duration(max)
            )));
        }
    }

    if apply_window {
        let names: HashMap<Uuid, String> = limits
            .iter()
            .map(|(id, row)| (*id, row.name.clone()))
            .collect();
        validate_booking_windows(pool, occurrences, &names).await?;
    }

    Ok(())
}

/// Every occurrence must start inside its resource's booking window (see `settings::window`)
async fn validate_booking_windows(
    pool: &PgPool,
    occurrences: &[CreateOccurrencePayload],
    names: &HashMap<Uuid, String>,
) -> Result<(), AppError> {
    use crate::domains::settings::{db as settings_db, window};
    use chrono_tz::Europe::Helsinki;

    let ids: Vec<Uuid> = names.keys().copied().collect();
    let rules = settings_db::resolved_windows(pool, &ids).await?;
    let now = chrono::Utc::now();
    for occ in occurrences {
        let (Some(rule), Some(name)) = (rules.get(&occ.resource_id), names.get(&occ.resource_id))
        else {
            continue;
        };
        let state = window::state(*rule, now);
        let Some(before) = state.reservable_before else {
            continue;
        };
        if occ.start_time >= before {
            // The last reservable day, in Helsinki time
            let last_day = (before - chrono::Duration::seconds(1)).with_timezone(&Helsinki);
            let mut msg = format!(
                "Resurssia '{}' voi tällä hetkellä varata vain {} asti.",
                name,
                last_day.format("%-d.%-m.%Y")
            );
            if let Some(opens) = state.next_opens_at {
                let opens = opens.with_timezone(&Helsinki);
                msg.push_str(&format!(
                    " Seuraavat ajat avautuvat {} klo {}.",
                    opens.format("%-d.%-m.%Y"),
                    opens.format("%-H.%M")
                ));
            }
            return Err(AppError::BadRequest(msg));
        }
    }
    Ok(())
}

/// Formats minutes as e.g. "1 h 30 min" for error messages
fn format_duration(minutes: i32) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// Enforces `blocks_only` resources: every occurrence on such a resource must match a
/// reservable block exactly (resource, start and end) and must not overlap another
/// confirmed or pending reservation. Callers skip this for admins.
///
/// Runs inside the caller's transaction and locks the affected resource rows, so two
/// concurrent requests cannot both book the same block.
pub async fn validate_block_only_occurrences(
    conn: &mut sqlx::PgConnection,
    exclude_reservation_id: Option<Uuid>,
    rrule: Option<&str>,
    occurrences: &[CreateOccurrencePayload],
    round_id: Option<Uuid>,
) -> Result<(), AppError> {
    if occurrences.is_empty() {
        return Ok(());
    }

    let resource_ids: Vec<Uuid> = occurrences.iter().map(|o| o.resource_id).collect();
    let blocks_only_ids = sqlx::query_scalar!(
        r#"
        SELECT id FROM resources
        WHERE id = ANY($1) AND blocks_only = TRUE AND deleted_at IS NULL
        ORDER BY id
        FOR UPDATE
        "#,
        &resource_ids
    )
    .fetch_all(&mut *conn)
    .await?;

    if blocks_only_ids.is_empty() {
        return Ok(());
    }

    // A resource under an unfinished round can only be applied for through that round
    if round_id.is_none() {
        let on_blocks_only: Vec<CreateOccurrencePayload> = occurrences
            .iter()
            .filter(|o| blocks_only_ids.contains(&o.resource_id))
            .cloned()
            .collect();
        crate::domains::rounds::db::ensure_not_under_round(&mut *conn, &on_blocks_only).await?;
    }

    if rrule.is_some() {
        return Err(AppError::Forbidden(
            "Toistuvia varauksia ei voi tehdä resurssille, jonka voi varata vain varausjaksoissa."
                .to_string(),
        ));
    }

    for resource_id in &blocks_only_ids {
        if occurrences
            .iter()
            .filter(|o| o.resource_id == *resource_id)
            .count()
            > 1
        {
            return Err(AppError::BadRequest(
                "Resurssille voi valita vain yhden varausjakson kerrallaan.".to_string(),
            ));
        }
    }

    for occ in occurrences
        .iter()
        .filter(|o| blocks_only_ids.contains(&o.resource_id))
    {
        let in_block = sqlx::query_scalar!(
            r#"
            SELECT EXISTS (
                SELECT 1
                FROM reservable_block_occurrences bo
                JOIN reservable_blocks b ON b.id = bo.block_id
                WHERE b.deleted_at IS NULL
                  AND bo.resource_id = $1
                  AND bo.start_time = $2
                  AND bo.end_time = $3
            ) AS "exists!"
            "#,
            occ.resource_id,
            occ.start_time,
            occ.end_time
        )
        .fetch_one(&mut *conn)
        .await?;

        if !in_block {
            return Err(AppError::Forbidden(
                "Resurssin voi varata vain määritellyissä varausjaksoissa.".to_string(),
            ));
        }

        let taken = sqlx::query_scalar!(
            r#"
            SELECT EXISTS (
                SELECT 1
                FROM occurrences o
                JOIN reservations r ON r.id = o.reservation_id
                WHERE o.resource_id = $1
                  AND r.deleted_at IS NULL
                  AND r.status IN ('confirmed', 'pending')
                  AND ($4::uuid IS NULL OR r.id <> $4)
                  -- Several applications for one slot are fine within the same round
                  AND NOT ($5::uuid IS NOT NULL AND r.round_id = $5 AND r.status = 'pending')
                  AND o.start_time < $3
                  AND o.end_time > $2
            ) AS "exists!"
            "#,
            occ.resource_id,
            occ.start_time,
            occ.end_time,
            exclude_reservation_id,
            round_id
        )
        .fetch_one(&mut *conn)
        .await?;

        if taken {
            return Err(AppError::Conflict("Varausjakso on jo varattu.".to_string()));
        }
    }

    Ok(())
}

pub async fn batch_import(
    pool: &PgPool,
    fallback_admin_id: Uuid,
    items: Vec<PortableReservationImport>,
) -> Result<BatchImportReport, AppError> {
    let mut tx = pool.begin().await?;

    // 1. Pre-fetch resource map (name -> UUID)
    let resources = sqlx::query!(r#"SELECT id, name FROM resources WHERE deleted_at IS NULL"#)
        .fetch_all(&mut *tx)
        .await?;

    let resource_map: HashMap<String, Uuid> = resources
        .into_iter()
        .map(|r| (r.name.to_lowercase(), r.id))
        .collect();

    // 2. Pre-fetch user map (email -> UUID)
    let users = sqlx::query!(r#"SELECT id, email FROM users WHERE deleted_at IS NULL"#)
        .fetch_all(&mut *tx)
        .await?;

    let user_map: HashMap<String, Uuid> = users
        .into_iter()
        .map(|u| (u.email.to_lowercase(), u.id))
        .collect();

    let mut created_ids = Vec::with_capacity(items.len());

    for (idx, item) in items.into_iter().enumerate() {
        let line = idx + 1;

        // Resolve user ID via email or default to current admin
        let user_id = match item.user_email.as_ref() {
            Some(email) => *user_map
                .get(&email.to_lowercase())
                .unwrap_or(&fallback_admin_id),
            None => fallback_admin_id,
        };

        let status = item.status.unwrap_or(ReservationStatus::Confirmed);

        // Create reservation
        let res_id = sqlx::query_scalar!(
            r#"
            INSERT INTO reservations (
                user_id, title, description_rich, admin_notes,
                contact_person, contact_email, contact_phone,
                rrule, status, message_to_admins
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, NULLIF(btrim($10), ''))
            RETURNING id
            "#,
            user_id,
            item.title,
            item.description.and_then(PortableDescription::into_json),
            item.admin_notes,
            item.contact_person,
            item.contact_email,
            item.contact_phone,
            item.rrule,
            status as ReservationStatus,
            item.message_to_admins
        )
        .fetch_one(&mut *tx)
        .await?;

        // Insert occurrences
        let mut resource_ids = Vec::with_capacity(item.occurrences.len());
        let mut starts = Vec::with_capacity(item.occurrences.len());
        let mut ends = Vec::with_capacity(item.occurrences.len());
        for occ in item.occurrences {
            let resource_id = resource_map
                .get(&occ.resource_name.to_lowercase())
                .ok_or_else(|| {
                    AppError::BadRequest(format!(
                        "Rivi {line}: Resurssia '{}' ei löytynyt järjestelmästä.",
                        occ.resource_name
                    ))
                })?;
            resource_ids.push(*resource_id);
            starts.push(occ.start_time);
            ends.push(occ.end_time);
        }
        insert_occurrences(&mut tx, res_id, &resource_ids, &starts, &ends).await?;

        created_ids.push(res_id);
    }

    tx.commit().await?;

    Ok(BatchImportReport {
        imported_count: created_ids.len(),
        reservation_ids: created_ids,
    })
}
