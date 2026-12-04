//! Database queries for the `collections` domain.

use sqlx::PgPool;
use uuid::Uuid;

use super::models::{Collection, CreateCollection, UpdateCollection};
use crate::domains::moderation::db::{self as moderation_db, Target};
use crate::{errors::AppError, utils::rich_text};

/// Fetches all active collections.
pub async fn list_all(pool: &PgPool) -> Result<Vec<Collection>, AppError> {
    let collections = sqlx::query_as!(
        Collection,
        r#"
        SELECT id, name, description, icon, created_at, updated_at, deleted_at
        FROM collections
        WHERE deleted_at IS NULL
        "#
    )
    .fetch_all(pool)
    .await?;

    Ok(collections)
}

/// Fetches an active collection by ID.
pub async fn find_by_id(pool: &PgPool, id: Uuid) -> Result<Collection, AppError> {
    sqlx::query_as!(
        Collection,
        r#"
        SELECT id, name, description, icon, created_at, updated_at, deleted_at
        FROM collections
        WHERE id = $1 AND deleted_at IS NULL
        "#,
        id
    )
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::NotFound)
}

/// Inserts a new collection.
pub async fn create(pool: &PgPool, dto: CreateCollection) -> Result<Collection, AppError> {
    let mut tx = pool.begin().await?;
    let collection = sqlx::query_as!(
        Collection,
        r#"
        INSERT INTO collections (name, description, icon)
        VALUES ($1, $2, $3)
        RETURNING id, name, description, icon, created_at, updated_at, deleted_at
        "#,
        dto.name,
        dto.description.map(rich_text::to_json),
        dto.icon.filter(|i| !i.is_empty())
    )
    .fetch_one(&mut *tx)
    .await?;

    moderation_db::replace(
        &mut tx,
        Target::Collection(collection.id),
        dto.moderator_user_ids.as_deref(),
        dto.moderator_group_ids.as_deref(),
    )
    .await?;
    tx.commit().await?;

    Ok(collection)
}

/// Performs a partial update on an active collection.
pub async fn update(
    pool: &PgPool,
    id: Uuid,
    dto: UpdateCollection,
) -> Result<Collection, AppError> {
    let mut tx = pool.begin().await?;
    let collection = sqlx::query_as!(
        Collection,
        r#"
        UPDATE collections
        SET
            name = COALESCE($1, name),
            description = COALESCE($2, description),
            icon = CASE WHEN $3::text IS NULL THEN icon ELSE NULLIF($3, '') END
        WHERE id = $4 AND deleted_at IS NULL
        RETURNING id, name, description, icon, created_at, updated_at, deleted_at
        "#,
        dto.name,
        dto.description.map(rich_text::to_json),
        dto.icon,
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(AppError::NotFound)?;

    moderation_db::replace(
        &mut tx,
        Target::Collection(id),
        dto.moderator_user_ids.as_deref(),
        dto.moderator_group_ids.as_deref(),
    )
    .await?;
    tx.commit().await?;

    Ok(collection)
}

/// Soft-deletes a collection by setting its `deleted_at` timestamp.
pub async fn soft_delete(pool: &PgPool, id: Uuid) -> Result<(), AppError> {
    let result = sqlx::query!(
        r#"
        UPDATE collections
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
