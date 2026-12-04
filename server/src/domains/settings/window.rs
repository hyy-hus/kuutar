//! Booking window arithmetic. Days and months are Helsinki calendar days and months, so a
//! window ends at local midnight whatever the clock change.

use chrono::{DateTime, Datelike, Duration, Months, NaiveDate, NaiveTime, TimeZone, Utc};
use chrono_tz::Europe::Helsinki;

use super::models::{WindowRule, WindowState};

/// `rule` with `Default` replaced by the system-wide `default`
pub fn resolve(rule: WindowRule, default: WindowRule) -> WindowRule {
    match rule {
        WindowRule::Default => default,
        other => other,
    }
}

/// Where `rule` stands at `now`. `Default` must be resolved first; it counts as no limit.
pub fn state(rule: WindowRule, now: DateTime<Utc>) -> WindowState {
    let today = now.with_timezone(&Helsinki).date_naive();
    match rule {
        WindowRule::Default | WindowRule::None => WindowState::default(),
        WindowRule::Rolling { days } => WindowState {
            // Through the whole of the last day
            reservable_before: Some(local_midnight(today + Duration::days(i64::from(days) + 1))),
            ..WindowState::default()
        },
        WindowRule::Until { date } => WindowState {
            reservable_before: Some(local_midnight(date + Duration::days(1))),
            ..WindowState::default()
        },
        WindowRule::Steps {
            months,
            open_day,
            open_time,
        } => {
            let this_month = first_of_month(today);
            let opening = |month_start: NaiveDate| {
                local(
                    month_start.with_day(open_day as u32).unwrap_or(month_start),
                    open_time,
                )
            };
            // The month of the latest opening at or before now
            let opened = if now >= opening(this_month) {
                this_month
            } else {
                this_month - Months::new(1)
            };
            let months = months as u32;
            let next = opened + Months::new(1);
            WindowState {
                reservable_before: Some(local_midnight(opened + Months::new(months))),
                next_opens_at: Some(opening(next)),
                next_reservable_before: Some(local_midnight(next + Months::new(months))),
            }
        }
    }
}

fn first_of_month(date: NaiveDate) -> NaiveDate {
    date.with_day(1).expect("every month has a first day")
}

fn local_midnight(date: NaiveDate) -> DateTime<Utc> {
    local(date, NaiveTime::MIN)
}

/// A Helsinki wall-clock time as UTC. A time skipped by the spring clock change is moved an
/// hour later; an ambiguous autumn time takes the first of the two.
fn local(date: NaiveDate, time: NaiveTime) -> DateTime<Utc> {
    let naive = date.and_time(time);
    Helsinki
        .from_local_datetime(&naive)
        .earliest()
        .or_else(|| {
            Helsinki
                .from_local_datetime(&(naive + Duration::hours(1)))
                .earliest()
        })
        .expect("a Helsinki time exists within an hour of any wall-clock time")
        .with_timezone(&Utc)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Helsinki wall-clock time, for readable test inputs and expectations
    fn hel(y: i32, m: u32, d: u32, h: u32, min: u32) -> DateTime<Utc> {
        local(
            NaiveDate::from_ymd_opt(y, m, d).unwrap(),
            NaiveTime::from_hms_opt(h, min, 0).unwrap(),
        )
    }

    fn steps(months: i32, open_day: i32, hour: u32) -> WindowRule {
        WindowRule::Steps {
            months,
            open_day,
            open_time: NaiveTime::from_hms_opt(hour, 0, 0).unwrap(),
        }
    }

    #[test]
    fn no_rule_has_no_limit() {
        let now = hel(2026, 12, 3, 12, 0);
        assert_eq!(state(WindowRule::None, now), WindowState::default());
        assert_eq!(state(WindowRule::Default, now), WindowState::default());
    }

    #[test]
    fn rolling_reaches_the_end_of_the_last_day() {
        let s = state(WindowRule::Rolling { days: 14 }, hel(2026, 12, 3, 23, 30));
        assert_eq!(s.reservable_before, Some(hel(2026, 12, 18, 0, 0)));
        assert_eq!(s.next_opens_at, None);
    }

    #[test]
    fn steps_count_the_month_of_the_latest_opening() {
        // The example agreed for #36: on 3.12. with 2 months, day 1 at 09:00, reservations
        // reach the end of January, and February opens on 1.1. at 09:00
        let s = state(steps(2, 1, 9), hel(2026, 12, 3, 12, 0));
        assert_eq!(s.reservable_before, Some(hel(2027, 2, 1, 0, 0)));
        assert_eq!(s.next_opens_at, Some(hel(2027, 1, 1, 9, 0)));
        assert_eq!(s.next_reservable_before, Some(hel(2027, 3, 1, 0, 0)));
    }

    #[test]
    fn steps_open_exactly_at_the_opening_time() {
        let rule = steps(2, 1, 9);
        let before = state(rule, hel(2027, 1, 1, 8, 59));
        assert_eq!(before.reservable_before, Some(hel(2027, 2, 1, 0, 0)));
        let at = state(rule, hel(2027, 1, 1, 9, 0));
        assert_eq!(at.reservable_before, Some(hel(2027, 3, 1, 0, 0)));
        assert_eq!(at.next_opens_at, Some(hel(2027, 2, 1, 9, 0)));
    }

    #[test]
    fn steps_before_a_mid_month_opening_use_the_previous_month() {
        // Opening on the 15th: on 3.12. the latest opening was 15.11.
        let s = state(steps(2, 15, 9), hel(2026, 12, 3, 12, 0));
        assert_eq!(s.reservable_before, Some(hel(2027, 1, 1, 0, 0)));
        assert_eq!(s.next_opens_at, Some(hel(2026, 12, 15, 9, 0)));
    }

    #[test]
    fn steps_cross_the_year_and_the_clock_change() {
        // Clocks go forward on 28.3.2027; the window still ends at local midnight
        let s = state(steps(1, 1, 9), hel(2027, 3, 2, 12, 0));
        assert_eq!(s.reservable_before, Some(hel(2027, 4, 1, 0, 0)));
        let s = state(steps(3, 1, 9), hel(2026, 11, 5, 12, 0));
        assert_eq!(s.reservable_before, Some(hel(2027, 2, 1, 0, 0)));
    }

    #[test]
    fn until_includes_the_whole_last_day() {
        let date = NaiveDate::from_ymd_opt(2027, 7, 31).unwrap();
        let s = state(WindowRule::Until { date }, hel(2026, 12, 3, 12, 0));
        assert_eq!(s.reservable_before, Some(hel(2027, 8, 1, 0, 0)));
        assert_eq!(s.next_opens_at, None);
    }

    #[test]
    fn resolve_uses_the_default_only_for_default() {
        let fallback = WindowRule::Rolling { days: 7 };
        assert_eq!(resolve(WindowRule::Default, fallback), fallback);
        assert_eq!(resolve(WindowRule::None, fallback), WindowRule::None);
    }
}
