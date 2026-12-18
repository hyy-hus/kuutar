use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::models::{CreateUser, Role, UpdateUser, User};
use crate::errors::AppError;

pub async fn list_users(pool: &PgPool) -> Result<Vec<User>, AppError> {
    let users = sqlx::query_as!(
        User,
        r#"
        SELECT u.id, COALESCE(ARRAY(SELECT ug.group_id FROM user_groups ug WHERE ug.user_id = u.id ORDER BY ug.group_id), '{}') AS "group_ids!", u.name, u.email, u.default_contact_person, u.default_contact_email, u.default_contact_phone, u.language, u.role AS "role: Role", u.profile_reviewed_at, u.email_reminders, u.email_feedback_requests, u.email_contact_copies, u.last_seen_at, u.created_at, u.updated_at
        FROM users u
        WHERE u.deleted_at IS NULL
        ORDER BY u.name ASC, u.email ASC
        "#
    )
    .fetch_all(pool)
    .await?;

    Ok(users)
}

pub async fn get_user(pool: &PgPool, id: Uuid) -> Result<User, AppError> {
    get_user_in(pool, id).await
}

async fn get_user_in<'e, E>(executor: E, id: Uuid) -> Result<User, AppError>
where
    E: sqlx::PgExecutor<'e>,
{
    sqlx::query_as!(
        User,
        r#"
        SELECT u.id, COALESCE(ARRAY(SELECT ug.group_id FROM user_groups ug WHERE ug.user_id = u.id ORDER BY ug.group_id), '{}') AS "group_ids!", u.name, u.email, u.default_contact_person, u.default_contact_email, u.default_contact_phone, u.language, u.role AS "role: Role", u.profile_reviewed_at, u.email_reminders, u.email_feedback_requests, u.email_contact_copies, u.last_seen_at, u.created_at, u.updated_at
        FROM users u
        WHERE u.id = $1 AND u.deleted_at IS NULL
        "#,
        id
    )
    .fetch_optional(executor)
    .await?
    .ok_or(AppError::NotFound)
}

/// The groups a user belongs to, for access checks (read per request, never from the token)
pub async fn group_ids(pool: &PgPool, user_id: Uuid) -> Result<Vec<Uuid>, AppError> {
    Ok(sqlx::query_scalar!(
        "SELECT group_id FROM user_groups WHERE user_id = $1 ORDER BY group_id",
        user_id
    )
    .fetch_all(pool)
    .await?)
}

/// The caller's groups, or none for a guest
pub async fn group_ids_of(
    pool: &PgPool,
    user: Option<&crate::domains::auth::extractor::AuthUser>,
) -> Result<Vec<Uuid>, AppError> {
    match user {
        Some(user) => group_ids(pool, user.id).await,
        None => Ok(Vec::new()),
    }
}

/// Replaces a user's groups; unknown or deleted groups are refused
pub async fn replace_user_groups(
    tx: &mut PgConnection,
    user_id: Uuid,
    group_ids: &[Uuid],
) -> Result<(), AppError> {
    let unique: std::collections::HashSet<_> = group_ids.iter().collect();
    let found = sqlx::query_scalar!(
        r#"SELECT COUNT(*) AS "n!" FROM groups WHERE id = ANY($1) AND deleted_at IS NULL"#,
        group_ids
    )
    .fetch_one(&mut *tx)
    .await?;
    if found as usize != unique.len() {
        return Err(AppError::BadRequest("Tuntematon ryhmä.".to_string()));
    }
    sqlx::query!("DELETE FROM user_groups WHERE user_id = $1", user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query!(
        r#"
        INSERT INTO user_groups (user_id, group_id)
        SELECT $1, g FROM UNNEST($2::uuid[]) AS g
        ON CONFLICT DO NOTHING
        "#,
        user_id,
        group_ids
    )
    .execute(&mut *tx)
    .await?;
    Ok(())
}

pub async fn create_user(
    pool: &PgPool,
    payload: &CreateUser,
    password_hash: &str,
) -> Result<User, AppError> {
    let mut tx = pool.begin().await?;
    let id = sqlx::query_scalar!(
        r#"
        INSERT INTO users (name, email, password_hash, language)
        VALUES ($1, $2, $3, COALESCE($4, 'fi'))
        RETURNING id
        "#,
        payload.name,
        payload.email.to_lowercase(),
        password_hash,
        payload.language
    )
    .fetch_one(&mut *tx)
    .await?;
    replace_user_groups(&mut tx, id, &payload.group_ids).await?;
    let user = get_user_in(&mut *tx, id).await?;
    tx.commit().await?;

    Ok(user)
}

pub async fn update_user(
    pool: &PgPool,
    id: Uuid,
    payload: &UpdateUser,
    new_password_hash: Option<&str>,
    mark_reviewed: bool,
) -> Result<User, AppError> {
    let mut tx = pool.begin().await?;
    let updated = sqlx::query!(
        r#"
        UPDATE users
        SET
            name = COALESCE($1, name),
            email = COALESCE($2, email),
            password_hash = COALESCE($3, password_hash),
            default_contact_person = CASE WHEN $4::text IS NULL THEN default_contact_person ELSE NULLIF($4, '') END,
            default_contact_email = CASE WHEN $5::text IS NULL THEN default_contact_email ELSE NULLIF($5, '') END,
            default_contact_phone = CASE WHEN $6::text IS NULL THEN default_contact_phone ELSE NULLIF($6, '') END,
            language = COALESCE($7, language),
            profile_reviewed_at = CASE WHEN $9 THEN NOW() ELSE profile_reviewed_at END,
            email_reminders = COALESCE($10, email_reminders),
            email_feedback_requests = COALESCE($11, email_feedback_requests),
            email_contact_copies = COALESCE($12, email_contact_copies),
            updated_at = NOW()
        WHERE id = $8 AND deleted_at IS NULL
        "#,
        payload.name,
        payload.email.as_ref().map(|e| e.to_lowercase()),
        new_password_hash,
        payload.default_contact_person,
        payload.default_contact_email.as_ref().map(|e| e.to_lowercase()),
        payload.default_contact_phone,
        payload.language,
        id,
        mark_reviewed,
        payload.email_reminders,
        payload.email_feedback_requests,
        payload.email_contact_copies,
    )
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if updated == 0 {
        return Err(AppError::NotFound);
    }
    if let Some(group_ids) = &payload.group_ids {
        replace_user_groups(&mut tx, id, group_ids).await?;
    }
    let user = get_user_in(&mut *tx, id).await?;
    tx.commit().await?;

    Ok(user)
}

/// Clears the user's last profile check, so they are asked to check it again
pub async fn clear_profile_review(pool: &PgPool, id: Uuid) -> Result<(), AppError> {
    let updated = sqlx::query!(
        "UPDATE users SET profile_reviewed_at = NULL WHERE id = $1 AND deleted_at IS NULL",
        id
    )
    .execute(pool)
    .await?
    .rows_affected();
    if updated == 0 {
        return Err(AppError::NotFound);
    }
    Ok(())
}

pub async fn delete_user(pool: &PgPool, id: Uuid) -> Result<(), AppError> {
    let mut tx = pool.begin().await?;

    let result = sqlx::query!(
        r#"
        UPDATE users
        SET deleted_at = NOW()
        WHERE id = $1 AND deleted_at IS NULL
        "#,
        id
    )
    .execute(&mut *tx)
    .await?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }

    // Revoke all active refresh tokens for the soft-deleted user
    sqlx::query!(
        r#"
        UPDATE refresh_tokens
        SET revoked_at = NOW(), revoked_reason = 'user_deleted'
        WHERE user_id = $1 AND revoked_at IS NULL
        "#,
        id
    )
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domains::groups::db::create_group;
    use crate::domains::groups::models::CreateGroup;
    use sqlx::PgPool;

    async fn setup_test_group(pool: &PgPool) -> Uuid {
        let group = create_group(
            pool,
            &CreateGroup {
                name: format!("Test Group {}", Uuid::new_v4()),
                description: None,
            },
        )
        .await
        .unwrap();
        group.id
    }

    #[sqlx::test]
    async fn test_db_create_and_get_user(pool: PgPool) {
        let group_id = setup_test_group(&pool).await;

        let payload = CreateUser {
            group_ids: vec![group_id],
            name: "Test User".to_string(),
            email: "testuser@example.com".to_string(),
            password: "password123".to_string(),
            language: None,
        };

        let created = create_user(&pool, &payload, "fake_hash")
            .await
            .expect("Failed to create user");

        assert_eq!(created.name, "Test User");
        assert_eq!(created.email, "testuser@example.com");
        assert_eq!(created.group_ids, vec![group_id]);
        assert_eq!(created.role, Role::User);

        let fetched = get_user(&pool, created.id)
            .await
            .expect("Failed to fetch user");

        assert_eq!(fetched.id, created.id);
        assert_eq!(fetched.name, "Test User");
        assert_eq!(fetched.email, "testuser@example.com");
        assert_eq!(fetched.role, Role::User);
    }

    #[sqlx::test]
    async fn test_db_list_users_ordering_and_filtering(pool: PgPool) {
        let group_id = setup_test_group(&pool).await;

        let u1 = create_user(
            &pool,
            &CreateUser {
                group_ids: vec![group_id],
                name: "Zeta User".to_string(),
                email: "zeta@example.com".to_string(),
                password: "password123".to_string(),
                language: None,
            },
            "hash1",
        )
        .await
        .unwrap();

        let u2 = create_user(
            &pool,
            &CreateUser {
                group_ids: vec![group_id],
                name: "Alpha User".to_string(),
                email: "alpha@example.com".to_string(),
                password: "password123".to_string(),
                language: None,
            },
            "hash2",
        )
        .await
        .unwrap();

        // Soft-delete one user
        delete_user(&pool, u1.id).await.unwrap();

        let list = list_users(&pool).await.expect("Failed to list users");

        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, u2.id);
        assert_eq!(list[0].name, "Alpha User");
        assert_eq!(list[0].email, "alpha@example.com");
        assert_eq!(list[0].role, Role::User);
    }

    #[sqlx::test]
    async fn test_db_update_user(pool: PgPool) {
        let group_id = setup_test_group(&pool).await;

        let created = create_user(
            &pool,
            &CreateUser {
                group_ids: vec![group_id],
                name: "Old Name".to_string(),
                email: "old@example.com".to_string(),
                password: "password123".to_string(),
                language: None,
            },
            "old_hash",
        )
        .await
        .unwrap();

        let updated = update_user(
            &pool,
            created.id,
            &UpdateUser {
                name: Some("New Name".to_string()),
                email: Some("new@example.com".to_string()),
                password: None,
                group_ids: None,
                default_contact_person: Some("Contact Person".to_string()),
                default_contact_email: Some("Contact@Example.com".to_string()),
                default_contact_phone: Some("+358401234567".to_string()),
                language: None,
                email_reminders: None,
                email_feedback_requests: None,
                email_contact_copies: None,
            },
            None,
            false,
        )
        .await
        .expect("Failed to update user");

        assert_eq!(
            updated.default_contact_person.as_deref(),
            Some("Contact Person")
        );
        assert_eq!(
            updated.default_contact_email.as_deref(),
            Some("contact@example.com")
        );
        assert_eq!(
            updated.default_contact_phone.as_deref(),
            Some("+358401234567")
        );

        // Omitted fields stay unchanged, empty string clears
        let cleared = update_user(
            &pool,
            created.id,
            &UpdateUser {
                name: None,
                email: None,
                password: None,
                group_ids: None,
                default_contact_person: Some(String::new()),
                default_contact_email: None,
                default_contact_phone: None,
                language: None,
                email_reminders: None,
                email_feedback_requests: None,
                email_contact_copies: None,
            },
            None,
            true,
        )
        .await
        .expect("Failed to update user");
        assert_eq!(cleared.default_contact_person, None);
        assert_eq!(
            cleared.default_contact_email.as_deref(),
            Some("contact@example.com")
        );

        assert_eq!(updated.name, "New Name");
        assert_eq!(updated.email, "new@example.com");
        assert_eq!(updated.role, Role::User);

        // New accounts start checked; an admin's edit leaves the check alone, the user's own
        // save renews it
        let created_check = created.profile_reviewed_at.expect("new account is checked");
        assert_eq!(updated.profile_reviewed_at, Some(created_check));
        assert!(cleared.profile_reviewed_at.unwrap() >= created_check);

        clear_profile_review(&pool, created.id).await.unwrap();
        assert_eq!(
            get_user(&pool, created.id)
                .await
                .unwrap()
                .profile_reviewed_at,
            None
        );
        assert!(matches!(
            clear_profile_review(&pool, Uuid::new_v4()).await,
            Err(AppError::NotFound)
        ));
    }

    #[sqlx::test]
    async fn test_db_delete_user_not_found(pool: PgPool) {
        let missing_id = Uuid::new_v4();

        let get_res = get_user(&pool, missing_id).await;
        assert!(matches!(get_res, Err(AppError::NotFound)));

        let del_res = delete_user(&pool, missing_id).await;
        assert!(matches!(del_res, Err(AppError::NotFound)));
    }
}
