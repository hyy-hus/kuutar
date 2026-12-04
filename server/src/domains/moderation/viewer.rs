use std::collections::HashSet;

use sqlx::PgPool;
use uuid::Uuid;

use super::db;
use crate::{
    domains::{auth::extractor::AuthUser, users::models::Role},
    errors::AppError,
};

/// What the caller may do with reservations: everything as an admin, or decide those whose
/// every resource they moderate
#[derive(Debug, Clone, Default)]
pub struct Viewer {
    pub user_id: Option<Uuid>,
    pub is_admin: bool,
    /// Resources the caller moderates (empty for admins, who need no list)
    pub moderated: HashSet<Uuid>,
}

impl Viewer {
    pub async fn load(pool: &PgPool, user: Option<&AuthUser>) -> Result<Self, AppError> {
        let Some(user) = user else {
            return Ok(Self::default());
        };
        let is_admin = user.role == Role::Admin;
        let moderated = if is_admin {
            HashSet::new()
        } else {
            db::moderated_resource_ids(pool, user.id, user.group_id).await?
        };
        Ok(Self {
            user_id: Some(user.id),
            is_admin,
            moderated,
        })
    }

    /// Admins and anyone who moderates at least one resource
    pub fn is_staff(&self) -> bool {
        self.is_admin || !self.moderated.is_empty()
    }

    /// May approve, reject or annotate a reservation on `resource_ids`: an admin, or a
    /// moderator of every one of them. A reservation without resources is admin-only.
    pub fn can_decide<'a>(&self, resource_ids: impl IntoIterator<Item = &'a Uuid>) -> bool {
        if self.is_admin {
            return true;
        }
        let mut any = false;
        for id in resource_ids {
            if !self.moderated.contains(id) {
                return false;
            }
            any = true;
        }
        any
    }

    /// Sees a reservation on `resource_ids` with its contact details and admin notes
    pub fn moderates_any<'a>(&self, resource_ids: impl IntoIterator<Item = &'a Uuid>) -> bool {
        self.is_admin
            || resource_ids
                .into_iter()
                .any(|id| self.moderated.contains(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moderator_of(ids: &[Uuid]) -> Viewer {
        Viewer {
            user_id: Some(Uuid::new_v4()),
            is_admin: false,
            moderated: ids.iter().copied().collect(),
        }
    }

    #[test]
    fn a_moderator_decides_only_when_every_resource_is_theirs() {
        let (a, b, c) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
        let viewer = moderator_of(&[a, b]);
        assert!(viewer.can_decide(&[a, b]));
        assert!(viewer.can_decide(&[a, a]));
        assert!(!viewer.can_decide(&[a, c]));
        assert!(!viewer.can_decide(&[]));
        assert!(viewer.moderates_any(&[a, c]));
        assert!(!viewer.moderates_any(&[c]));
        assert!(viewer.is_staff());
    }

    #[test]
    fn admins_decide_everything_and_users_nothing() {
        let id = Uuid::new_v4();
        let admin = Viewer {
            is_admin: true,
            ..Viewer::default()
        };
        assert!(admin.can_decide(&[id]) && admin.can_decide(&[]) && admin.is_staff());
        let user = moderator_of(&[]);
        assert!(!user.can_decide(&[id]) && !user.moderates_any(&[id]) && !user.is_staff());
    }
}
