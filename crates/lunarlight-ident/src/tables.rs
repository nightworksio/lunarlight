//! The bounds, the tables and the kinds the twins in other languages hold
//! themselves to, written into `tables.json` for their tests to read: each
//! kind with what it says, so a refusal reads the same in every language.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::email::{ATEXT, HIDDEN};
use crate::{
    Country, Dialling, GTIN_LENGTHS, IBAN_LENGTHS, Kind, MOST_BYTES, MOST_PREFIX_DIGITS,
    PHONE_SEPARATORS, POSTCODE_UNISSUED, Phone, Restricted, SEPARATORS, SPACES, Scheme,
    TRUNK_DIGIT,
};

#[test]
fn the_tables_are_the_constants() {
    let kinds = Kind::ALL.map(|kind| json!([kind.name(), kind.to_string()]));
    let schemes =
        Scheme::ALL.map(|scheme| json!([scheme.name(), scheme.called(), scheme.to_string()]));
    let countries = Country::ALL.map(|country| json!([country.prefix(), country.iso()]));
    let plan = Dialling::new(1).unwrap();
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "ATEXT": ATEXT,
            "COUNTRIES": countries,
            "EXIT": plan.exit_prefix(),
            "GTIN_LENGTHS": GTIN_LENGTHS,
            "HIDDEN": HIDDEN.map(|(first, last)| [u32::from(first), u32::from(last)]),
            "IBAN_LENGTHS": IBAN_LENGTHS.map(|(code, length)| json!([code, length])).to_vec(),
            "KINDS": kinds,
            "LEAST_PHONE_DIGITS": Phone::LEAST_DIGITS,
            "MOST_BYTES": MOST_BYTES,
            "MOST_PHONE_DIGITS": Phone::MOST_DIGITS,
            "MOST_PREFIX_DIGITS": MOST_PREFIX_DIGITS,
            "PHONE_SEPARATORS": PHONE_SEPARATORS.map(String::from),
            "POSTCODE_UNISSUED": POSTCODE_UNISSUED,
            "RESTRICTED": [Restricted::Region.name(), Restricted::Company.name()],
            "SCHEMES": schemes,
            "SEPARATORS": SEPARATORS.map(String::from),
            "SPACES": SPACES.map(String::from),
            "TRUNK": plan.trunk_prefix(),
            "TRUNK_DIGIT": TRUNK_DIGIT,
        }))
        .unwrap();
}
