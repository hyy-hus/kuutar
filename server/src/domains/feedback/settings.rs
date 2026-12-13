//! The single-row `feedback_settings` table

use sqlx::PgPool;

use super::models::FeedbackSettings;
use crate::errors::AppError;

pub async fn get(pool: &PgPool) -> Result<FeedbackSettings, AppError> {
    let settings = sqlx::query_as!(
        FeedbackSettings,
        "SELECT survey_percentage, survey_cooldown_days FROM feedback_settings"
    )
    .fetch_one(pool)
    .await?;
    Ok(settings)
}

pub async fn save(pool: &PgPool, settings: &FeedbackSettings) -> Result<(), AppError> {
    sqlx::query!(
        r#"
        UPDATE feedback_settings
        SET survey_percentage = $1, survey_cooldown_days = $2, updated_at = now()
        "#,
        settings.survey_percentage,
        settings.survey_cooldown_days,
    )
    .execute(pool)
    .await?;
    Ok(())
}
