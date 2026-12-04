#![forbid(unsafe_code)]
//! Portable, allocation-light Gregorian calendar and cycle estimates.
//!
//! This crate has **no Android, server, database or network dependencies**.
//! The estimates are personal tracking heuristics, NOT ovulation detection,
//! contraception guidance or medical advice.
//!
//! All input validation is explicit. Invalid dates never become "today" and
//! invalid cycle lengths never silently become default values.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CycleError {
    InvalidDate,
    DateOutOfRange,
    InvalidCycleSettings,
    FutureStartDate,
    InvalidCycleDay,
}

impl fmt::Display for CycleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidDate => "date must be a real Gregorian YYYY-MM-DD date",
            Self::DateOutOfRange => "date is outside the supported years 0001 through 9999",
            Self::InvalidCycleSettings => "cycle must be 1..365 days and period 1..cycle days",
            Self::FutureStartDate => "recorded period start is after the selected date",
            Self::InvalidCycleDay => "cycle day is outside the validated range",
        };
        f.write_str(message)
    }
}

impl std::error::Error for CycleError {}

/// A strictly validated proleptic Gregorian calendar date.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CalendarDate {
    pub year: u16,
    pub month: u8,
    pub day: u8,
}

impl CalendarDate {
    pub fn new(year: u16, month: u8, day: u8) -> Result<Self, CycleError> {
        if !(1..=9999).contains(&year) || !(1..=12).contains(&month) {
            return Err(CycleError::InvalidDate);
        }
        let days_in_month = match month {
            2 if Self::is_leap_year(year) => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        };
        if day == 0 || day > days_in_month {
            return Err(CycleError::InvalidDate);
        }
        Ok(Self { year, month, day })
    }

    pub fn parse_iso(date: &str) -> Result<Self, CycleError> {
        let bytes = date.as_bytes();
        if bytes.len() != 10
            || bytes[4] != b'-'
            || bytes[7] != b'-'
            || !bytes
                .iter()
                .enumerate()
                .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
        {
            return Err(CycleError::InvalidDate);
        }
        // ASCII validation above ensures all boundaries are UTF-8 boundaries.
        let year = date[0..4].parse().map_err(|_| CycleError::InvalidDate)?;
        let month = date[5..7].parse().map_err(|_| CycleError::InvalidDate)?;
        let day = date[8..10].parse().map_err(|_| CycleError::InvalidDate)?;
        Self::new(year, month, day)
    }

    #[must_use]
    pub fn is_leap_year(year: u16) -> bool {
        year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
    }

    /// Days since 1970-01-01. Integer-only; no timezone or locale dependence.
    #[must_use]
    pub fn day_number(self) -> i64 {
        // Howard Hinnant's days_from_civil algorithm, limited to validated dates.
        let year = i64::from(self.year) - i64::from(self.month <= 2);
        let era = if year >= 0 { year } else { year - 399 } / 400;
        let yoe = year - era * 400;
        let month = i64::from(self.month);
        let mp = month + if month > 2 { -3 } else { 9 };
        let doy = (153 * mp + 2) / 5 + i64::from(self.day) - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    pub fn from_day_number(number: i64) -> Result<Self, CycleError> {
        let min = Self::new(1, 1, 1)?.day_number();
        let max = Self::new(9999, 12, 31)?.day_number();
        if !(min..=max).contains(&number) {
            return Err(CycleError::DateOutOfRange);
        }

        // Inverse of days_from_civil. Bounds above prevent arithmetic overflow.
        let z = number + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
        let mut year = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = doy - (153 * mp + 2) / 5 + 1;
        let month = mp + if mp < 10 { 3 } else { -9 };
        if month <= 2 {
            year += 1;
        }
        Self::new(year as u16, month as u8, day as u8)
    }

    pub fn add_days(self, offset: i64) -> Result<Self, CycleError> {
        self.day_number()
            .checked_add(offset)
            .ok_or(CycleError::DateOutOfRange)
            .and_then(Self::from_day_number)
    }

    #[must_use]
    pub fn to_yyyymmdd(self) -> u32 {
        u32::from(self.year) * 10_000 + u32::from(self.month) * 100 + u32::from(self.day)
    }

    pub fn from_yyyymmdd(encoded: u32) -> Result<Self, CycleError> {
        let year = encoded / 10_000;
        if !(1..=9999).contains(&year) {
            return Err(CycleError::InvalidDate);
        }
        Self::new(
            (year as u16),
            ((encoded / 100) % 100) as u8,
            (encoded % 100) as u8,
        )
    }
}

impl fmt::Display for CalendarDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CycleSettings {
    pub cycle_days: u16,
    pub period_days: u16,
}

impl CycleSettings {
    pub fn new(cycle_days: u16, period_days: u16) -> Result<Self, CycleError> {
        if !(1..=365).contains(&cycle_days) || period_days == 0 || period_days > cycle_days {
            return Err(CycleError::InvalidCycleSettings);
        }
        Ok(Self {
            cycle_days,
            period_days,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaseEstimate {
    Menstrual,
    Follicular,
    MidCycle,
    Luteal,
}

impl PhaseEstimate {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Menstrual => "Menstrual Phase",
            Self::Follicular => "Follicular Phase",
            Self::MidCycle => "Ovulatory Phase",
            Self::Luteal => "Luteal Phase",
        }
    }
}

pub fn days_between(start: CalendarDate, end: CalendarDate) -> i64 {
    end.day_number() - start.day_number()
}

pub fn cycle_day(start: CalendarDate, today: CalendarDate) -> Result<u32, CycleError> {
    let elapsed = days_between(start, today);
    if elapsed < 0 {
        return Err(CycleError::FutureStartDate);
    }
    // The supported date range contains < 3.7 million days.
    Ok(elapsed as u32 + 1)
}

pub fn predicted_next_period(
    start: CalendarDate,
    settings: CycleSettings,
) -> Result<CalendarDate, CycleError> {
    start.add_days(i64::from(settings.cycle_days))
}

/// A broad, informational phase estimate from entered cycle length.
/// Do not use this to infer fertility or support contraceptive decisions.
pub fn estimated_phase(day: u32, settings: CycleSettings) -> Result<PhaseEstimate, CycleError> {
    if day == 0 || day > u32::from(settings.cycle_days) {
        return Err(CycleError::InvalidCycleDay);
    }
    let midpoint = u32::from(settings.cycle_days / 2);
    Ok(if day <= u32::from(settings.period_days) {
        PhaseEstimate::Menstrual
    } else if day >= midpoint.saturating_sub(1) && day <= midpoint + 1 {
        PhaseEstimate::MidCycle
    } else if day < midpoint.saturating_sub(1) {
        PhaseEstimate::Follicular
    } else {
        PhaseEstimate::Luteal
    })
}

// Scalar-only C ABI permits future Swift/C/JNI wrappers with no pointers,
// implicit ownership transfers or heap allocations across the boundary.
// It does NOT package this library into Android or iOS by itself.
// Invalid-input sentinel for day arithmetic: i32::MIN; for dates: 0.
pub const INVALID_DAY_RESULT: i32 = i32::MIN;

#[no_mangle]
pub extern "C" fn lunacare_days_between_yyyymmdd(start: u32, end: u32) -> i32 {
    match (
        CalendarDate::from_yyyymmdd(start),
        CalendarDate::from_yyyymmdd(end),
    ) {
        (Ok(a), Ok(b)) => days_between(a, b) as i32,
        _ => INVALID_DAY_RESULT,
    }
}

#[no_mangle]
pub extern "C" fn lunacare_cycle_day_yyyymmdd(start: u32, today: u32) -> i32 {
    match (
        CalendarDate::from_yyyymmdd(start),
        CalendarDate::from_yyyymmdd(today),
    ) {
        (Ok(a), Ok(b)) => cycle_day(a, b).map_or(INVALID_DAY_RESULT, |n| n as i32),
        _ => INVALID_DAY_RESULT,
    }
}

#[no_mangle]
pub extern "C" fn lunacare_next_period_yyyymmdd(
    start: u32,
    cycle_days: u16,
    period_days: u16,
) -> u32 {
    match (
        CalendarDate::from_yyyymmdd(start),
        CycleSettings::new(cycle_days, period_days),
    ) {
        (Ok(date), Ok(settings)) => {
            predicted_next_period(date, settings).map_or(0, CalendarDate::to_yyyymmdd)
        }
        _ => 0,
    }
}

#[no_mangle]
pub extern "C" fn lunacare_valid_cycle_settings(cycle_days: i32, period_days: i32) -> i32 {
    match (u16::try_from(cycle_days), u16::try_from(period_days)) {
        (Ok(cycle), Ok(period)) if CycleSettings::new(cycle, period).is_ok() => 1,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn d(s: &str) -> CalendarDate {
        CalendarDate::parse_iso(s).expect("known-valid test date")
    }

    #[test]
    fn validates_calendar_dates_including_century_leap_years() {
        assert!(CalendarDate::parse_iso("2000-02-29").is_ok());
        assert!(CalendarDate::parse_iso("2028-02-29").is_ok());
        for invalid in [
            "",
            "2026-02-30",
            "1900-02-29",
            "2027-02-29",
            "0000-01-01",
            "9999-13-01",
            "2026-00-10",
            "2026-01-00",
            "2026-1-01",
            "2026-12-1",
            "2026/12/01",
            "hello",
            "2026-１２-01",
        ] {
            assert_eq!(
                CalendarDate::parse_iso(invalid),
                Err(CycleError::InvalidDate),
                "{invalid}"
            );
        }
    }

    #[test]
    fn epoch_and_leap_day_arithmetic() {
        assert_eq!(d("1970-01-01").day_number(), 0);
        assert_eq!(days_between(d("2028-02-28"), d("2028-03-01")), 2);
        assert_eq!(d("2028-02-28").add_days(1).unwrap(), d("2028-02-29"));
        assert_eq!(d("2026-01-01").add_days(-1).unwrap(), d("2025-12-31"));
        assert_eq!(days_between(d("2026-12-05"), d("2026-12-04")), -1);
    }

    #[test]
    fn round_trips_across_supported_calendar_range() {
        for year in [1, 4, 100, 400, 1600, 1900, 1970, 2000, 2026, 2400, 9999] {
            for month in 1..=12 {
                let date = CalendarDate::new(year, month, 1).unwrap();
                assert_eq!(
                    CalendarDate::from_day_number(date.day_number()).unwrap(),
                    date
                );
                let last_day = CalendarDate::new(year, month, 28).unwrap();
                assert_eq!(
                    CalendarDate::from_day_number(last_day.day_number()).unwrap(),
                    last_day
                );
            }
        }
        assert_eq!(
            CalendarDate::from_day_number(d("0001-01-01").day_number() - 1),
            Err(CycleError::DateOutOfRange)
        );
        assert_eq!(d("9999-12-31").add_days(1), Err(CycleError::DateOutOfRange));
        assert_eq!(
            d("0001-01-01").add_days(-1),
            Err(CycleError::DateOutOfRange)
        );
        assert_eq!(
            d("2026-01-01").add_days(i64::MAX),
            Err(CycleError::DateOutOfRange)
        );
    }

    #[test]
    fn validates_cycle_lengths_and_rejects_silent_defaults() {
        assert_eq!(CycleSettings::new(28, 5).unwrap().cycle_days, 28);
        for (c, p) in [(0, 5), (366, 5), (28, 0), (28, 29)] {
            assert_eq!(
                CycleSettings::new(c, p),
                Err(CycleError::InvalidCycleSettings)
            );
        }
    }

    #[test]
    fn predicted_period_and_cycle_day() {
        let settings = CycleSettings::new(28, 5).unwrap();
        assert_eq!(
            predicted_next_period(d("2026-11-17"), settings).unwrap(),
            d("2026-12-15")
        );
        assert_eq!(cycle_day(d("2026-12-01"), d("2026-12-01")), Ok(1));
        assert_eq!(
            cycle_day(d("2026-12-05"), d("2026-12-04")),
            Err(CycleError::FutureStartDate)
        );
    }

    #[test]
    fn phase_estimates_are_not_for_out_of_range_dates() {
        let settings = CycleSettings::new(28, 5).unwrap();
        assert_eq!(estimated_phase(2, settings), Ok(PhaseEstimate::Menstrual));
        assert_eq!(estimated_phase(8, settings), Ok(PhaseEstimate::Follicular));
        assert_eq!(estimated_phase(14, settings), Ok(PhaseEstimate::MidCycle));
        assert_eq!(estimated_phase(22, settings), Ok(PhaseEstimate::Luteal));
        assert_eq!(
            estimated_phase(0, settings),
            Err(CycleError::InvalidCycleDay)
        );
        assert_eq!(
            estimated_phase(29, settings),
            Err(CycleError::InvalidCycleDay)
        );
    }

    #[test]
    fn scalar_abi_rejects_invalid_values_and_matches_core() {
        assert_eq!(lunacare_days_between_yyyymmdd(20261201, 20261204), 3);
        assert_eq!(
            lunacare_days_between_yyyymmdd(20260230, 20261204),
            INVALID_DAY_RESULT
        );
        assert_eq!(
            lunacare_cycle_day_yyyymmdd(20261205, 20261204),
            INVALID_DAY_RESULT
        );
        assert_eq!(lunacare_next_period_yyyymmdd(20261117, 28, 5), 20261215);
        assert_eq!(lunacare_next_period_yyyymmdd(20260230, 28, 5), 0);
        assert_eq!(lunacare_valid_cycle_settings(28, 5), 1);
        assert_eq!(lunacare_valid_cycle_settings(-1, 5), 0);
        assert_eq!(lunacare_valid_cycle_settings(28, 29), 0);
        assert_eq!(
            CalendarDate::from_yyyymmdd(u32::MAX),
            Err(CycleError::InvalidDate)
        );
    }
}
