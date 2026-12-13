//! The single-row `feedback_settings` table

use sqlx::PgPool;

use super::models::{FeedbackSettings, UpdateFeedbackSettings};
use crate::errors::AppError;

pub async fn get(pool: &PgPool) -> Result<FeedbackSettings, AppError> {
    let settings = sqlx::query_as!(
        FeedbackSettings,
        r#"
        SELECT survey_enabled, survey_started_at, survey_spread_days, survey_cooldown_days,
               reservation_feedback_enabled, reservation_feedback_started_at
        FROM feedback_settings
        "#
    )
    .fetch_one(pool)
    .await?;
    Ok(settings)
}

/// Saves `settings`, keeping what it leaves out. Switching a feature on (from off) starts it
/// from now; switching it off forgets the start.
pub async fn save(pool: &PgPool, settings: &UpdateFeedbackSettings) -> Result<(), AppError> {
    sqlx::query!(
        r#"
        UPDATE feedback_settings SET
            survey_started_at = CASE
                WHEN NOT coalesce($1, survey_enabled) THEN NULL
                WHEN survey_enabled THEN survey_started_at
                ELSE now() END,
            survey_enabled = coalesce($1, survey_enabled),
            survey_spread_days = coalesce($2, survey_spread_days),
            survey_cooldown_days = coalesce($3, survey_cooldown_days),
            reservation_feedback_started_at = CASE
                WHEN NOT coalesce($4, reservation_feedback_enabled) THEN NULL
                WHEN reservation_feedback_enabled THEN reservation_feedback_started_at
                ELSE now() END,
            reservation_feedback_enabled = coalesce($4, reservation_feedback_enabled),
            updated_at = now()
        "#,
        settings.survey_enabled,
        settings.survey_spread_days,
        settings.survey_cooldown_days,
        settings.reservation_feedback_enabled,
    )
    .execute(pool)
    .await?;
    Ok(())
}
