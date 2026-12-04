use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

/// Who moderates a resource or a collection directly
#[derive(Debug, Serialize, ToSchema)]
pub struct Moderators {
    pub user_ids: Vec<Uuid>,
    pub group_ids: Vec<Uuid>,
}
