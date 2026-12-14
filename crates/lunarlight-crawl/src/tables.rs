//! The bounds and the kinds the twins in other languages hold themselves
//! to, written into `tables.json` for their tests to read: each kind with
//! what it says, so a refusal reads the same in every language.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{
    IMAGE_NAMESPACE, Kind, Limits, MOST_CRAWL_DELAY_SECONDS, MOST_DEPTH, MOST_ENTRIES,
    MOST_IMAGES, MOST_SITEMAP_BYTES, NAMESPACE, WriteError,
};

#[test]
fn the_tables_are_the_constants() {
    let kinds = [
        Kind::TooLarge { limit: 0 },
        Kind::Encoding,
        Kind::Xml(lunarlight_xml::Kind::Syntax),
        Kind::TooDeep { limit: 0 },
        Kind::NotASitemap,
        Kind::TooMany { limit: 0 },
    ]
    .map(|kind| json!([kind.name(), kind.to_string()]));
    let written = [
        WriteError::Unwritable { entry: 0 },
        WriteError::TooMany { limit: 0 },
        WriteError::TooLarge { limit: 0 },
    ]
    .map(|error| error.kind());
    let limits = Limits::new();
    assert_eq!(limits.most_sitemap_bytes(), MOST_SITEMAP_BYTES);
    assert_eq!(limits.most_entries(), MOST_ENTRIES);
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "IMAGE_NAMESPACE": IMAGE_NAMESPACE,
            "KINDS": kinds,
            "MOST_BYTES": limits.most_bytes(),
            "MOST_CRAWL_DELAY_SECONDS": MOST_CRAWL_DELAY_SECONDS,
            "MOST_DEPTH": MOST_DEPTH,
            "MOST_ENTRIES": MOST_ENTRIES,
            "MOST_IMAGES": MOST_IMAGES,
            "MOST_PATH_BYTES": limits.most_path_bytes(),
            "MOST_RULES": limits.most_rules(),
            "MOST_RULE_BYTES": limits.most_rule_bytes(),
            "MOST_SITEMAP_BYTES": MOST_SITEMAP_BYTES,
            "MOST_STEPS": limits.most_steps(),
            "MOST_WILDCARDS": limits.most_wildcards(),
            "NAMESPACE": NAMESPACE,
            "WRITE_KINDS": written,
        }))
        .unwrap();
}
