//! What the tests share: a tracer on a clock they set and random bytes
//! they choose, and the export it writes, read back.

use jiff::Timestamp;
use lunarlight_redact::Redactor;
use lunarlight_secret::Secret;
use lunarlight_testkit::{FakeClock, FakeRandom};
use serde_json::Value as Json;

use crate::export::{Endpoint, Export};
use crate::tracer::{Tracer, Tracing};

/// Where the tests' spans are sent.
pub(crate) const COLLECTOR: &str = "https://collector.example/v1/traces";

/// The instant `seconds` after 2026-12-14T09:00:00Z.
pub(crate) fn at(seconds: i64) -> Timestamp {
    Timestamp::from_second(seconds.checked_add(1_797_238_800).unwrap()).unwrap()
}

/// The tracing of the service `notes`, sent to [`COLLECTOR`], through a
/// redactor of the rules that ship.
pub(crate) fn tracing() -> Tracing {
    Tracing::new(
        "notes",
        Endpoint::new(COLLECTOR),
        Redactor::builder().build().unwrap(),
    )
}

/// The same tracing, its collector let in by a bearer token.
pub(crate) fn guarded() -> Tracing {
    Tracing::new(
        "notes",
        Endpoint::new(COLLECTOR).header("authorization", Secret::new("Bearer hunter2".to_owned())),
        Redactor::builder().build().unwrap(),
    )
}

/// The tracer `tracing` starts on a clock at [`at`]`(0)` and `random`, and
/// the clock.
pub(crate) fn started(tracing: Tracing, random: FakeRandom) -> (Tracer, FakeClock) {
    let clock = FakeClock::at(at(0));
    (tracing.start(clock.clone(), random), clock)
}

/// A tracer of [`tracing`] on random bytes that never run out, and its
/// clock.
pub(crate) fn tracer() -> (Tracer, FakeClock) {
    started(tracing(), FakeRandom::seeded(1))
}

/// What `export` sends, read as JSON.
pub(crate) fn sent(export: &Export) -> Json {
    serde_json::from_slice(&export.request().body).unwrap()
}

/// The spans `export` sends, each read as JSON.
pub(crate) fn spans(export: &Export) -> Vec<Json> {
    let sent = sent(export);
    sent["resourceSpans"][0]["scopeSpans"][0]["spans"]
        .as_array()
        .unwrap()
        .clone()
}
