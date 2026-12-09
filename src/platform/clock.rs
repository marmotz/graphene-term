//! The local date and time, from `libc::localtime_r`.

use std::time::Duration;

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

/// The local time now, from `libc::localtime_r`; `None` if it fails.
fn local_now() -> Option<(libc::time_t, libc::tm)> {
    // SAFETY: `time` accepts a null pointer, and `localtime_r` only writes to the `tm`
    // it is given, which lives on this stack frame.
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&now, &mut tm).is_null() {
            return None;
        }
        Some((now, tm))
    }
}

/// The local date today; `None` if the system cannot tell.
pub fn local_date() -> Option<LocalDate> {
    let (_, tm) = local_now()?;
    Some(LocalDate {
        year: tm.tm_year.checked_add(1900)?,
        month: u32::try_from(tm.tm_mon + 1).ok()?,
        day: u32::try_from(tm.tm_mday).ok()?,
    })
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
mod tests {
    use super::*;

    #[test]
    fn the_date_is_written_as_a_toml_local_date() {
        let date = LocalDate {
            year: 2026,
            month: 3,
            day: 7,
        };
        assert_eq!(date.iso(), "2026-03-07");
    }

    #[test]
    fn today_is_a_plausible_date() {
        let date = local_date().expect("the local date is known");
        assert!(date.year >= 2024);
        assert!((1..=12).contains(&date.month));
        assert!((1..=31).contains(&date.day));
    }

    #[test]
    fn midnight_is_less_than_a_day_and_a_bit_away() {
        let left = until_midnight().expect("the local time is known");
        assert!(left <= Duration::from_secs(25 * 3600));
    }
}
