//! The computer's local time, for the pack header.
//!
//! The date is the user's local time. The time zone is the name the computer
//! reports, such as a region and a city. If that name cannot be read, the
//! header uses the offset from UTC instead, such as `+09:00`.

use chrono::{Datelike, Local, Timelike};

use crate::pack::LocalStamp;

pub(crate) fn local_stamp_now() -> LocalStamp {
    let now = Local::now();
    let timezone_name = match iana_time_zone::get_timezone() {
        Ok(name) if usable_zone_name(&name) => name,
        _ => offset_label(now.offset().local_minus_utc()),
    };
    LocalStamp {
        year: now.year(),
        month: now.month() as u8,
        day: now.day() as u8,
        hour: now.hour() as u8,
        minute: now.minute() as u8,
        timezone_name,
    }
}

fn usable_zone_name(name: &str) -> bool {
    !name.is_empty() && !name.chars().any(is_line_break)
}

fn is_line_break(ch: char) -> bool {
    ch == '\n' || ch == '\r'
}

fn offset_label(seconds_east: i32) -> String {
    let sign = if seconds_east < 0 { '-' } else { '+' };
    let abs = seconds_east.unsigned_abs();
    let hours = (abs / 3600) as u8;
    let minutes = ((abs % 3600) / 60) as u8;
    let mut out = String::new();
    out.push(sign);
    out.push_str(&two_digits(hours));
    out.push(':');
    out.push_str(&two_digits(minutes));
    out
}

fn two_digits(value: u8) -> String {
    let mut text = value.to_string();
    if text.len() == 1 {
        text.insert(0, '0');
    }
    text
}
