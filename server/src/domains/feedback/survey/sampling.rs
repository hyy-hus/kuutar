use chrono::{DateTime, Datelike, Utc};
use chrono_tz::Europe::Helsinki;
use sha2::{Digest, Sha256};
use uuid::Uuid;

/// The calendar quarter of `now` in Helsinki, e.g. "2026Q4"; the sample changes with it
pub fn quarter_key(now: DateTime<Utc>) -> String {
    let local = now.with_timezone(&Helsinki);
    format!("{}Q{}", local.year(), local.month0() / 3 + 1)
}

/// Whether `user_id` is in the `percentage` share of users drawn for `quarter`. The draw is
/// a hash, so it is the same on every request and every server, and independent between
/// quarters.
pub fn is_selected(user_id: Uuid, quarter: &str, percentage: i16) -> bool {
    if percentage <= 0 {
        return false;
    }
    if percentage >= 100 {
        return true;
    }
    let mut hasher = Sha256::new();
    hasher.update(user_id.as_bytes());
    hasher.update(quarter.as_bytes());
    let digest = hasher.finalize();
    let mut first = [0u8; 8];
    first.copy_from_slice(&digest[..8]);
    u64::from_be_bytes(first) % 100 < percentage as u64
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use super::*;

    fn users(n: u128) -> Vec<Uuid> {
        (1..=n).map(Uuid::from_u128).collect()
    }

    #[test]
    fn quarters_follow_helsinki_time() {
        let utc = |y, m, d, h| Utc.with_ymd_and_hms(y, m, d, h, 0, 0).unwrap();
        assert_eq!(quarter_key(utc(2026, 12, 13, 9)), "2026Q4");
        assert_eq!(quarter_key(utc(2026, 4, 1, 0)), "2026Q2");
        // 23:30 UTC on 31 Dec is already New Year in Helsinki
        assert_eq!(quarter_key(utc(2026, 12, 31, 23)), "2027Q1");
    }

    #[test]
    fn zero_and_hundred_are_exact() {
        for id in users(200) {
            assert!(!is_selected(id, "2026Q4", 0));
            assert!(is_selected(id, "2026Q4", 100));
        }
    }

    #[test]
    fn about_the_requested_share_is_selected() {
        let selected = users(10_000)
            .into_iter()
            .filter(|&id| is_selected(id, "2026Q4", 30))
            .count();
        assert!((2_700..=3_300).contains(&selected), "{selected} of 10 000");
    }

    #[test]
    fn the_draw_is_stable_and_differs_between_quarters() {
        let ids = users(1_000);
        let draw =
            |q: &str| -> Vec<bool> { ids.iter().map(|&id| is_selected(id, q, 50)).collect() };
        assert_eq!(draw("2026Q4"), draw("2026Q4"));
        assert_ne!(draw("2026Q4"), draw("2027Q1"));
    }
}
