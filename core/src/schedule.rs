//! Scheduled agents (Pro): launch a command at set times, like a small cron inside the HUD.
//! Runs go through the launch queue, so `max_parallel` still applies. Times are local; runs
//! missed while the HUD was closed are skipped, not caught up.
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Schedule {
    pub name: String,
    pub cmd: String,
    pub dir: String,
    /// Local time of day, "HH:MM", when `every_mins` is 0.
    pub time: String,
    /// Repeat every N minutes from midnight (0 = once a day at `time`).
    pub every_mins: u32,
    /// Days it may run, 0 = Monday … 6 = Sunday. Empty = every day.
    pub days: Vec<u8>,
    /// Don't start another run while the last one is still going.
    pub skip_if_running: bool,
    pub enabled: bool,
}

impl Default for Schedule {
    fn default() -> Self {
        Schedule {
            name: String::new(),
            cmd: String::new(),
            dir: String::new(),
            time: "09:00".into(),
            every_mins: 0,
            days: vec![],
            skip_if_running: true,
            enabled: true,
        }
    }
}

pub const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// "HH:MM" as minutes after midnight.
pub fn parse_time(t: &str) -> Option<u32> {
    let (h, m) = t.trim().split_once(':')?;
    let (h, m): (u32, u32) = (h.trim().parse().ok()?, m.trim().parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// Local minutes since 1970 for a UTC time and the user's offset in seconds.
pub fn local_minute(ts: u64, offset: i64) -> i64 {
    (ts as i64 + offset).div_euclid(60)
}

/// Monday = 0 for a local minute (1 January 1970 was a Thursday).
pub fn weekday(minute: i64) -> u8 {
    (minute.div_euclid(1440) + 3).rem_euclid(7) as u8
}

impl Schedule {
    /// Whether it is meant to start at this local minute.
    pub fn at(&self, minute: i64) -> bool {
        if !self.enabled || self.cmd.trim().is_empty() {
            return false;
        }
        if !self.days.is_empty() && !self.days.contains(&weekday(minute)) {
            return false;
        }
        let of_day = minute.rem_euclid(1440) as u32;
        if self.every_mins > 0 {
            of_day.is_multiple_of(self.every_mins)
        } else {
            parse_time(&self.time) == Some(of_day)
        }
    }

    /// Whether it starts in (after, upto]. Gaps longer than two hours (a sleeping laptop)
    /// only look at the last two hours, so a wake-up doesn't fire a backlog.
    pub fn fires(&self, after: i64, upto: i64) -> bool {
        (after.max(upto - 120) + 1..=upto).any(|m| self.at(m))
    }

    /// A short description: "daily at 09:00", "every 30 min on Mon, Fri".
    pub fn describe(&self) -> String {
        let when = if self.every_mins > 0 {
            format!("every {} min", self.every_mins)
        } else {
            format!("at {}", self.time.trim())
        };
        if self.days.is_empty() {
            if self.every_mins > 0 {
                when
            } else {
                format!("daily {when}")
            }
        } else {
            let days: Vec<&str> = self
                .days
                .iter()
                .filter_map(|d| DAYS.get(*d as usize).copied())
                .collect();
            format!("{when} on {}", days.join(", "))
        }
    }

    pub fn label(&self) -> &str {
        if self.name.trim().is_empty() {
            self.cmd.trim()
        } else {
            self.name.trim()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MON: i64 = 4 * 1440; // 5 January 1970 was a Monday

    #[test]
    fn times_days_and_repeats() {
        assert_eq!(weekday(MON), 0);
        assert_eq!(weekday(MON + 6 * 1440 + 5), 6);
        assert_eq!(parse_time("9:05"), Some(545));
        assert_eq!(parse_time("24:00"), None);
        assert_eq!(parse_time("nine"), None);
        let daily = Schedule {
            cmd: "make report".into(),
            time: "09:00".into(),
            ..Default::default()
        };
        assert!(daily.at(MON + 540) && !daily.at(MON + 541));
        let weekdays = Schedule {
            days: vec![0, 1, 2, 3, 4],
            ..daily.clone()
        };
        assert!(weekdays.at(MON + 540) && !weekdays.at(MON + 5 * 1440 + 540)); // not Saturday
        let half_hour = Schedule {
            every_mins: 30,
            ..daily.clone()
        };
        assert!(half_hour.at(MON + 30) && half_hour.at(MON + 600) && !half_hour.at(MON + 615));
        assert!(
            !Schedule {
                enabled: false,
                ..daily.clone()
            }
            .at(MON + 540)
        );
        assert_eq!(daily.describe(), "daily at 09:00");
        assert_eq!(
            Schedule {
                days: vec![0, 4],
                ..half_hour.clone()
            }
            .describe(),
            "every 30 min on Mon, Fri"
        );
        assert_eq!(daily.label(), "make report");
    }

    #[test]
    fn fires_once_per_window_and_skips_a_backlog() {
        let daily = Schedule {
            cmd: "x".into(),
            time: "09:00".into(),
            ..Default::default()
        };
        assert!(daily.fires(MON + 539, MON + 540));
        assert!(!daily.fires(MON + 540, MON + 541)); // already past it
        assert!(daily.fires(MON + 530, MON + 545)); // a late tick still catches it
        assert!(!daily.fires(MON + 300, MON + 1000)); // woke up hours later: skipped
        assert_eq!(local_minute(3600, 5 * 3600), 360);
    }
}
