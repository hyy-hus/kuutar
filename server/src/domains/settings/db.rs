use std::collections::HashMap;

use sqlx::PgPool;
use sqlx::types::Json;
use uuid::Uuid;

use super::{
    models::{ProfileSettings, WindowRule},
    window,
};
use crate::errors::AppError;

/// The system-wide default booking window
pub async fn default_window(pool: &PgPool) -> Result<WindowRule, AppError> {
    let rule = sqlx::query_scalar!(
        r#"
        SELECT jsonb_strip_nulls(jsonb_build_object(
            'type', booking_window_type,
            'days', booking_window_days,
            'months', booking_window_months,
            'open_day', booking_window_open_day,
            'open_time', booking_window_open_time,
            'date', booking_window_until
        )) AS "rule!: Json<WindowRule>"
        FROM booking_settings
        "#
    )
    .fetch_one(pool)
    .await?;
    Ok(rule.0)
}

pub async fn save_default_window(pool: &PgPool, rule: WindowRule) -> Result<(), AppError> {
    rule.validate(false)?;
    let c = rule.to_columns();
    sqlx::query!(
        r#"
        UPDATE booking_settings
        SET booking_window_type = $1, booking_window_days = $2, booking_window_months = $3,
            booking_window_open_day = $4, booking_window_open_time = $5,
            booking_window_until = $6, updated_at = NOW()
        "#,
        c.kind,
        c.days,
        c.months,
        c.open_day,
        c.open_time,
        c.until
    )
    .execute(pool)
    .await?;
    Ok(())
}

/// The window each of `resource_ids` actually follows, with `default` resolved
pub async fn resolved_windows(
    pool: &PgPool,
    resource_ids: &[Uuid],
) -> Result<HashMap<Uuid, WindowRule>, AppError> {
    let default = default_window(pool).await?;
    let rows = sqlx::query!(
        r#"
        SELECT id, jsonb_strip_nulls(jsonb_build_object(
            'type', booking_window_type,
            'days', booking_window_days,
            'months', booking_window_months,
            'open_day', booking_window_open_day,
            'open_time', booking_window_open_time,
            'date', booking_window_until
        )) AS "rule!: Json<WindowRule>"
        FROM resources
        WHERE id = ANY($1)
        "#,
        resource_ids
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| (row.id, window::resolve(row.rule.0, default)))
        .collect())
}

/// Whether reminder emails are on system-wide
pub async fn reminders_enabled(pool: &PgPool) -> Result<bool, AppError> {
    let enabled = sqlx::query_scalar!("SELECT reminders_enabled FROM booking_settings")
        .fetch_one(pool)
        .await?;
    Ok(enabled)
}

pub async fn save_reminders_enabled(pool: &PgPool, enabled: bool) -> Result<(), AppError> {
    sqlx::query!(
        "UPDATE booking_settings SET reminders_enabled = $1, updated_at = NOW()",
        enabled
    )
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn profile_settings(pool: &PgPool) -> Result<ProfileSettings, AppError> {
    let review_interval_days =
        sqlx::query_scalar!("SELECT review_interval_days FROM profile_settings")
            .fetch_one(pool)
            .await?;
    Ok(ProfileSettings {
        review_interval_days,
    })
}

pub async fn save_profile_settings(
    pool: &PgPool,
    settings: ProfileSettings,
) -> Result<(), AppError> {
    settings.validate()?;
    sqlx::query!(
        "UPDATE profile_settings SET review_interval_days = $1, updated_at = NOW()",
        settings.review_interval_days
    )
    .execute(pool)
    .await?;
    Ok(())
}
