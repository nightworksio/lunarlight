//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: every bound, every name and
//! the measuring function.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::bidi::DESTROYED;
use crate::cdp::{HELD, KEYS, MOST_REACHED};
use crate::page::SIGNATURE;
use crate::{
    ACT, CLOSE, FIND, HIGHLIGHT, HOSTS, LEAST_SCALE, Limits, MARGIN, MARKER, MOST_COORDINATE,
    MOST_ELEMENTS, MOST_MARGIN, MOST_MARKER, MOST_NAME, MOST_PAGES, MOST_SCALE, MOST_SELECTOR,
    MOST_SIDE, MOST_STEPS, MOST_TEXTS, MOST_URL, POLL, Place, Protocol, Reason, SCALE, SCRIPT,
    Skipped, VIEWPORT, WITHIN, WORLD, Wait,
};

#[test]
fn the_tables_are_the_constants() {
    let limits = Limits::new();
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "ACT": ACT,
            "CLOSE": CLOSE,
            "DESTROYED": DESTROYED,
            "FIND": FIND,
            "HELD": HELD,
            "HIGHLIGHT": HIGHLIGHT,
            "HOSTS": HOSTS,
            "KEYS": KEYS,
            "LEAST_SCALE": LEAST_SCALE,
            "LIMITS": { "bytes": limits.most_bytes(), "depth": limits.most_depth() },
            "MARGIN": MARGIN,
            "MARKER": MARKER,
            "MOST_COORDINATE": MOST_COORDINATE,
            "MOST_ELEMENTS": MOST_ELEMENTS,
            "MOST_MARGIN": MOST_MARGIN,
            "MOST_MARKER": MOST_MARKER,
            "MOST_NAME": MOST_NAME,
            "MOST_PAGES": MOST_PAGES,
            "MOST_REACHED": MOST_REACHED,
            "MOST_SCALE": MOST_SCALE,
            "MOST_SELECTOR": MOST_SELECTOR,
            "MOST_SIDE": MOST_SIDE,
            "MOST_STEPS": MOST_STEPS,
            "MOST_TEXTS": MOST_TEXTS,
            "MOST_URL": MOST_URL,
            "PLACES": Place::ALL.map(Place::name),
            "POLL": u64::try_from(POLL.as_millis()).unwrap(),
            "PROTOCOLS": Protocol::ALL.map(Protocol::name),
            "REASONS": Reason::ALL
                .iter()
                .map(|reason| json!([reason.name(), reason.to_string()]))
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
