use std::collections::HashSet;

use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::errors::AppError;

/// Resources the user moderates, directly or through their group, one by one or through
/// a collection
pub async fn moderated_resource_ids(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<HashSet<Uuid>, AppError> {
    let ids = sqlx::query_scalar!(
        r#"
        SELECT DISTINCT r.id
        FROM resources r
        JOIN moderators m ON m.resource_id = r.id OR m.collection_id = r.collection_id
        WHERE r.deleted_at IS NULL
          AND (m.user_id = $1
               OR m.group_id IN (SELECT group_id FROM user_groups WHERE user_id = $1))
        "#,
        user_id
    )
    .fetch_all(pool)
    .await?;
    Ok(ids.into_iter().collect())
}

/// What a moderator assignment is for
#[derive(Debug, Clone, Copy)]
pub enum Target {
    Resource(Uuid),
    Collection(Uuid),
}

impl Target {
    fn columns(self) -> (Option<Uuid>, Option<Uuid>) {
        match self {
            Self::Resource(id) => (Some(id), None),
            Self::Collection(id) => (None, Some(id)),
        }
    }
}

/// The users and groups assigned to `target` directly (not inherited from a collection)
pub async fn assigned(pool: &PgPool, target: Target) -> Result<(Vec<Uuid>, Vec<Uuid>), AppError> {
    let (resource_id, collection_id) = target.columns();
    let rows = sqlx::query!(
        r#"
        SELECT user_id, group_id FROM moderators
        WHERE resource_id IS NOT DISTINCT FROM $1 AND collection_id IS NOT DISTINCT FROM $2
        ORDER BY created_at, id
        "#,
        resource_id,
        collection_id
    )
    .fetch_all(pool)
    .await?;
    Ok((
        rows.iter().filter_map(|r| r.user_id).collect(),
        rows.iter().filter_map(|r| r.group_id).collect(),
    ))
}

/// Replaces the users (when `user_ids` is given) and the groups (when `group_ids` is given)
/// that moderate `target`
pub async fn replace(
    tx: &mut PgConnection,
    target: Target,
    user_ids: Option<&[Uuid]>,
    group_ids: Option<&[Uuid]>,
) -> Result<(), AppError> {
    let (resource_id, collection_id) = target.columns();
    if let Some(user_ids) = user_ids {
        sqlx::query!(
            r#"
            DELETE FROM moderators
            WHERE resource_id IS NOT DISTINCT FROM $1 AND collection_id IS NOT DISTINCT FROM $2
              AND user_id IS NOT NULL
            "#,
            resource_id,
            collection_id
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query!(
            r#"
            INSERT INTO moderators (resource_id, collection_id, user_id)
            SELECT $1, $2, u FROM UNNEST($3::uuid[]) AS u
            ON CONFLICT DO NOTHING
            "#,
            resource_id,
            collection_id,
            user_ids
        )
        .execute(&mut *tx)
        .await?;
    }
    if let Some(group_ids) = group_ids {
        sqlx::query!(
            r#"
            DELETE FROM moderators
            WHERE resource_id IS NOT DISTINCT FROM $1 AND collection_id IS NOT DISTINCT FROM $2
              AND group_id IS NOT NULL
            "#,
            resource_id,
            collection_id
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query!(
            r#"
            INSERT INTO moderators (resource_id, collection_id, group_id)
            SELECT $1, $2, g FROM UNNEST($3::uuid[]) AS g
            ON CONFLICT DO NOTHING
            "#,
            resource_id,
            collection_id,
            group_ids
        )
        .execute(&mut *tx)
        .await?;
    }
    Ok(())
}
