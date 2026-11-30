//! Market calendar and session status for DSE / CSE.
//!
//! Hours and the holiday list are centralised in this module and the embedded
//! `assets/holidays.toml` so the calendar can be updated without touching UI code.

use std::sync::OnceLock;

use chrono::{Datelike, Timelike};
use chrono_tz::Asia::Dhaka;
use serde::Deserialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarketStatus {
    Open,
    PreOpen,
    Closed,
    Holiday,
}

impl MarketStatus {
    pub fn label(self) -> &'static str {
        match self {
            MarketStatus::Open => "OPEN",
            MarketStatus::PreOpen => "PRE-OPEN",
            MarketStatus::Closed => "CLOSED",
            MarketStatus::Holiday => "HOLIDAY",
        }
    }
}

const HOLIDAY_ASSET: &str = include_str!("../../../assets/holidays.toml");

#[derive(Debug, Deserialize)]
struct HolidayFile {
    recurring: Vec<String>,
    dates: Vec<String>,
}

#[derive(Debug, Default)]
struct Holidays {
    recurring: Vec<(u32, u32)>,
    dates: Vec<(u32, u32, u32)>,
}

static HOLIDAYS: OnceLock<Holidays> = OnceLock::new();

fn holidays() -> &'static Holidays {
    HOLIDAYS.get_or_init(|| {
        let file: HolidayFile = toml::from_str(HOLIDAY_ASSET).unwrap_or(HolidayFile {
            recurring: vec![],
            dates: vec![],
        });
        let parse_md = |s: &str| -> Option<(u32, u32)> {
            let mut parts = s.split('-');
            Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
        };
        Holidays {
            recurring: file.recurring.iter().filter_map(|s| parse_md(s)).collect(),
            dates: file
                .dates
                .iter()
                .filter_map(|s| {
                    let mut parts = s.split('-');
                    Some((
                        parts.next()?.parse().ok()?,
                        parts.next()?.parse().ok()?,
                        parts.next()?.parse().ok()?,
                    ))
                })
                .collect(),
        }
    })
}

pub fn is_holiday(month: u32, day: u32) -> bool {
    holidays().recurring.contains(&(month, day))
}

/// Check a full date, including one-off entries from the holiday file.
pub fn is_holiday_date(year: i32, month: u32, day: u32) -> bool {
    is_holiday(month, day) || holidays().dates.contains(&(year as u32, month, day))
}

pub fn status_now() -> MarketStatus {
    let now = chrono::Utc::now().with_timezone(&Dhaka);
    let weekday = now.weekday().num_days_from_monday();
    if weekday >= 5 || is_holiday_date(now.year(), now.month(), now.day()) {
        return MarketStatus::Holiday;
    }
    let minutes = now.hour() * 60 + now.minute();
    if ((9 * 60 + 30)..(10 * 60)).contains(&minutes) {
        MarketStatus::PreOpen
    } else if ((10 * 60)..(14 * 60 + 30)).contains(&minutes) {
        MarketStatus::Open
    } else {
        MarketStatus::Closed
    }
}

/// Dhaka wall-clock timestamp, e.g. "Sun 29 Nov 11:42 BST".
pub fn dhaka_stamp() -> String {
    let now = chrono::Utc::now().with_timezone(&Dhaka);
    let month = match now.month() {
        1 => "Jan",
        2 => "Feb",
        3 => "Mar",
        4 => "Apr",
        5 => "May",
        6 => "Jun",
        7 => "Jul",
        8 => "Aug",
        9 => "Sep",
        10 => "Oct",
        11 => "Nov",
        12 => "Dec",
        _ => "???",
    };
    let day = match now.weekday() {
        chrono::Weekday::Sun => "Sun",
        chrono::Weekday::Mon => "Mon",
        chrono::Weekday::Tue => "Tue",
        chrono::Weekday::Wed => "Wed",
        chrono::Weekday::Thu => "Thu",
        chrono::Weekday::Fri => "Fri",
        chrono::Weekday::Sat => "Sat",
    };
    format!(
        "{} {} {} {:02}:{:02} BST",
        day,
        now.day(),
        month,
        now.hour(),
        now.minute()
    )
}

pub fn now_utc() -> chrono::DateTime<chrono::Utc> {
    chrono::Utc::now()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holiday_calendar_is_loaded() {
        assert!(is_holiday(12, 16));
        assert!(is_holiday_date(2026, 11, 20));
        assert!(!is_holiday_date(2027, 11, 20));
        assert!(!is_holiday(11, 29));
    }
}
