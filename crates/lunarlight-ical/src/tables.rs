//! The bounds and the kinds the twins in other languages hold themselves
//! to, written into `tables.json` for their tests to read: each kind with
//! what it says, so a refusal reads the same in every language.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::days::CYCLE;
use crate::walk::{MOST_STEPS_OF_AN_EXPANSION, MOST_TIMES, MOST_TIMES_OF_AN_EXPANSION};
use crate::{
    Kind, Limits, MOST_FIRINGS, MOST_FIRINGS_TRIED, MOST_LINE_OCTETS, MOST_OCCURRENCES,
    MOST_VALUES_OF_A_PROPERTY, MOST_ZONE_NAME_BYTES,
};

#[test]
fn the_tables_are_the_constants() {
    let kinds = [
        Kind::TooLarge { most: 0 },
        Kind::LineTooLong { most: 0 },
        Kind::TooManyComponents { most: 0 },
        Kind::TooManyProperties { most: 0 },
        Kind::TooManyParams { most: 0 },
        Kind::TooDeep { most: 0 },
        Kind::NotText,
        Kind::Syntax,
        Kind::Unclosed,
        Kind::Mismatched,
        Kind::Outside,
        Kind::Empty,
        Kind::NotCalendar,
        Kind::Several,
        Kind::Value,
        Kind::EndAndDuration,
        Kind::Zone,
        Kind::Year,
        Kind::Name,
        Kind::Control,
        Kind::Recurrence,
        Kind::CutShort,
    ]
    .map(|kind| json!([kind.name(), kind.to_string()]));
    let limits = Limits::new();
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "KINDS": kinds,
            "MOST_BYTES": limits.most_bytes(),
            "MOST_COMPONENTS": limits.most_components(),
            "MOST_DAYS_EXAMINED": CYCLE,
            "MOST_DEPTH": limits.most_depth(),
            "MOST_FIRINGS": MOST_FIRINGS,
            "MOST_FIRINGS_TRIED": MOST_FIRINGS_TRIED,
            "MOST_LINE_BYTES": limits.most_line_bytes(),
            "MOST_LINE_OCTETS": MOST_LINE_OCTETS,
            "MOST_OCCURRENCES": MOST_OCCURRENCES,
            "MOST_PARAMS": limits.most_params(),
            "MOST_PROPERTIES": limits.most_properties(),
            "MOST_STEPS_OF_AN_EXPANSION": MOST_STEPS_OF_AN_EXPANSION,
            "MOST_TIMES_OF_AN_EXPANSION": MOST_TIMES_OF_AN_EXPANSION,
            "MOST_TIMES_OF_A_RULE": MOST_TIMES,
            "MOST_VALUES_OF_A_PROPERTY": MOST_VALUES_OF_A_PROPERTY,
            "MOST_ZONE_NAME_BYTES": MOST_ZONE_NAME_BYTES,
        }))
        .unwrap();
}
