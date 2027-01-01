//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the version of the report
//! format, every status in the order a summary counts them, the exit codes
//! a report is given, the most bytes of a step's summary, and what a check
//! that gave no answer in time is found to be.
//!
//! The file holds the limit of a step's summary, which the renderers for a
//! CI name, so it is checked where `ci` is on, as every test is run in CI.

#![cfg(feature = "ci")]

use lunarlight_testkit::every;
use lunarlight_testkit::tables::Tables;
use serde_json::{Value, json};

use crate::{ExitCodes, Markdown, Status, VERSION, messages};

#[test]
fn the_tables_are_the_constants() {
    // `ALL` is public, so it is held to the list that names every status.
    let statuses = every!(Status: Fail, Warn, Ok, Skip);
    assert_eq!(Status::ALL, statuses);
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "EXIT_CODES": {
                "FAILURES": codes(ExitCodes::FAILURES),
                "GRADED": codes(ExitCodes::GRADED),
            },
            "LATE": [
                messages::late_what(0_u8).to_string().replace(" 0 ", " {ms} "),
                messages::late_means().to_string(),
                messages::late_todo().to_string(),
            ],
            "STATUSES": statuses.map(Status::name),
            "STEP_SUMMARY": Markdown::STEP_SUMMARY,
            "VERSION": VERSION,
        }))
        .unwrap();
}

/// The code of a report with a failure, and of one with a warning and no
/// failure.
fn codes(codes: ExitCodes) -> Value {
    json!({ "fail": codes.fail, "warn": codes.warn })
}
