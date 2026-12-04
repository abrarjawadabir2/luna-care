//! Small cross-platform CLI for checking the portable Rust core without Android.
//!
//! Examples:
//!   cargo run --release --bin lunacare-cycle -- days-between 2026-12-01 2026-12-04
//!   cargo run --release --bin lunacare-cycle -- predict 2026-11-17 28 5

use lunacare_core::{cycle_day, days_between, predicted_next_period, CalendarDate, CycleSettings};
use std::process::ExitCode;

fn usage() {
    eprintln!("Usage: lunacare-cycle days-between <start YYYY-MM-DD> <end YYYY-MM-DD>");
    eprintln!("       lunacare-cycle cycle-day <start YYYY-MM-DD> <today YYYY-MM-DD>");
    eprintln!("       lunacare-cycle predict <start YYYY-MM-DD> <cycle-days> <period-days>");
}

fn run(args: &[String]) -> Result<String, Box<dyn std::error::Error>> {
    match args {
        [command, start, end] if command == "days-between" => {
            let start = CalendarDate::parse_iso(start)?;
            let end = CalendarDate::parse_iso(end)?;
            Ok(days_between(start, end).to_string())
        }
        [command, start, today] if command == "cycle-day" => {
            let start = CalendarDate::parse_iso(start)?;
            let today = CalendarDate::parse_iso(today)?;
            Ok(cycle_day(start, today)?.to_string())
        }
        [command, start, cycle_days, period_days] if command == "predict" => {
            let start = CalendarDate::parse_iso(start)?;
            let cycle_days = cycle_days.parse()?;
            let period_days = period_days.parse()?;
            let settings = CycleSettings::new(cycle_days, period_days)?;
            Ok(predicted_next_period(start, settings)?.to_string())
        }
        _ => Err("unsupported command or wrong number of arguments".into()),
    }
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(result) => {
            println!("{result}");
            ExitCode::SUCCESS
        }
        Err(err) => {
            usage();
            eprintln!("Error: {err}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::run;

    #[test]
    fn smoke_test_cli() {
        let args = ["days-between", "2026-12-01", "2026-12-04"]
            .map(str::to_string);
        assert_eq!(run(&args).unwrap(), "3");
        let args = ["predict", "2026-11-17", "28", "5"].map(str::to_string);
        assert_eq!(run(&args).unwrap(), "2026-12-15");
    }

    #[test]
    fn invalid_cli_arguments_fail() {
        let args = ["predict", "2026-02-30", "28", "5"].map(str::to_string);
        assert!(run(&args).is_err());
        assert!(run(&[]).is_err());
    }
}
