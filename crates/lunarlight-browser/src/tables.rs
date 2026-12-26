//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: every bound, every name and
//! the measuring function.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::bidi::DESTROYED;
use crate::cdp::{HELD, KEYS, MOST_REACHED};
use crate::page::SIGNATURE;
use crate::{
    CLOSE, LEAST_SCALE, Limits, MARKER, MOST_COORDINATE, MOST_ELEMENTS, MOST_MARKER, MOST_NAME,
    MOST_PAGES, MOST_SCALE, MOST_SIDE, MOST_URL, Protocol, Reason, SCALE, SCRIPT, Skipped,
    VIEWPORT, WITHIN, WORLD, Wait,
};

#[test]
fn the_tables_are_the_constants() {
    let limits = Limits::new();
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "CLOSE": CLOSE,
            "DESTROYED": DESTROYED,
            "HELD": HELD,
            "KEYS": KEYS,
            "LEAST_SCALE": LEAST_SCALE,
            "LIMITS": { "bytes": limits.most_bytes(), "depth": limits.most_depth() },
            "MARKER": MARKER,
            "MOST_COORDINATE": MOST_COORDINATE,
            "MOST_ELEMENTS": MOST_ELEMENTS,
            "MOST_MARKER": MOST_MARKER,
            "MOST_NAME": MOST_NAME,
            "MOST_PAGES": MOST_PAGES,
            "MOST_REACHED": MOST_REACHED,
            "MOST_SCALE": MOST_SCALE,
            "MOST_SIDE": MOST_SIDE,
            "MOST_URL": MOST_URL,
            "PROTOCOLS": Protocol::ALL.map(Protocol::name),
            "REASONS": Reason::ALL
                .iter()
                .map(|reason| json!([reason.name(), reason.says()]))
                .collect::<Vec<_>>(),
            "SCALE": SCALE,
            "SCRIPT": SCRIPT,
            "SIGNATURE": SIGNATURE,
            "SKIPPED": Skipped::ALL.map(Skipped::name),
            "VIEWPORT": [VIEWPORT.0, VIEWPORT.1],
            "WAITS": Wait::ALL
                .map(|wait| json!([wait.name(), wait.lifecycle(), wait.readiness()])),
            "WITHIN": u64::try_from(WITHIN.as_millis()).unwrap(),
            "WORLD": WORLD,
        }))
        .unwrap();
}
