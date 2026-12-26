//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the limits a file is read
//! within where its caller sets none, and how deep a PHP file's arrays and
//! an XML file's elements may be nested. A YAML file's are `lunarlight-yaml`'s, and a TOML file's
//! `lunarlight-toml`'s.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::Limits;

#[test]
fn the_tables_are_the_constants() {
    let limits = Limits::new();
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "LIMITS": { "bytes": limits.most_bytes(), "lines": limits.most_lines() },
            "PHP": { "depth": crate::php::MOST_DEPTH },
            "XML": { "depth": crate::xml::MOST_DEPTH },
        }))
        .unwrap();
}
