//! What is due, decided from the clock and what has already run. Pure, so it can be tested
//! at, before and after the scheduled time without waiting for it.

use chrono::{NaiveDate, NaiveDateTime, NaiveTime, TimeDelta};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Due {
    pub collect: bool,
    pub brief: bool,
}

/// What the schedule has to know about earlier runs. Times are local.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Past {
    pub last_collect: Option<NaiveDateTime>,
    pub last_brief_day: Option<NaiveDate>,
    /// Attempts at today's brief that did not produce one, and when the last one was.
    pub failed_today: u32,
    pub last_attempt: Option<NaiveDateTime>,
}

/// After this many failed attempts at a day's brief, Envoy stops trying until asked.
pub const MAX_ATTEMPTS: u32 = 3;

/// `HH:MM` as a time of day; 07:30 when it cannot be read.
pub fn time_of(text: &str) -> NaiveTime {
    NaiveTime::parse_from_str(text.trim(), "%H:%M").unwrap_or_else(|_| NaiveTime::from_hms_opt(7, 30, 0).unwrap())
}

/// Collection is due when the interval since the last one has passed. The brief is due when today
/// has none and the time of day has been reached, which also covers a morning that was slept
/// through; after a failed attempt it waits 15 minutes, then an hour, then gives up for the day.
pub fn due(now: NaiveDateTime, brief_time: NaiveTime, every_min: u32, past: &Past) -> Due {
    let collect = match past.last_collect {
        None => true,
        Some(last) => now - last >= TimeDelta::minutes(i64::from(every_min.max(15))) || last > now,
    };
    let wait = match past.failed_today {
        0 => TimeDelta::zero(),
        1 => TimeDelta::minutes(15),
        _ => TimeDelta::hours(1),
    };
    let waited = past.last_attempt.is_none_or(|last| now - last >= wait || last > now);
    let brief = past.last_brief_day != Some(now.date())
        && now.time() >= brief_time
        && past.failed_today < MAX_ATTEMPTS
        && waited;
    Due { collect, brief }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(day: u32, h: u32, m: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, day).unwrap().and_hms_opt(h, m, 0).unwrap()
    }

    #[test]
    fn brief_is_due_once_a_day_from_its_time_on() {
        let time = time_of("07:30");
        let mut past =
            Past { last_collect: Some(at(15, 7, 0)), last_brief_day: Some(at(14, 0, 0).date()), ..Past::default() };
        assert!(!due(at(15, 7, 29), time, 180, &past).brief, "before the time");
        assert!(due(at(15, 7, 30), time, 180, &past).brief, "at the time");
        assert!(due(at(15, 22, 0), time, 180, &past).brief, "woken late the same day");
        past.last_brief_day = Some(at(15, 0, 0).date());
        assert!(!due(at(15, 22, 0), time, 180, &past).brief, "already made today");
        assert!(!due(at(16, 0, 10), time, 180, &past).brief, "after midnight, before the time");
        assert!(due(at(18, 9, 0), time, 180, &past).brief, "after two missed days");
        assert!(due(at(15, 9, 0), time, 180, &Past::default()).brief, "never made");
    }

    #[test]
    fn failed_attempts_back_off_and_then_stop() {
        let time = time_of("07:30");
        let mut past = Past { failed_today: 1, last_attempt: Some(at(15, 8, 0)), ..Past::default() };
        assert!(!due(at(15, 8, 10), time, 180, &past).brief);
        assert!(due(at(15, 8, 15), time, 180, &past).brief);
        past.failed_today = 2;
        assert!(!due(at(15, 8, 45), time, 180, &past).brief);
        assert!(due(at(15, 9, 0), time, 180, &past).brief);
        past.failed_today = 3;
        assert!(!due(at(15, 23, 0), time, 180, &past).brief);
    }

    #[test]
    fn collection_follows_its_interval() {
        let time = time_of("07:30");
        let past =
            Past { last_collect: Some(at(15, 9, 0)), last_brief_day: Some(at(15, 0, 0).date()), ..Past::default() };
        assert!(!due(at(15, 11, 59), time, 180, &past).collect);
        assert!(due(at(15, 12, 0), time, 180, &past).collect);
        assert!(due(at(15, 9, 0), time, 180, &Past::default()).collect, "never collected");
        assert!(due(at(14, 9, 0), time, 180, &past).collect, "clock went backwards");
        assert_eq!(time_of("nonsense"), time_of("07:30"));
    }
}
