//! The bounds, the markers and the names the twins in other languages hold
//! themselves to, written into `tables.json` for their tests to read: each
//! kind with what it says, so a refusal reads the same in every language.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{
    ConflictKind, Kind, Limits, MARKER_BASE, MARKER_END, MARKER_OURS, MARKER_THEIRS, Side, Version,
};

/// The name of the digest the vectors of `keyed/digest/` are judged by: a
/// text's digest is the text up to its first [`DIGEST_CUT`], or all of it
/// where it has none. It is no digest anybody keeps, and stands for one in
/// every language's tests: two texts that start with the same word have
/// the same digest, which a vector needs to show a judge at work.
const DIGEST: &str = "first-word";

/// Where the digest of a text ends.
const DIGEST_CUT: &str = " ";

#[test]
fn the_tables_are_the_constants() {
    let kinds = [
        Kind::TooManyLines { most: 0 },
        Kind::TooManyEdits { most: 0 },
    ]
    .map(|kind| json!([kind.name(), kind.to_string()]));
    let conflicts = [
        ConflictKind::BothEdited,
        ConflictKind::EditedAndDeleted {
            deleted: Side::Ours,
        },
        ConflictKind::BothAdded,
    ]
    .map(ConflictKind::name);
    let limits = Limits::new();
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "CONFLICTS": conflicts,
            "DIGEST": DIGEST,
            "DIGEST_CUT": DIGEST_CUT,
            "KINDS": kinds,
            "LIMITS": {
                "edits": limits.most_edits(),
                "lines": limits.most_lines(),
            },
            "MARKERS": [MARKER_OURS, MARKER_BASE, MARKER_THEIRS, MARKER_END],
            "SIDES": Side::ALL.map(Side::name),
            "VERSIONS": Version::ALL.map(Version::name),
        }))
        .unwrap();
}
