//! The bounds, the units and the kinds the twins in other languages hold
//! themselves to, written into `tables.json` for their tests to read: each
//! kind with what it says, so a refusal reads the same in every language.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::time::{self, MOST_DECIMAL_BYTES, MOST_MILLISECONDS};
use crate::{Error, MOST_BYTES, MOST_FRACTION_DIGITS, MOST_PLACES, MOST_TEXT_BYTES, Places, Unit};

#[test]
fn the_tables_are_the_constants() {
    let kinds = [
        Error::Empty,
        Error::TooLong,
        Error::Number,
        Error::Places,
        Error::PartialByte,
        Error::Unit { meant: None },
        Error::Ambiguous,
        Error::TooLarge,
    ]
    .map(|kind| json!([kind.kind(), kind.to_string()]));
    // A count of bytes is written as a decimal text, which no reader of
    // JSON holds as a number of 53 bits.
    let units = Unit::ALL.map(|unit| json!([unit.name(), unit.bytes().to_string()]));
    let time_kinds = [
        time::Error::Empty,
        time::Error::TooLong,
        time::Error::Number,
        time::Error::Unit { meant: None },
        time::Error::Ambiguous,
        time::Error::TooLarge,
        time::Error::Rate,
        time::Error::Zero,
        time::Error::TooMany,
    ]
    .map(|kind| json!([kind.kind(), kind.to_string()]));
    let time_units = time::Unit::ALL.map(|unit| json!([unit.name(), unit.milliseconds()]));
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "KINDS": kinds,
            // What follows the words of `unit` where it names the symbol it
            // meant, with `{meant}` for the symbol.
            "MEANT": Error::meant_says("{meant}"),
            "MOST_BYTES": MOST_BYTES.to_string(),
            "MOST_FRACTION_DIGITS": MOST_FRACTION_DIGITS,
            "MOST_PLACES": MOST_PLACES,
            "MOST_TEXT_BYTES": MOST_TEXT_BYTES,
            "PLACES": Places::default().get(),
            // Lengths of time and rates, which a JSON number holds whole:
            // the most milliseconds is 2⁵³ − 1.
            "TIME": {
                "KINDS": time_kinds,
                "MOST_DECIMAL_BYTES": MOST_DECIMAL_BYTES,
                "MOST_MILLISECONDS": MOST_MILLISECONDS,
                "UNITS": time_units,
            },
            "UNITS": units,
        }))
        .unwrap();
}
