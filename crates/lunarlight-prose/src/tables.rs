//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the bound, the default
//! thresholds, every name of a kind, a style and a pattern, and each list a
//! reader tells a token by.

use lunarlight_testkit::every;
use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::address::OPAQUE_SCHEMES;
use crate::classes::CLASS_MARKS;
use crate::mime::MIME_TYPES;
use crate::number::MOST_UNIT_LETTERS;
use crate::path::{MOST_EXTENSION, PATH_MARKS};
use crate::pattern::{
    ICU_CORE, ICU_LETTERS, PHP_CORE, PHP_LETTERS, PRINTF_CONVERSIONS, STRFTIME_CONVERSIONS,
};
use crate::regex::{REGEX_FLAGS, REGEX_META, REGEX_SIGNALS};
use crate::{Kind, MOST_READ, PatternKind, Style, Thresholds};

#[test]
fn the_tables_are_the_constants() {
    let kinds = every!(
        Kind: Prose,
        Url,
        Email,
        Path,
        Identifier(Style::Snake),
        CssClasses,
        Number,
        Color,
        Pattern(PatternKind::Date),
        Mime,
        Regex,
        Symbol,
        Blank,
        Other
    );
    let styles = every!(Style: Snake, Screaming, Kebab, Camel, Pascal, Dotted);
    let patterns = every!(PatternKind: Date, Printf);
    let thresholds = Thresholds::new();
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "CLASS_MARKS": CLASS_MARKS,
            "MOST_EXTENSION": MOST_EXTENSION,
            "ICU_CORE": ICU_CORE,
            "ICU_LETTERS": ICU_LETTERS,
            "KINDS": kinds.map(Kind::name),
            "MIME_TYPES": MIME_TYPES,
            "OPAQUE_SCHEMES": OPAQUE_SCHEMES,
            "PATH_MARKS": PATH_MARKS,
            "PATTERNS": patterns.map(PatternKind::name),
            "PHP_CORE": PHP_CORE,
            "PHP_LETTERS": PHP_LETTERS,
            "PRINTF_CONVERSIONS": PRINTF_CONVERSIONS,
            "MOST_READ": MOST_READ,
            "REGEX_FLAGS": REGEX_FLAGS,
            "REGEX_META": REGEX_META,
            "REGEX_SIGNALS": REGEX_SIGNALS,
            "STRFTIME_CONVERSIONS": STRFTIME_CONVERSIONS,
            "STYLES": styles.map(Style::name),
            "THRESHOLDS": {
                "least_letter_share": thresholds.least_letter_share,
                "least_letters": thresholds.least_letters,
                "least_words": thresholds.least_words,
            },
            "MOST_UNIT_LETTERS": MOST_UNIT_LETTERS,
        }))
        .unwrap();
}
