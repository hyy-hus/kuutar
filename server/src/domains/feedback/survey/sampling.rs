//! When each user is asked. Everyone is asked, but not all at once: each user has a fixed
//! random offset within the spread period, counted from when the survey was switched on.
//! After an answer or a dismissal the next prompt comes once the cooldown has passed, so the
//! later rounds stay as staggered as the first.

use chrono::{DateTime, Duration, Utc};
use sha2::{Digest, Sha256};
use uuid::Uuid;

/// The survey settings that decide timing
#[derive(Debug, Clone, Copy)]
pub struct Schedule {
    /// None while the survey is off
    pub started_at: Option<DateTime<Utc>>,
    pub spread_days: i16,
    pub cooldown_days: i16,
}

/// The user's own random point within the spread, as a stable hash of their id
pub fn offset(user_id: Uuid, spread_days: i16) -> Duration {
    let minutes = i64::from(spread_days.max(0)) * 24 * 60;
    if minutes == 0 {
        return Duration::zero();
    }
    let digest = Sha256::digest(user_id.as_bytes());
    let mut first = [0u8; 8];
    first.copy_from_slice(&digest[..8]);
    Duration::minutes((u64::from_be_bytes(first) % minutes as u64) as i64)
}

/// When the user is next due to be asked; None while the survey is off
pub fn due_at(
    user_id: Uuid,
    schedule: Schedule,
    last_response: Option<DateTime<Utc>>,
) -> Option<DateTime<Utc>> {
    let started_at = schedule.started_at?;
    Some(match last_response {
        Some(at) => at + Duration::days(i64::from(schedule.cooldown_days)),
        None => started_at + offset(user_id, schedule.spread_days),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn users(n: u128) -> Vec<Uuid> {
        (1..=n).map(Uuid::from_u128).collect()
    }

    fn schedule(spread_days: i16) -> Schedule {
        Schedule {
            started_at: Some(Utc::now()),
            spread_days,
            cooldown_days: 90,
        }
    }

    #[test]
    fn nobody_is_due_while_the_survey_is_off() {
        let off = Schedule {
            started_at: None,
            ..schedule(30)
        };
        assert_eq!(due_at(Uuid::from_u128(1), off, None), None);
    }

    #[test]
    fn without_a_spread_everyone_is_due_at_once() {
        let s = schedule(0);
        for id in users(100) {
            assert_eq!(due_at(id, s, None), s.started_at);
        }
    }

    #[test]
    fn first_prompts_spread_evenly_and_stay_put() {
        let s = schedule(30);
        let start = s.started_at.unwrap();
        let mut per_ten_days = [0; 3];
        for id in users(3_000) {
            let due = due_at(id, s, None).unwrap();
            assert_eq!(due_at(id, s, None), Some(due), "stable");
            let after = due - start;
            assert!(after >= Duration::zero() && after < Duration::days(30));
            per_ten_days[(after.num_days() / 10) as usize] += 1;
        }
        for n in per_ten_days {
            assert!((850..=1_150).contains(&n), "{per_ten_days:?}");
        }
    }

    #[test]
    fn after_a_response_the_cooldown_decides() {
        let s = schedule(30);
        let answered = Utc::now() - Duration::days(10);
        assert_eq!(
            due_at(Uuid::from_u128(7), s, Some(answered)),
            Some(answered + Duration::days(90))
        );
    }
}
