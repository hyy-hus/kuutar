use chrono::{DateTime, NaiveTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::errors::AppError;

/// How far ahead non-admins can reserve a resource. Admins are never limited.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WindowRule {
    /// Follow the system-wide default (resources only)
    Default,
    /// No limit
    None,
    /// Up to the end of the day `days` days from now
    Rolling { days: i32 },
    /// `months` calendar months, counting the month of the latest opening. The next month
    /// opens on `open_day` (1–28) at `open_time`, Europe/Helsinki time.
    Steps {
        months: i32,
        open_day: i32,
        #[schema(value_type = String, example = "09:00:00")]
        open_time: NaiveTime,
    },
}

impl WindowRule {
    /// Columns: (type, days, months, open_day, open_time); unused ones are None
    pub fn to_columns(
        self,
    ) -> (
        &'static str,
        Option<i32>,
        Option<i32>,
        Option<i16>,
        Option<NaiveTime>,
    ) {
        match self {
            Self::Default => ("default", None, None, None, None),
            Self::None => ("none", None, None, None, None),
            Self::Rolling { days } => ("rolling", Some(days), None, None, None),
            Self::Steps {
                months,
                open_day,
                open_time,
            } => (
                "steps",
                None,
                Some(months),
                // Validated to 1..=28 before saving
                Some(open_day as i16),
                Some(open_time),
            ),
        }
    }

    /// Checks the numbers; the database has the same limits as CHECK constraints
    pub fn validate(&self, allow_default: bool) -> Result<(), AppError> {
        let bad = |msg: &str| Err(AppError::BadRequest(msg.to_string()));
        match *self {
            Self::Default if !allow_default => {
                bad("The system-wide booking window cannot be 'default'.")
            }
            Self::Rolling { days } if !(1..=3650).contains(&days) => {
                bad("A rolling booking window must be 1–3650 days.")
            }
            Self::Steps { months, .. } if !(1..=60).contains(&months) => {
                bad("A stepped booking window must be 1–60 months.")
            }
            Self::Steps { open_day, .. } if !(1..=28).contains(&open_day) => {
                bad("The opening day must be 1–28.")
            }
            _ => Ok(()),
        }
    }
}

/// Where a booking window stands right now, for one resource
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ToSchema)]
pub struct WindowState {
    /// Non-admins can reserve times that start before this; null means no limit
    pub reservable_before: Option<DateTime<Utc>>,
    /// When the next step opens (stepped windows only)
    pub next_opens_at: Option<DateTime<Utc>>,
    /// How far reservations reach once the next step has opened
    pub next_reservable_before: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct BookingSettings {
    /// The default booking window of every resource that has no window of its own
    pub booking_window: WindowRule,
    /// Where the default window stands right now
    #[serde(default)]
    pub booking_window_state: WindowState,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateBookingSettings {
    pub booking_window: WindowRule,
}
