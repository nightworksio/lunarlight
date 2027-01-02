//! What the tests share: a redactor that takes a credential out as the
//! rules a redactor ships with do, so that this crate, which a redactor
//! stands above, is tested without one.

use std::borrow::Cow;

use lunarlight_testkit::FakeScrub;
use serde_json::Value as Json;

use crate::attribute::Scrub;

/// A redactor of the rules that ship: testkit's, whose port is another
/// type than this crate's own in a unit test, so this one hands it the
/// work.
pub(crate) struct Rules(FakeScrub);

impl Rules {
    /// The rules that ship, knowing no value of the application's.
    pub(crate) fn shipped() -> Self {
        Self(FakeScrub::shipped())
    }

    /// The rules that ship, knowing `value` too.
    pub(crate) fn knowing(value: &str) -> Self {
        Self(FakeScrub::knowing(value))
    }
}

impl Scrub for Rules {
    fn text<'t>(&self, text: &'t str) -> Cow<'t, str> {
        self.0.text(text)
    }

    fn value(&self, value: &mut Json) {
        self.0.value(value);
    }
}

/// Where the tests' spans are sent.
pub(crate) const COLLECTOR: &str = "https://collector.example/v1/traces";

/// The instant `seconds` after 2026-12-14T09:00:00Z.
pub(crate) fn at(seconds: i64) -> jiff::Timestamp {
    jiff::Timestamp::from_second(seconds.checked_add(1_797_238_800).unwrap()).unwrap()
}

/// The tracing of the service `notes`, sent to [`COLLECTOR`] as OTLP in
/// JSON, through a redactor of the rules that ship.
pub(crate) fn tracing() -> crate::Tracing {
    crate::Tracing::new("notes", crate::Endpoint::json(COLLECTOR), Rules::shipped())
}

/// The same tracing, its collector let in by a bearer token.
pub(crate) fn guarded() -> crate::Tracing {
    crate::Tracing::new(
        "notes",
        crate::Endpoint::json(COLLECTOR).header(
            "authorization",
            lunarlight_secret::Secret::new("Bearer hunter2".to_owned()),
        ),
        Rules::shipped(),
    )
}

/// The tracer `tracing` starts on a clock at [`at`]`(0)` and `random`, and
/// the clock.
pub(crate) fn started(
    tracing: crate::Tracing,
    random: lunarlight_testkit::FakeRandom,
) -> (crate::Tracer, lunarlight_testkit::StoppedClock) {
    let clock = lunarlight_testkit::StoppedClock::at(at(0));
    (tracing.start(clock.clone(), random), clock)
}

/// A tracer of [`tracing`] on random bytes that never run out, and its
/// clock.
pub(crate) fn tracer() -> (crate::Tracer, lunarlight_testkit::StoppedClock) {
    started(tracing(), lunarlight_testkit::FakeRandom::seeded(1))
}

/// What `export` sends, read as JSON.
pub(crate) fn sent(export: &crate::Export) -> Json {
    serde_json::from_slice(&export.request().body).unwrap()
}

/// The spans `export` sends, each read as JSON.
pub(crate) fn spans(export: &crate::Export) -> Vec<Json> {
    let sent = sent(export);
    sent["resourceSpans"][0]["scopeSpans"][0]["spans"]
        .as_array()
        .unwrap()
        .clone()
}
