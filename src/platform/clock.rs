//! The local date and time, from `libc::localtime_r`.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// A calendar date in the local time zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalDate {
    pub year: i32,
    /// 1 to 12.
    pub month: u32,
    /// 1 to 31.
    pub day: u32,
}

impl LocalDate {
    /// The date as `YYYY-MM-DD`, the form of a TOML local date.
    pub fn iso(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// A date and time of day in the local time zone, to the minute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalDateTime {
    pub date: LocalDate,
    /// 0 to 23.
    pub hour: u8,
    /// 0 to 59.
    pub minute: u8,
}

/// The local time of `time`, from `libc::localtime_r`; `None` if it fails.
fn local_tm(time: libc::time_t) -> Option<libc::tm> {
    // SAFETY: `localtime_r` only reads the time and writes to the `tm` it is given, both
    // living on this stack frame.
    unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&time, &mut tm).is_null() {
            return None;
        }
        Some(tm)
    }
}

/// The local time now; `None` if the system cannot tell.
fn local_now() -> Option<(libc::time_t, libc::tm)> {
    // SAFETY: `time` accepts a null pointer.
    let now = unsafe { libc::time(std::ptr::null_mut()) };
    Some((now, local_tm(now)?))
}

/// The date of `tm`.
fn date_of(tm: &libc::tm) -> Option<LocalDate> {
    Some(LocalDate {
        year: tm.tm_year.checked_add(1900)?,
        month: u32::try_from(tm.tm_mon + 1).ok()?,
        day: u32::try_from(tm.tm_mday).ok()?,
    })
}

/// The local date and time of `time`; `None` before 1970 or if the system cannot tell.
pub fn local_datetime(time: SystemTime) -> Option<LocalDateTime> {
    let seconds = time.duration_since(UNIX_EPOCH).ok()?.as_secs();
    let tm = local_tm(libc::time_t::try_from(seconds).ok()?)?;
    Some(LocalDateTime {
        date: date_of(&tm)?,
        hour: u8::try_from(tm.tm_hour).ok()?,
        minute: u8::try_from(tm.tm_min).ok()?,
    })
}

/// The local date today; `None` if the system cannot tell.
pub fn local_date() -> Option<LocalDate> {
    let (_, tm) = local_now()?;
    date_of(&tm)
}

/// Time left until the next local midnight, daylight saving changes included.
pub fn until_midnight() -> Option<Duration> {
    let (now, mut tm) = local_now()?;
    tm.tm_mday += 1;
    tm.tm_hour = 0;
    tm.tm_min = 0;
    tm.tm_sec = 0;
    // Let `mktime` tell whether daylight saving time is in effect at midnight.
    tm.tm_isdst = -1;
    // SAFETY: `mktime` only reads and normalizes the `tm` it is given.
    let midnight = unsafe { libc::mktime(&mut tm) };
    if midnight == -1 {
        return None;
    }
    Some(Duration::from_secs(
        u64::try_from(midnight - now).ok()?.max(1),
    ))
}

#[cfg(test)]
mod tests;
