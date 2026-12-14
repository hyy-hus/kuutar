use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::types::Json;
use utoipa::ToSchema;
use uuid::Uuid;
use validator::Validate;

use crate::domains::settings::models::{ReminderSetting, WindowRule, WindowState};
use crate::utils::rich_text::{LocalizedRichText, validate_localized_rich_text};
use crate::utils::trim::{deserialize_trimmed_option_string, deserialize_trimmed_string};

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct Resource {
    pub id: Uuid,
    pub collection_id: Uuid,
    pub name: String,
    /// Localized Tiptap documents, e.g. {"fi": {"type": "doc", ...}}
    #[schema(value_type = Option<HashMap<String, serde_json::Value>>)]
    pub description: Option<serde_json::Value>,
    pub allow_recurring: bool,
    /// When true, non-admin users can only reserve whole reservable blocks
    pub blocks_only: bool,
    /// This resource's booking window setting; `default` follows the system-wide window
    #[schema(value_type = WindowRule)]
    pub booking_window: Json<WindowRule>,
    /// Where the window this resource follows stands right now (always set in responses)
    #[schema(value_type = WindowState)]
    pub booking_window_state: Option<Json<WindowState>>,
    /// Reminder emails for this resource's bookings; `default` follows the system-wide setting
    pub reminders: ReminderSetting,
    /// When false, the resource is visible only to admins, `visible_group_ids` and groups
    /// that may reserve it
    pub is_public: bool,
    /// Groups that can see the resource when it is not public
    pub visible_group_ids: Vec<Uuid>,
    /// When true, non-admins can only reserve if their group is in `reservable_group_ids`
    pub reservation_restricted: bool,
    /// Groups allowed to reserve this resource when `reservation_restricted` is set
    pub reservable_group_ids: Vec<Uuid>,
    /// Whether the requesting user may reserve this resource (always true for admins)
    pub can_reserve: bool,
    /// When true, non-admin reservations of this resource are confirmed immediately
    pub auto_confirm: bool,
    /// Groups whose reservations are auto-confirmed; empty means every group
    pub auto_confirm_group_ids: Vec<Uuid>,
    /// Pre-filled booking length in minutes when a slot is picked
    pub default_duration_minutes: Option<i32>,
    /// Shortest booking length in minutes (not enforced for admins)
    pub min_duration_minutes: Option<i32>,
    /// Longest booking length in minutes (not enforced for admins)
    pub max_duration_minutes: Option<i32>,
    /// Palette key (see `RESOURCE_COLORS`) or custom `#rrggbb` color for the resource's calendar events
    pub color: Option<String>,
    /// Icon key of the resource's collection, which the resource inherits
    pub collection_icon: Option<String>,
    /// Outlook room/equipment mailbox of the resource (admins only)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outlook_email: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct CreateResource {
    pub collection_id: Uuid,

    #[serde(deserialize_with = "deserialize_trimmed_string")]
    #[validate(length(
        min = 1,
        max = 255,
        message = "Name must be between 1 and 255 characters"
    ))]
    pub name: String,

    /// Localized Tiptap documents, e.g. {"fi": {"type": "doc", ...}}
    #[schema(value_type = Option<HashMap<String, serde_json::Value>>)]
    #[validate(custom(function = "validate_localized_rich_text"))]
    pub description: Option<LocalizedRichText>,

    #[serde(default)]
    pub allow_recurring: bool,

    #[serde(default)]
    pub blocks_only: bool,

    /// How far ahead non-admins can reserve; omitted means `default`
    pub booking_window: Option<WindowRule>,

    /// Reminder emails; omitted means `default`
    pub reminders: Option<ReminderSetting>,

    #[serde(default = "default_true")]
    pub is_public: bool,

    /// Groups that can see the resource when `is_public` is false
    pub visibility_group_ids: Option<Vec<Uuid>>,

    #[serde(default)]
    pub reservation_restricted: bool,

    /// Groups allowed to reserve the resource when `reservation_restricted` is set
    pub group_ids: Option<Vec<Uuid>>,

    #[serde(default)]
    pub auto_confirm: bool,

    /// Groups auto-confirmed when `auto_confirm` is set; empty or omitted means every group
    pub auto_confirm_group_ids: Option<Vec<Uuid>>,

    #[validate(range(min = 1, message = "Duration must be positive"))]
    pub default_duration_minutes: Option<i32>,

    #[validate(range(min = 1, message = "Duration must be positive"))]
    pub min_duration_minutes: Option<i32>,

    #[validate(range(min = 1, message = "Duration must be positive"))]
    pub max_duration_minutes: Option<i32>,

    #[validate(custom(function = "validate_color"))]
    pub color: Option<String>,

    pub contract_ids: Option<Vec<Uuid>>,

    /// Users who decide this resource's reservations; replaces the set when given
    pub moderator_user_ids: Option<Vec<Uuid>>,
    /// Groups whose members decide this resource's reservations; replaces the set when given
    pub moderator_group_ids: Option<Vec<Uuid>>,

    /// Outlook room/equipment mailbox whose invites are shown as reservations of this resource
    #[validate(custom(function = "validate_outlook_email"))]
    pub outlook_email: Option<String>,
}

/// Calendar color keys; together with `#rrggbb` they must match the CHECK constraint on
/// `resources.color`
pub const RESOURCE_COLORS: &[&str] = &[
    "red", "orange", "amber", "lime", "emerald", "teal", "sky", "blue", "violet", "pink",
];

fn validate_color(color: &str) -> Result<(), validator::ValidationError> {
    if color.is_empty() || RESOURCE_COLORS.contains(&color) || is_hex_color(color) {
        Ok(())
    } else {
        Err(validator::ValidationError::new("invalid_color"))
    }
}

/// `#rrggbb`, either case (stored lowercase)
fn is_hex_color(color: &str) -> bool {
    color.len() == 7 && color.starts_with('#') && color[1..].chars().all(|c| c.is_ascii_hexdigit())
}

fn validate_outlook_email(email: &str) -> Result<(), validator::ValidationError> {
    let email = email.trim();
    if email.is_empty() || (email.contains('@') && !email.contains(char::is_whitespace)) {
        Ok(())
    } else {
        Err(validator::ValidationError::new("invalid_email"))
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct UpdateResource {
    // `default` lets partial updates omit the field entirely
    #[serde(default, deserialize_with = "deserialize_trimmed_option_string")]
    #[validate(length(
        min = 1,
        max = 255,
        message = "Name must be between 1 and 255 characters"
    ))]
    pub name: Option<String>,

    /// Localized Tiptap documents, e.g. {"fi": {"type": "doc", ...}}
    #[schema(value_type = Option<HashMap<String, serde_json::Value>>)]
    #[validate(custom(function = "validate_localized_rich_text"))]
    pub description: Option<LocalizedRichText>,

    pub allow_recurring: Option<bool>,

    pub blocks_only: Option<bool>,

    /// Replaces the booking window setting
    pub booking_window: Option<WindowRule>,

    /// Replaces the reminder email setting
    pub reminders: Option<ReminderSetting>,

    pub is_public: Option<bool>,

    /// Replaces the set of groups that can see the resource when it is not public
    pub visibility_group_ids: Option<Vec<Uuid>>,

    pub reservation_restricted: Option<bool>,

    /// Replaces the set of groups allowed to reserve the resource
    pub group_ids: Option<Vec<Uuid>>,

    pub auto_confirm: Option<bool>,

    /// Replaces the set of auto-confirmed groups
    pub auto_confirm_group_ids: Option<Vec<Uuid>>,

    /// Minutes; 0 clears the setting
    #[validate(range(min = 0, message = "Duration must not be negative"))]
    pub default_duration_minutes: Option<i32>,

    /// Minutes; 0 clears the setting
    #[validate(range(min = 0, message = "Duration must not be negative"))]
    pub min_duration_minutes: Option<i32>,

    /// Minutes; 0 clears the setting
    #[validate(range(min = 0, message = "Duration must not be negative"))]
    pub max_duration_minutes: Option<i32>,

    /// Palette key; an empty string clears the color
    #[validate(custom(function = "validate_color"))]
    pub color: Option<String>,

    pub contract_ids: Option<Vec<Uuid>>,

    /// Users who decide this resource's reservations; replaces the set when given
    pub moderator_user_ids: Option<Vec<Uuid>>,
    /// Groups whose members decide this resource's reservations; replaces the set when given
    pub moderator_group_ids: Option<Vec<Uuid>>,

    /// Outlook mailbox; an empty string clears it
    #[validate(custom(function = "validate_outlook_email"))]
    pub outlook_email: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_color_validation() {
        assert!(validate_color("teal").is_ok());
        assert!(validate_color("").is_ok());
        assert!(validate_color("#1a2B3c").is_ok());
        assert!(validate_color("#12345").is_err());
        assert!(validate_color("#12345g").is_err());
        assert!(validate_color("123456").is_err());
        assert!(validate_color("#ééé").is_err());
        assert!(validate_color("chartreuse").is_err());
    }

    #[test]
    fn test_update_resource_allows_omitted_name() {
        let dto: UpdateResource =
            serde_json::from_str(r#"{"is_public": false}"#).expect("name should be optional");
        assert!(dto.name.is_none());
        assert_eq!(dto.is_public, Some(false));
    }
}
