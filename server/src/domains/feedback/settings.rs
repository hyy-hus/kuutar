//! The single-row `feedback_settings` table

use sqlx::PgPool;

use super::models::{FeedbackSettings, UpdateFeedbackSettings};
use crate::errors::AppError;

pub async fn get(pool: &PgPool) -> Result<FeedbackSettings, AppError> {
    let settings = sqlx::query_as!(
        FeedbackSettings,
        r#"
        SELECT survey_enabled, survey_started_at, survey_spread_days, survey_cooldown_days
        FROM feedback_settings
        "#
    )
    .fetch_one(pool)
    .await?;
    Ok(settings)
}

/// Saves `settings`. Switching the survey on (from off) restarts the spread from now;
/// switching it off forgets the start.
pub async fn save(pool: &PgPool, settings: &UpdateFeedbackSettings) -> Result<(), AppError> {
    sqlx::query!(
        r#"
        UPDATE feedback_settings SET
            survey_started_at = CASE
                WHEN NOT $1 THEN NULL
                WHEN survey_enabled THEN survey_started_at
                ELSE now() END,
            survey_enabled = $1,
            survey_spread_days = $2,
            survey_cooldown_days = $3,
            updated_at = now()
        "#,
        settings.survey_enabled,
        settings.survey_spread_days,
        settings.survey_cooldown_days,
    )
    .execute(pool)
    .await?;
    Ok(())
}
