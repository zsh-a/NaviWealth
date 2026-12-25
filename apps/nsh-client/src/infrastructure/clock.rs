//! Local time: the device's time zone as the platform names it, the
//! current calendar day (advancing at midnight), and times as people read
//! them.

use jiff::{
    Timestamp, ZonedDateTime,
    civil::Date,
    tz::{Offset, TimeZone},
};
use navi_finance::{currency::Currency, market};
use nsh_core::prelude::*;
use std::time::Duration;

use navi_health::{meal::Day, recognition::Lang};

/// The time zone named `name`: an IANA zone, or an offset zone such as
/// Android's `GMT+08:00`; else the system's, else UTC.
pub fn parse_zone(name: &str) -> TimeZone {
    if let Ok(zone) = TimeZone::get(name) {
        return zone;
    }
    if let Some(offset) = parse_offset(name) {
        return TimeZone::fixed(offset);
    }
    TimeZone::try_system().unwrap_or(TimeZone::UTC)
}

/// `GMT+08:00`, `UTC-5`, `GMT+0530` as an offset.
fn parse_offset(name: &str) -> Option<Offset> {
    let rest = name
        .strip_prefix("GMT")
        .or_else(|| name.strip_prefix("UTC"))?;
    if rest.is_empty() {
        return Some(Offset::UTC);
    }
    let (sign, digits) = match rest.as_bytes().first()? {
        b'+' => (1, &rest[1..]),
        b'-' => (-1, &rest[1..]),
        _ => return None,
    };
    let digits: String = digits.chars().filter(char::is_ascii_digit).collect();
    let (hours, minutes) = match digits.len() {
        1 | 2 => (digits.parse::<i32>().ok()?, 0),
        3 | 4 => {
            let split = digits.len() - 2;
            (digits[..split].parse().ok()?, digits[split..].parse().ok()?)
        }
        _ => return None,
    };
    if hours > 14 || minutes > 59 {
        return None;
    }
    Offset::from_seconds(sign * (hours * 3600 + minutes * 60)).ok()
}

/// The device's zone (tracked where it is read).
pub fn zone() -> TimeZone {
    parse_zone(locale_settings().time_zone.as_str())
}

/// Now, in Unix milliseconds (the engine's clock: manual in tests).
pub fn now_ms() -> i64 {
    nsh_core::time::unix_ms() as i64
}

/// `ms` in the device's zone.
pub fn zoned(ms: i64) -> ZonedDateTime {
    Timestamp::from_millisecond(ms)
        .unwrap_or(Timestamp::UNIX_EPOCH)
        .to_zoned_datetime(zone())
}

/// The local day of `ms`.
pub fn day_of(ms: i64) -> Day {
    Day(zoned(ms).date())
}

/// The local hour and minute of `ms`.
pub fn hour_minute(ms: i64) -> (u8, u8) {
    let time = zoned(ms);
    (time.hour() as u8, time.minute() as u8)
}

/// `ms` as a time of day: `12:40`, or `12:40 PM` where 12-hour time is
/// the user's setting.
pub fn time_label(ms: i64) -> String {
    let (hour, minute) = hour_minute(ms);
    clock_time(hour, minute)
}

pub fn occurrence_label(occurrence: navi_health::meal::Occurrence, logged: i64) -> String {
    occurrence
        .time(|| zoned(logged).time())
        .map(|t| clock_time(t.hour() as u8, t.minute() as u8))
        .unwrap_or_else(|| "—".into())
}

pub fn transaction_time(entry: &navi_finance::journal::Transaction) -> String {
    if entry.time_unknown {
        "—".into()
    } else {
        clock_time(entry.at.hour() as u8, entry.at.minute() as u8)
    }
}

/// A wall-clock time in the user's 12- or 24-hour preference.
pub fn clock_time(hour: u8, minute: u8) -> String {
    format_time(
        hour,
        minute,
        locale_settings().hour_cycle.twelve_hour(),
        crate::i18n::s().lang,
    )
}

fn format_time(hour: u8, minute: u8, twelve_hour: bool, lang: Lang) -> String {
    if !twelve_hour {
        return format!("{hour:02}:{minute:02}");
    }
    let displayed = if hour.is_multiple_of(12) {
        12
    } else {
        hour % 12
    };
    match lang {
        Lang::En => format!(
            "{displayed}:{minute:02} {}",
            if hour < 12 { "AM" } else { "PM" }
        ),
        Lang::Zh => {
            let period = match hour {
                0..=5 => "凌晨",
                6..=11 => "上午",
                12 => "中午",
                13..=17 => "下午",
                _ => "晚上",
            };
            format!("{period}{displayed}:{minute:02}")
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
struct CurrentDay(Day);

impl Default for CurrentDay {
    fn default() -> Self {
        CurrentDay(day_of(now_ms()))
    }
}

/// Today in the device's zone (tracked where it is read).
pub fn today() -> Day {
    global::<CurrentDay>().get().0
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct MarketDays {
    new_york: Date,
    east_asia: Date,
}

impl MarketDays {
    fn at(ms: i64) -> Self {
        let now = Timestamp::from_millisecond(ms).unwrap_or(Timestamp::UNIX_EPOCH);
        Self {
            new_york: market::trading_date(now, Currency::USD.code()),
            east_asia: market::trading_date(now, Currency::CNY.code()),
        }
    }

    pub(crate) fn for_currency(self, currency: Currency) -> Date {
        match currency {
            Currency::USD => self.new_york,
            Currency::CNY | Currency::HKD => self.east_asia,
        }
    }
}

impl Default for MarketDays {
    fn default() -> Self {
        Self::at(now_ms())
    }
}

pub(crate) fn market_days() -> MarketDays {
    global::<MarketDays>().get()
}

/// The existing foreground clock also wakes deferred local observations.
/// It never schedules a background alarm or a model request.
#[derive(Clone, Copy, PartialEq)]
struct ForegroundTime(i64);

impl Default for ForegroundTime {
    fn default() -> Self {
        Self(now_ms())
    }
}

pub(crate) fn foreground_ms() -> i64 {
    global::<ForegroundTime>().get().0
}

/// Refresh the device and market dates on resume and at day boundaries.
fn tick() {
    let now = now_ms();
    batch(|| {
        global::<CurrentDay>().set(CurrentDay(day_of(now)));
        global::<ForegroundTime>().set(ForegroundTime(now));
        global::<MarketDays>().set(MarketDays::at(now));
    });
}

// NSH reports timezone changes, but a manual clock adjustment within the
// same zone may not change LocaleSettings. Bound that case's refresh delay.
const CLOCK_RECHECK: Duration = Duration::from_secs(15 * 60);

fn next_check(now: Timestamp, device_zone: &TimeZone) -> Duration {
    let zones = [
        device_zone.clone(),
        parse_zone("America/New_York"),
        TimeZone::fixed(Offset::from_hours(8).expect("fixed offset")),
    ];
    zones
        .into_iter()
        .filter_map(|zone| {
            let next = now
                .to_zoned_datetime(zone)
                .tomorrow()
                .ok()?
                .start_of_day()
                .ok()?;
            let ms = next.timestamp().as_millisecond() - now.as_millisecond();
            (ms > 0).then(|| Duration::from_millis(ms as u64))
        })
        .fold(CLOCK_RECHECK, Duration::min)
}

/// No date polling in the background. Resuming or changing the device zone
/// reanchors the timer, including across daylight-saving transitions.
pub fn start() {
    effect(|| {
        if lifecycle() != nsh_core::platform::Lifecycle::Active {
            return;
        }
        let device_zone = zone();
        untracked(tick);
        let task = spawn(async move {
            loop {
                let now = Timestamp::from_millisecond(now_ms()).unwrap_or(Timestamp::UNIX_EPOCH);
                timer(next_check(now, &device_zone)).await;
                untracked(tick);
            }
        });
        cleanup(move || task.cancel());
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offset_zones_parse() {
        assert_eq!(
            parse_offset("GMT+08:00"),
            Offset::from_seconds(8 * 3600).ok()
        );
        assert_eq!(parse_offset("UTC-5"), Offset::from_seconds(-5 * 3600).ok());
        assert_eq!(parse_offset("GMT+0530"), Offset::from_seconds(19800).ok());
        assert_eq!(parse_offset("GMT"), Some(Offset::UTC));
        assert_eq!(parse_offset("GMT+25"), None);
        assert_eq!(parse_offset("Asia/Shanghai"), None);
    }

    #[test]
    fn named_zones_resolve() {
        let zone = parse_zone("Asia/Shanghai");
        let noon_utc = Timestamp::from_second(1_762_948_800).unwrap(); // 2025-11-12 12:00 UTC
        assert_eq!(noon_utc.to_zoned_datetime(zone).hour(), 20);
        let fixed = parse_zone("GMT+08:00");
        assert_eq!(noon_utc.to_zoned_datetime(fixed).hour(), 20);
    }

    #[test]
    fn times_read_in_both_cycles() {
        assert_eq!(format_time(9, 5, false, Lang::En), "09:05");
        assert_eq!(format_time(0, 30, true, Lang::En), "12:30 AM");
        assert_eq!(format_time(13, 0, true, Lang::En), "1:00 PM");
        assert_eq!(format_time(0, 30, true, Lang::Zh), "凌晨12:30");
        assert_eq!(format_time(12, 0, true, Lang::Zh), "中午12:00");
        assert_eq!(format_time(19, 9, true, Lang::Zh), "晚上7:09");
        assert_eq!(format_time(21, 8, false, Lang::Zh), "21:08");
    }

    #[test]
    fn date_timer_stops_at_device_or_market_midnight() {
        let utc = TimeZone::UTC;
        let before_east_asia: Timestamp = "2026-12-10T15:59:59Z".parse().unwrap();
        assert_eq!(next_check(before_east_asia, &utc), Duration::from_secs(1));
        let before_new_york: Timestamp = "2026-07-10T03:59:58Z".parse().unwrap();
        assert_eq!(next_check(before_new_york, &utc), Duration::from_secs(2));
        let before_device: Timestamp = "2026-12-10T23:59:57Z".parse().unwrap();
        assert_eq!(next_check(before_device, &utc), Duration::from_secs(3));
        let midday: Timestamp = "2026-12-10T12:00:00Z".parse().unwrap();
        assert_eq!(next_check(midday, &utc), CLOCK_RECHECK);
    }

    #[component]
    fn DateProbe() -> impl IntoElement {
        start();
        text(|| today().to_string())
    }

    #[test]
    fn foreground_date_rolls_over_and_background_waits_for_resume() -> Result<(), String> {
        use nsh_core::{platform::Lifecycle, time::Clock};
        use nsh_engine::{EngineConfig, Root};
        use nsh_testing::Headless;

        let at: Timestamp = "2026-12-10T15:58:00Z".parse().unwrap();
        let mut config = EngineConfig::new(Root::of::<DateProbe>());
        config.clock = Clock::manual(
            std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(at.as_second() as u64),
        );
        let mut app = Headless::start(config).unwrap();
        app.set_environment("Shanghai", |e| {
            e.locale_settings.time_zone =
                nsh_core::platform::TimeZone::parse("Asia/Shanghai").unwrap();
        })?;
        app.wait_for("2026-12-10")?;
        app.fast_forward(Duration::from_secs(120))?;
        app.wait_for("2026-12-11")?;
        app.set_environment("background", |e| e.lifecycle = Lifecycle::Background)?;
        app.fast_forward(Duration::from_secs(24 * 3600))?;
        assert!(app.shows("2026-12-11"));
        app.set_environment("resume", |e| e.lifecycle = Lifecycle::Active)?;
        app.wait_for("2026-12-12")?;
        Ok(())
    }

    #[test]
    fn manual_wall_clock_change_reconciles_on_foreground_fallback() -> Result<(), String> {
        use nsh_core::time::Clock;
        use nsh_engine::{EngineConfig, Root};
        use nsh_testing::Headless;

        let at: Timestamp = "2026-12-10T12:00:00Z".parse().unwrap();
        let start = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(at.as_second() as u64);
        let mut config = EngineConfig::new(Root::of::<DateProbe>());
        config.clock = Clock::manual(start);
        let mut app = Headless::start(config).unwrap();
        app.set_environment("UTC", |e| {
            e.locale_settings.time_zone = nsh_core::platform::TimeZone::parse("UTC").unwrap();
        })?;
        app.wait_for("2026-12-10")?;
        // A clock adjustment, unlike elapsed time, does not advance timers.
        app.set_system_time(start + Duration::from_secs(24 * 3600))?;
        app.fast_forward(CLOCK_RECHECK)?;
        app.wait_for("2026-12-11")?;
        Ok(())
    }
}
