use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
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
    /// Up to and including `date` (Helsinki), e.g. before the resource is retired
    Until {
        #[schema(value_type = String, format = Date, example = "2027-07-31")]
        date: NaiveDate,
    },
}

/// A rule as its database columns; the ones the type does not use are None
pub struct WindowColumns {
    pub kind: &'static str,
    pub days: Option<i32>,
    pub months: Option<i32>,
    pub open_day: Option<i16>,
    pub open_time: Option<NaiveTime>,
    pub until: Option<NaiveDate>,
}

impl WindowRule {
    pub fn to_columns(self) -> WindowColumns {
        let none = WindowColumns {
            kind: "none",
            days: None,
            months: None,
            open_day: None,
            open_time: None,
            until: None,
        };
        match self {
            Self::Default => WindowColumns {
                kind: "default",
                ..none
            },
            Self::None => none,
            Self::Rolling { days } => WindowColumns {
                kind: "rolling",
                days: Some(days),
                ..none
            },
            Self::Steps {
                months,
                open_day,
                open_time,
            } => WindowColumns {
                kind: "steps",
                months: Some(months),
                // Validated to 1..=28 before saving
                open_day: Some(open_day as i16),
                open_time: Some(open_time),
                ..none
            },
            Self::Until { date } => WindowColumns {
                kind: "until",
                until: Some(date),
                ..none
            },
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
    /// Whether bookers get a reminder email at 09:00 the day before each booking, for every
    /// resource whose `reminders` is `default`
    #[serde(default)]
    pub reminders_enabled: bool,
}

/// Leaves out what should stay as it is
#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateBookingSettings {
    pub booking_window: Option<WindowRule>,
    pub reminders_enabled: Option<bool>,
}

/// A resource's reminder email setting
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema, sqlx::Type,
)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum ReminderSetting {
    /// Follow the system-wide setting
    #[default]
    Default,
    On,
    Off,
}

impl ReminderSetting {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::On => "on",
            Self::Off => "off",
        }
    }
}

/// System-wide profile settings (#35)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ProfileSettings {
    /// Users check their profile when the last check is older than this many days (1–3650);
    /// null turns the check off
    pub review_interval_days: Option<i32>,
}

impl ProfileSettings {
    pub fn validate(&self) -> Result<(), AppError> {
        match self.review_interval_days {
            Some(days) if !(1..=3650).contains(&days) => Err(AppError::BadRequest(
                "The profile check interval must be 1–3650 days.".to_string(),
            )),
            _ => Ok(()),
        }
    }

    /// Whether a user whose profile was last checked at `reviewed_at` has to check it now
    pub fn review_due(&self, reviewed_at: Option<DateTime<Utc>>, now: DateTime<Utc>) -> bool {
        match (self.review_interval_days, reviewed_at) {
            (None, _) => false,
            (Some(_), None) => true,
            (Some(days), Some(at)) => at + chrono::Duration::days(i64::from(days)) <= now,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn profile_review_due() {
        let now = Utc.with_ymd_and_hms(2026, 12, 17, 12, 0, 0).unwrap();
        let yearly = ProfileSettings {
            review_interval_days: Some(365),
        };
        let off = ProfileSettings {
            review_interval_days: None,
        };
        let days_ago = |d: i64| Some(now - chrono::Duration::days(d));

        assert!(yearly.review_due(None, now));
        assert!(yearly.review_due(days_ago(365), now));
        assert!(yearly.review_due(days_ago(400), now));
        assert!(!yearly.review_due(days_ago(364), now));
        assert!(!yearly.review_due(Some(now), now));
        assert!(!off.review_due(None, now));
        assert!(!off.review_due(days_ago(4000), now));
    }

    #[test]
    fn profile_settings_validation() {
        let with = |days| ProfileSettings {
            review_interval_days: days,
        };
        assert!(with(None).validate().is_ok());
        assert!(with(Some(1)).validate().is_ok());
        assert!(with(Some(3650)).validate().is_ok());
        assert!(with(Some(0)).validate().is_err());
        assert!(with(Some(3651)).validate().is_err());
    }
}
