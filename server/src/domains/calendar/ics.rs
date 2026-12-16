//! Builds `.ics` files (RFC 5545) out of bookings, for the personal feed and for the
//! "Add to calendar" download of one reservation.

use chrono::{DateTime, Duration, Utc};
use icalendar::{Calendar, Component, Event, EventLike, EventStatus};
use uuid::Uuid;

/// One booking: a reservation's occurrences that share a start and an end, on one or more
/// resources
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Booking {
    pub reservation_id: Uuid,
    pub title: String,
    pub pending: bool,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    /// Names of the booked resources
    pub resources: Vec<String>,
}

/// Groups occurrences, given as (reservation, title, pending, start, end, resource name), into
/// bookings. The rows of one booking must be next to each other; the queries sort by start,
/// reservation and end.
pub fn group_occurrences<I>(rows: I) -> Vec<Booking>
where
    I: IntoIterator<Item = (Uuid, String, bool, DateTime<Utc>, DateTime<Utc>, String)>,
{
    let mut bookings: Vec<Booking> = vec![];
    for (reservation_id, title, pending, start, end, resource) in rows {
        match bookings.last_mut() {
            Some(b) if b.reservation_id == reservation_id && b.start == start && b.end == end => {
                if !b.resources.contains(&resource) {
                    b.resources.push(resource);
                }
            }
            _ => bookings.push(Booking {
                reservation_id,
                title,
                pending,
                start,
                end,
                resources: vec![resource],
            }),
        }
    }
    bookings
}

/// "(odottaa)" in the reader's language, added to a pending booking's title
fn pending_marker(language: &str) -> &'static str {
    match language {
        "sv" => "(väntar)",
        "en" => "(pending)",
        _ => "(odottaa)",
    }
}

pub struct CalendarOptions<'a> {
    /// Shown as the calendar's name in calendar apps
    pub name: &'a str,
    /// The client's base URL, for links to the bookings
    pub app_base_url: &'a str,
    /// `fi`, `sv` or `en`
    pub language: &'a str,
    /// When the file was made, for DTSTAMP
    pub now: DateTime<Utc>,
}

/// The bookings as an iCalendar file
pub fn build_calendar(opts: &CalendarOptions, bookings: &[Booking]) -> String {
    let mut calendar = Calendar::new();
    calendar.name(opts.name).ttl(&Duration::hours(1));
    let base = opts.app_base_url.trim_end_matches('/');
    for b in bookings {
        let link = format!("{base}/reservations/{}", b.reservation_id);
        let summary = if b.pending {
            format!("{} {}", b.title, pending_marker(opts.language))
        } else {
            b.title.clone()
        };
        let event = Event::new()
            // Stable across refreshes, so calendar apps update the event instead of adding one
            .uid(&format!(
                "{}-{}@kuutar",
                b.reservation_id,
                b.start.timestamp()
            ))
            .timestamp(opts.now)
            .summary(&summary)
            .starts(b.start)
            .ends(b.end)
            .location(&b.resources.join(", "))
            .url(&link)
            .description(&link)
            .status(if b.pending {
                EventStatus::Tentative
            } else {
                EventStatus::Confirmed
            })
            .done();
        calendar.push(event);
    }
    calendar.done().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at(h: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 18, h, 0, 0).unwrap()
    }

    fn opts(language: &str) -> CalendarOptions<'_> {
        CalendarOptions {
            name: "Kuutar: omat varaukset",
            app_base_url: "https://kuutar.example.test/",
            language,
            now: at(6),
        }
    }

    #[test]
    fn groups_resources_of_one_booking() {
        let a = Uuid::from_u128(1);
        let b = Uuid::from_u128(2);
        let rows = vec![
            (
                a,
                "Hallitus".to_string(),
                false,
                at(10),
                at(12),
                "Kokoushuone".to_string(),
            ),
            (
                a,
                "Hallitus".to_string(),
                false,
                at(10),
                at(12),
                "Projektori".to_string(),
            ),
            (
                a,
                "Hallitus".to_string(),
                false,
                at(14),
                at(16),
                "Kokoushuone".to_string(),
            ),
            (
                b,
                "Sitsit".to_string(),
                true,
                at(10),
                at(12),
                "Juhlatila".to_string(),
            ),
        ];
        let bookings = group_occurrences(rows);
        assert_eq!(bookings.len(), 3);
        assert_eq!(bookings[0].resources, ["Kokoushuone", "Projektori"]);
        assert_eq!(bookings[1].resources, ["Kokoushuone"]);
        assert!(bookings[2].pending);
    }

    #[test]
    fn writes_confirmed_and_pending_events() {
        let id = Uuid::from_u128(7);
        let bookings = vec![
            Booking {
                reservation_id: id,
                title: "Hallitus, kokous; 3/12".to_string(),
                pending: false,
                start: at(10),
                end: at(12),
                resources: vec!["Kokoushuone".into(), "Projektori".into()],
            },
            Booking {
                reservation_id: id,
                title: "Sitsit".to_string(),
                pending: true,
                start: at(14),
                end: at(16),
                resources: vec!["Juhlatila".into()],
            },
        ];
        let ics = build_calendar(&opts("en"), &bookings);
        let unfolded = ics.replace("\r\n ", "");

        assert!(ics.starts_with("BEGIN:VCALENDAR\r\n"));
        assert!(unfolded.contains("X-WR-CALNAME:Kuutar: omat varaukset"));
        assert!(unfolded.contains("X-PUBLISHED-TTL:PT3600S"));
        assert_eq!(unfolded.matches("BEGIN:VEVENT").count(), 2);
        // Text is escaped
        assert!(unfolded.contains("SUMMARY:Hallitus\\, kokous\\; 3/12"));
        assert!(unfolded.contains("LOCATION:Kokoushuone\\, Projektori"));
        assert!(unfolded.contains("DTSTART:20261218T100000Z"));
        assert!(unfolded.contains("DTEND:20261218T120000Z"));
        assert!(unfolded.contains("STATUS:CONFIRMED"));
        assert!(unfolded.contains("SUMMARY:Sitsit (pending)"));
        assert!(unfolded.contains("STATUS:TENTATIVE"));
        assert!(unfolded.contains(&format!(
            "URL:https://kuutar.example.test/reservations/{id}"
        )));
        assert!(unfolded.contains(&format!("UID:{id}-{}@kuutar", at(10).timestamp())));
        assert!(unfolded.contains("DTSTAMP:20261218T060000Z"));

        // A strict parser reads it back
        let parsed: Calendar = ics.parse().expect("valid iCalendar");
        assert_eq!(parsed.components.len(), 2);
    }

    #[test]
    fn pending_marker_follows_language() {
        let booking = Booking {
            reservation_id: Uuid::from_u128(1),
            title: "Sitsit".into(),
            pending: true,
            start: at(10),
            end: at(12),
            resources: vec![],
        };
        let fi = build_calendar(&opts("fi"), std::slice::from_ref(&booking));
        assert!(fi.contains("SUMMARY:Sitsit (odottaa)"));
        let sv = build_calendar(&opts("sv"), &[booking]);
        assert!(sv.contains("SUMMARY:Sitsit (väntar)"));
    }
}
