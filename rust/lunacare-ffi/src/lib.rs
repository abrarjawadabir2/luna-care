#![deny(unsafe_op_in_unsafe_fn)]
//! Minimal native C ABI around the completely safe lunacare-core crate.
//!
//! Exporting fixed symbol names is an explicitly unsafe linker attribute in
//! modern Rust. It is confined to this dedicated shim. All inputs and outputs
//! are plain C-compatible integers; there are no pointers, allocations, or
//! unsafe blocks crossing the FFI boundary.
//!
//! Host-OS builds do not constitute Android JNI, iOS or web integration.

use lunacare_core::{cycle_day, days_between, predicted_next_period, CalendarDate, CycleSettings};

pub const INVALID_DAY_RESULT: i32 = i32::MIN;

/// Encode a Gregorian date as YYYYMMDD; return i32::MIN for invalid input.
///
/// # Native-safety contract
/// Symbol names must remain unique within the final linked binary.
/// This function cannot dereference memory or panic on malformed dates.
#[unsafe(no_mangle)]
pub extern "C" fn lunacare_days_between_yyyymmdd(start: u32, end: u32) -> i32 {
    match (
        CalendarDate::from_yyyymmdd(start),
        CalendarDate::from_yyyymmdd(end),
    ) {
        (Ok(a), Ok(b)) => days_between(a, b) as i32,
        _ => INVALID_DAY_RESULT,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn lunacare_cycle_day_yyyymmdd(start: u32, today: u32) -> i32 {
    match (
        CalendarDate::from_yyyymmdd(start),
        CalendarDate::from_yyyymmdd(today),
    ) {
        (Ok(a), Ok(b)) => cycle_day(a, b).map_or(INVALID_DAY_RESULT, |n| n as i32),
        _ => INVALID_DAY_RESULT,
    }
}

/// Returns YYYYMMDD or 0 on invalid input or date overflow.
#[unsafe(no_mangle)]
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

/// Returns 1 for valid settings, 0 otherwise.
#[unsafe(no_mangle)]
pub extern "C" fn lunacare_valid_cycle_settings(cycle_days: i32, period_days: i32) -> i32 {
    match (u16::try_from(cycle_days), u16::try_from(period_days)) {
        (Ok(cycle), Ok(period)) if CycleSettings::new(cycle, period).is_ok() => 1,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scalar_abi_matches_safe_core() {
        assert_eq!(lunacare_days_between_yyyymmdd(20261201, 20261204), 3);
        assert_eq!(lunacare_next_period_yyyymmdd(20261117, 28, 5), 20261215);
        assert_eq!(lunacare_cycle_day_yyyymmdd(20261201, 20261201), 1);
        assert_eq!(lunacare_valid_cycle_settings(28, 5), 1);
    }

    #[test]
    fn invalid_input_has_explicit_sentinels() {
        assert_eq!(
            lunacare_days_between_yyyymmdd(20260230, 20261204),
            INVALID_DAY_RESULT
        );
        assert_eq!(
            lunacare_cycle_day_yyyymmdd(20261205, 20261204),
            INVALID_DAY_RESULT
        );
        assert_eq!(lunacare_next_period_yyyymmdd(20260230, 28, 5), 0);
        assert_eq!(lunacare_next_period_yyyymmdd(20261117, 0, 5), 0);
        assert_eq!(lunacare_valid_cycle_settings(-1, 5), 0);
        assert_eq!(lunacare_valid_cycle_settings(28, 29), 0);
        assert_eq!(
            lunacare_days_between_yyyymmdd(u32::MAX, 20261204),
            INVALID_DAY_RESULT
        );
    }
}
