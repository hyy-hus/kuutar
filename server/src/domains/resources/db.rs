use sqlx::PgPool;
use uuid::Uuid;

use sqlx::types::Json;

use super::models::{CreateResource, Resource, UpdateResource};
use crate::{
    domains::moderation::db::{self as moderation_db, Target},
    domains::settings::{
        db as settings_db,
        models::{ReminderSetting, WindowColumns, WindowRule, WindowState},
        window,
    },
    errors::AppError,
    utils::rich_text,
};

/// Fetches resources. Non-admins get public resources, plus non-public ones their group can
/// see (visibility groups) or reserve, and the ones they moderate.
/// `group_ids` are the requesting user's groups, used to compute `can_reserve`.
pub async fn list_all(
    pool: &PgPool,
    is_admin: bool,
    group_ids: &[Uuid],
    user_id: Option<Uuid>,
) -> Result<Vec<Resource>, AppError> {
    let resources = sqlx::query_as!(
        Resource,
        r#"
        SELECT r.id, r.collection_id, r.name, r.description, r.allow_recurring, r.blocks_only, r.is_public,
               jsonb_strip_nulls(jsonb_build_object(
                   'type', r.booking_window_type, 'days', r.booking_window_days, 'months', r.booking_window_months,
                   'open_day', r.booking_window_open_day, 'open_time', r.booking_window_open_time,
                   'date', r.booking_window_until
               )) AS "booking_window!: Json<WindowRule>",
               NULL::jsonb AS "booking_window_state: Json<WindowState>",
               r.reminders AS "reminders: ReminderSetting",
               r.reservation_restricted, r.auto_confirm, r.default_duration_minutes, r.min_duration_minutes, r.max_duration_minutes, r.color, c.icon AS collection_icon,
               CASE WHEN $1 THEN r.outlook_email END AS outlook_email,
               COALESCE(ARRAY(SELECT vg.group_id FROM resource_visibility_groups vg WHERE vg.resource_id = r.id ORDER BY vg.group_id), '{}') AS "visible_group_ids!",
               COALESCE(ARRAY(SELECT rg.group_id FROM resource_groups rg WHERE rg.resource_id = r.id ORDER BY rg.group_id), '{}') AS "reservable_group_ids!",
               COALESCE(ARRAY(SELECT ag.group_id FROM resource_auto_confirm_groups ag WHERE ag.resource_id = r.id ORDER BY ag.group_id), '{}') AS "auto_confirm_group_ids!",
               ($1 OR NOT r.reservation_restricted OR EXISTS (
                   SELECT 1 FROM resource_groups rg WHERE rg.resource_id = r.id AND rg.group_id = ANY($2)
               )) AS "can_reserve!",
               r.created_at, r.updated_at, r.deleted_at
        FROM resources r
        JOIN collections c ON c.id = r.collection_id
        WHERE r.deleted_at IS NULL
          AND ($1 = TRUE OR r.is_public = TRUE
               OR EXISTS (SELECT 1 FROM resource_visibility_groups vg WHERE vg.resource_id = r.id AND vg.group_id = ANY($2))
               OR (r.reservation_restricted AND EXISTS (
                   SELECT 1 FROM resource_groups rg WHERE rg.resource_id = r.id AND rg.group_id = ANY($2)
               ))
               -- Moderators always see what they moderate
               OR EXISTS (
                   SELECT 1 FROM moderators m
                   WHERE (m.resource_id = r.id OR m.collection_id = r.collection_id)
                     AND (m.user_id = $3 OR m.group_id = ANY($2))
               ))
        ORDER BY r.name ASC
        "#,
        is_admin,
        group_ids,
        user_id
    )
    .fetch_all(pool)
    .await?;

    attach_window_states(pool, resources).await
}

/// Fetches an active resource by ID. Fails with NotFound if the requester cannot see it.
pub async fn find_by_id(
    pool: &PgPool,
    id: Uuid,
    is_admin: bool,
    group_ids: &[Uuid],
    user_id: Option<Uuid>,
) -> Result<Resource, AppError> {
    let resource = sqlx::query_as!(
        Resource,
        r#"
        SELECT r.id, r.collection_id, r.name, r.description, r.allow_recurring, r.blocks_only, r.is_public,
               jsonb_strip_nulls(jsonb_build_object(
                   'type', r.booking_window_type, 'days', r.booking_window_days, 'months', r.booking_window_months,
                   'open_day', r.booking_window_open_day, 'open_time', r.booking_window_open_time,
                   'date', r.booking_window_until
               )) AS "booking_window!: Json<WindowRule>",
               NULL::jsonb AS "booking_window_state: Json<WindowState>",
               r.reminders AS "reminders: ReminderSetting",
               r.reservation_restricted, r.auto_confirm, r.default_duration_minutes, r.min_duration_minutes, r.max_duration_minutes, r.color, c.icon AS collection_icon,
               CASE WHEN $1 THEN r.outlook_email END AS outlook_email,
               COALESCE(ARRAY(SELECT vg.group_id FROM resource_visibility_groups vg WHERE vg.resource_id = r.id ORDER BY vg.group_id), '{}') AS "visible_group_ids!",
               COALESCE(ARRAY(SELECT rg.group_id FROM resource_groups rg WHERE rg.resource_id = r.id ORDER BY rg.group_id), '{}') AS "reservable_group_ids!",
               COALESCE(ARRAY(SELECT ag.group_id FROM resource_auto_confirm_groups ag WHERE ag.resource_id = r.id ORDER BY ag.group_id), '{}') AS "auto_confirm_group_ids!",
               ($1 OR NOT r.reservation_restricted OR EXISTS (
                   SELECT 1 FROM resource_groups rg WHERE rg.resource_id = r.id AND rg.group_id = ANY($2)
               )) AS "can_reserve!",
               r.created_at, r.updated_at, r.deleted_at
        FROM resources r
        JOIN collections c ON c.id = r.collection_id
        WHERE r.id = $3
          AND r.deleted_at IS NULL
          AND ($1 = TRUE OR r.is_public = TRUE
               OR EXISTS (SELECT 1 FROM resource_visibility_groups vg WHERE vg.resource_id = r.id AND vg.group_id = ANY($2))
               OR (r.reservation_restricted AND EXISTS (
                   SELECT 1 FROM resource_groups rg WHERE rg.resource_id = r.id AND rg.group_id = ANY($2)
               ))
               -- Moderators always see what they moderate
               OR EXISTS (
                   SELECT 1 FROM moderators m
                   WHERE (m.resource_id = r.id OR m.collection_id = r.collection_id)
                     AND (m.user_id = $4 OR m.group_id = ANY($2))
               ))
        "#,
        is_admin,
        group_ids,
        id,
        user_id
    )
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::NotFound)?;

    let mut with_state = attach_window_states(pool, vec![resource]).await?;
    Ok(with_state.remove(0))
}

/// Fills in where each resource's booking window stands now, resolving `default`
async fn attach_window_states(
    pool: &PgPool,
    mut resources: Vec<Resource>,
) -> Result<Vec<Resource>, AppError> {
    let default = settings_db::default_window(pool).await?;
    let now = chrono::Utc::now();
    for resource in &mut resources {
        let rule = window::resolve(resource.booking_window.0, default);
        resource.booking_window_state = Some(Json(window::state(rule, now)));
    }
    Ok(resources)
}

async fn replace_auto_confirm_groups(
    tx: &mut sqlx::PgConnection,
    resource_id: Uuid,
    group_ids: &[Uuid],
) -> Result<(), AppError> {
    sqlx::query!(
        "DELETE FROM resource_auto_confirm_groups WHERE resource_id = $1",
        resource_id
    )
    .execute(&mut *tx)
    .await?;

    for group_id in group_ids {
        sqlx::query!(
            "INSERT INTO resource_auto_confirm_groups (resource_id, group_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
            resource_id,
            group_id
        )
        .execute(&mut *tx)
        .await?;
    }

    Ok(())
}

async fn replace_visibility_groups(
    tx: &mut sqlx::PgConnection,
    resource_id: Uuid,
    group_ids: &[Uuid],
) -> Result<(), AppError> {
    sqlx::query!(
        "DELETE FROM resource_visibility_groups WHERE resource_id = $1",
        resource_id
    )
    .execute(&mut *tx)
    .await?;

    for group_id in group_ids {
        sqlx::query!(
            "INSERT INTO resource_visibility_groups (resource_id, group_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
            resource_id,
            group_id
        )
        .execute(&mut *tx)
        .await?;
    }

    Ok(())
}

async fn replace_groups(
    tx: &mut sqlx::PgConnection,
    resource_id: Uuid,
    group_ids: &[Uuid],
) -> Result<(), AppError> {
    sqlx::query!(
        "DELETE FROM resource_groups WHERE resource_id = $1",
        resource_id
    )
    .execute(&mut *tx)
    .await?;

    for group_id in group_ids {
        sqlx::query!(
            "INSERT INTO resource_groups (resource_id, group_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
            resource_id,
            group_id
        )
        .execute(&mut *tx)
        .await?;
    }

    Ok(())
}

pub async fn create(pool: &PgPool, dto: CreateResource) -> Result<Resource, AppError> {
    let rule = dto.booking_window.unwrap_or(WindowRule::Default);
    rule.validate(true)?;
    let window = rule.to_columns();
    let mut tx = pool.begin().await?;

    let id = sqlx::query_scalar!(
        r#"
        INSERT INTO resources (collection_id, name, description, allow_recurring, is_public, blocks_only, reservation_restricted, auto_confirm, default_duration_minutes, min_duration_minutes, max_duration_minutes, color, outlook_email,
                               booking_window_type, booking_window_days, booking_window_months, booking_window_open_day, booking_window_open_time, booking_window_until, reminders)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, NULLIF(LOWER(TRIM($13)), ''), $14, $15, $16, $17, $18, $19, $20)
        RETURNING id
        "#,
        dto.collection_id,
        dto.name,
        dto.description.map(rich_text::to_json),
        dto.allow_recurring,
        dto.is_public,
        dto.blocks_only,
        dto.reservation_restricted,
        dto.auto_confirm,
        dto.default_duration_minutes,
        dto.min_duration_minutes,
        dto.max_duration_minutes,
        dto.color.filter(|c| !c.is_empty()).map(|c| c.to_lowercase()),
        dto.outlook_email,
        window.kind,
        window.days,
        window.months,
        window.open_day,
        window.open_time,
        window.until,
        dto.reminders.unwrap_or_default().as_str()
    )
    .fetch_one(&mut *tx)
    .await?;

    if let Some(group_ids) = &dto.visibility_group_ids {
        replace_visibility_groups(&mut tx, id, group_ids).await?;
    }

    if let Some(group_ids) = &dto.group_ids {
        replace_groups(&mut tx, id, group_ids).await?;
    }

    if let Some(group_ids) = &dto.auto_confirm_group_ids {
        replace_auto_confirm_groups(&mut tx, id, group_ids).await?;
    }

    moderation_db::replace(
        &mut tx,
        Target::Resource(id),
        dto.moderator_user_ids.as_deref(),
        dto.moderator_group_ids.as_deref(),
    )
    .await?;

    if let Some(contract_ids) = dto.contract_ids {
        for contract_id in contract_ids {
            sqlx::query!(
                "INSERT INTO resource_contracts (resource_id, contract_id) VALUES ($1, $2)",
                id,
                contract_id
            )
            .execute(&mut *tx)
            .await?;
        }
    }

    tx.commit().await?;

    find_by_id(pool, id, true, &[], None).await
}

pub async fn update(pool: &PgPool, id: Uuid, dto: UpdateResource) -> Result<Resource, AppError> {
    if let Some(rule) = &dto.booking_window {
        rule.validate(true)?;
    }
    // A new window replaces all its columns; without one they stay as they are
    let window = dto.booking_window.map(WindowRule::to_columns);
    let window_type = window.as_ref().map(|w| w.kind);
    let window_field = |f: fn(&WindowColumns) -> Option<i32>| window.as_ref().and_then(f);

    let mut tx = pool.begin().await?;

    let updated = sqlx::query!(
        r#"
        UPDATE resources
        SET
            name = COALESCE($1, name),
            allow_recurring = COALESCE($2, allow_recurring),
            is_public = COALESCE($3, is_public),
            description = COALESCE($4, description),
            blocks_only = COALESCE($5, blocks_only),
            reservation_restricted = COALESCE($6, reservation_restricted),
            auto_confirm = COALESCE($7, auto_confirm),
            -- 0 clears a duration
            default_duration_minutes = CASE WHEN $8::int IS NULL THEN default_duration_minutes ELSE NULLIF($8, 0) END,
            min_duration_minutes = CASE WHEN $9::int IS NULL THEN min_duration_minutes ELSE NULLIF($9, 0) END,
            max_duration_minutes = CASE WHEN $10::int IS NULL THEN max_duration_minutes ELSE NULLIF($10, 0) END,
            -- An empty string clears the color
            color = CASE WHEN $11::text IS NULL THEN color ELSE NULLIF(LOWER($11), '') END,
            -- An empty string clears the mailbox
            outlook_email = CASE WHEN $12::text IS NULL THEN outlook_email ELSE NULLIF(LOWER(TRIM($12)), '') END,
            -- A new booking window ($14) replaces all its columns
            booking_window_type = COALESCE($14, booking_window_type),
            booking_window_days = CASE WHEN $14::text IS NULL THEN booking_window_days ELSE $15 END,
            booking_window_months = CASE WHEN $14::text IS NULL THEN booking_window_months ELSE $16 END,
            booking_window_open_day = CASE WHEN $14::text IS NULL THEN booking_window_open_day ELSE $17 END,
            booking_window_open_time = CASE WHEN $14::text IS NULL THEN booking_window_open_time ELSE $18 END,
            booking_window_until = CASE WHEN $14::text IS NULL THEN booking_window_until ELSE $19 END,
            reminders = COALESCE($20, reminders),
            updated_at = NOW()
        WHERE id = $13 AND deleted_at IS NULL
        "#,
        dto.name,
        dto.allow_recurring,
        dto.is_public,
        dto.description.map(rich_text::to_json),
        dto.blocks_only,
        dto.reservation_restricted,
        dto.auto_confirm,
        dto.default_duration_minutes,
        dto.min_duration_minutes,
        dto.max_duration_minutes,
        dto.color,
        dto.outlook_email,
        id,
        window_type,
        window_field(|w| w.days),
        window_field(|w| w.months),
        window.as_ref().and_then(|w| w.open_day),
        window.as_ref().and_then(|w| w.open_time),
        window.as_ref().and_then(|w| w.until),
        dto.reminders.map(ReminderSetting::as_str)
    )
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if updated == 0 {
        return Err(AppError::NotFound);
    }

    if let Some(group_ids) = &dto.visibility_group_ids {
        replace_visibility_groups(&mut tx, id, group_ids).await?;
    }

    if let Some(group_ids) = &dto.group_ids {
        replace_groups(&mut tx, id, group_ids).await?;
    }

    if let Some(group_ids) = &dto.auto_confirm_group_ids {
        replace_auto_confirm_groups(&mut tx, id, group_ids).await?;
    }

    moderation_db::replace(
        &mut tx,
        Target::Resource(id),
        dto.moderator_user_ids.as_deref(),
        dto.moderator_group_ids.as_deref(),
    )
    .await?;

    if let Some(contract_ids) = dto.contract_ids {
        sqlx::query!("DELETE FROM resource_contracts WHERE resource_id = $1", id)
            .execute(&mut *tx)
            .await?;

        for contract_id in contract_ids {
            sqlx::query!(
                "INSERT INTO resource_contracts (resource_id, contract_id) VALUES ($1, $2)",
                id,
                contract_id
            )
            .execute(&mut *tx)
            .await?;
        }
    }

    tx.commit().await?;

    find_by_id(pool, id, true, &[], None).await
}

pub async fn soft_delete(pool: &PgPool, id: Uuid) -> Result<(), AppError> {
    let result = sqlx::query!(
        r#"
        UPDATE resources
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
