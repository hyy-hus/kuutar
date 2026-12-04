//! The user_groups migration carries every existing membership over.

use std::borrow::Cow;

use sqlx::PgPool;
use uuid::Uuid;

const USER_GROUPS_VERSION: i64 = 20261204120000;

#[sqlx::test(migrations = false)]
async fn existing_memberships_are_copied(pool: PgPool) {
    let all = sqlx::migrate!("./migrations");

    // The database as it was before groups became tags
    let mut before = sqlx::migrate!("./migrations");
    before.migrations = Cow::Owned(
        all.migrations
            .iter()
            .filter(|m| m.version < USER_GROUPS_VERSION)
            .cloned()
            .collect(),
    );
    before.run(&pool).await.unwrap();

    let group: Uuid =
        sqlx::query_scalar("INSERT INTO groups (name) VALUES ('Old group') RETURNING id")
            .fetch_one(&pool)
            .await
            .unwrap();
    for email in ["a@example.test", "b@example.test"] {
        sqlx::query("INSERT INTO users (group_id, email, password_hash) VALUES ($1, $2, 'x')")
            .bind(group)
            .bind(email)
            .execute(&pool)
            .await
            .unwrap();
    }

    all.run(&pool).await.unwrap();

    let copied: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM user_groups WHERE group_id = $1")
        .bind(group)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(copied, 2);

    // The legacy column keeps its data, and new users no longer need it
    let legacy: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE group_id = $1")
        .bind(group)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(legacy, 2);
    sqlx::query("INSERT INTO users (email, password_hash) VALUES ('c@example.test', 'x')")
        .execute(&pool)
        .await
        .unwrap();

    // Deleting the group removes memberships, not users
    sqlx::query("DELETE FROM groups WHERE id = $1")
        .bind(group)
        .execute(&pool)
        .await
        .unwrap();
    let users: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(users, 3);
}
