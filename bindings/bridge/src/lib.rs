//! Bindings: the engines of Lunarlight as one surface of JSON and bytes,
//! which every binding to a host that cannot call a crate is a layer over
//! (ADR-0017).
//!
//! What a binding can hand across differs by language: wasm-bindgen hands
//! over strings, bytes and numbers, a C ABI pointers and lengths, a WIT
//! world strings and lists. All of them hand over text and bytes, so this
//! surface takes JSON and bytes and answers JSON and bytes.
//!
//! A binding is then glue alone, and each language's package builds its own
//! typed values from what it is answered, in one place. A value of a host is
//! never read here, so what a host's value means is settled by its package,
//! the same way whichever binding it is handed to.
//!
//! # The surface
//!
//! An operation is a function, or a method of an object the surface hands
//! out where the engine has one worth keeping, such as a redactor made once
//! from its rules or a message read once: a binding keeps the object as a
//! handle.
//!
//! Each takes its request as JSON, whose shape its module's doc writes, and
//! bytes where the engine reads bytes, and answers JSON, bytes, a number or
//! another object. Each component is behind a feature of its name, so a
//! binding carries the components it chooses:
//!
//! - `cassette`: reading a cassette of recorded HTTP exchanges, scrubbing
//!   it, replaying it, and recording one through the host's own client,
//!   asked through the question loop, with the gate that hands over no
//!   recording that still holds a secret;
//! - `cloudevents`: an event as CloudEvents 1.0 writes one, read from JSON, a
//!   batch and HTTP, and written as each;
//! - `doctor`: a doctor's report, from what its checks found, and its seven
//!   renderings;
//! - `egress`: the address check, where a connection may be made by a
//!   policy, with the host's resolver asked through the question loop;
//! - `hls`: an HLS playlist read within limits, every address in it found
//!   and resolved, and the playlist written again with addresses replaced;
//! - `http`: byte ranges alone, a `Range` written and read, a
//!   `Content-Range` read, how a server answers a range, and what came back
//!   held to what was asked;
//! - `locale`: language tags, the ranges someone asks for,
//!   `Accept-Language`, and how systems spell a language;
//! - `messageformat`: reading, checking and writing translated messages,
//!   with the application's own functions asked through the question loop,
//!   the plural rules of a locale, and gettext's `Plural-Forms`; with
//!   `messageformat-dates`, `messageformat-lists` and
//!   `messageformat-numbers`, how a locale writes each, which a binding may
//!   leave out;
//! - `openid`: an `OpenID` Connect ID token, or a bearer token, checked
//!   against the rules a caller states, or screened against them with no
//!   key, and what a token that was checked says;
//! - `problem`: a problem's document and exit code, problems said once
//!   with how often they came, whether a code's declaration explains it,
//!   and how long a retry waits;
//! - `redact`: a redactor made from rules, its text, a batch of texts, a
//!   value and a stream, and the values learned while the process runs,
//!   the gate, the spellings of a value, the matching by shape, whether a
//!   name is one of a set of keys and whether it is one left as a reference
//!   beside it;
//! - `fast-patterns`: `redact`, whose patterns a module for WebAssembly
//!   searches some three times faster for about 130 KB more, as every other
//!   build does by itself. The default leaves it out;
//! - `schedule`: when a cron expression or an interval fires, and whether a
//!   quiet window of every day or of chosen days holds, in a zone read from
//!   its file; with `zones`, a zone by its name, from a time zone database
//!   a build may leave out;
//! - `secret`: a secret's value held as a handle, the one way a secret
//!   crosses the bridge either way: an operation's JSON names each it is
//!   handed by its place, and each credential it makes, a token or a code
//!   minted, a session's id or a value a redactor takes out or spells, is
//!   answered as one beside its JSON, so no credential crosses as text,
//!   whether it is a key, a token, a value a redactor knows or a header
//!   that carries one; and the hosts a secret is bound to, which are no
//!   secret, read as text;
//! - `session`: a session's id drawn from random bytes the host hands, its
//!   key, where it stands against its idle and absolute limits, and the
//!   check that a request which changes something came from the
//!   application's own pages;
//! - `statement`: detecting and reading a bank's export, and its
//!   self-check;
//! - `token`: a short signed token minted and read under a ring of keys,
//!   its hash, and one-time codes minted and held to their kept form;
//! - `trace`: a span's context read from a request and carried on, and a
//!   tracer, a meter and a logger that keep what they are told, each text
//!   through a redactor, until the host sends it to its collector as OTLP,
//!   with a meter's metrics written as Prometheus' text beside;
//! - `webauthn`: a passkey's registration and authentication, each begun
//!   with a challenge drawn from random bytes the host hands and finished
//!   against the ceremony it began;
//! - `webhook`: verifying a delivery or a pushed token, and accepting either
//!   once;
//! - `webhook-id-token`: `webhook` and `openid`, the token Microsoft's Bot
//!   Framework sends with an activity checked under `openid`'s rules, and
//!   an ID token taken once as a delivery is, which a binding that verifies
//!   vendors' deliveries leaves out;
//! - `webhook-sign`: `webhook`, and signing a delivery as its vendor would,
//!   which a binding that only verifies leaves out.
//!
//! # Failures
//!
//! A failure is a [`Failure`]: its kind, the name the vectors expect and
//! every language shares; its message, which names no secret it was given;
//! and, where an engine's error says more that a package builds its own
//! error from, its detail. [`Failure::json`] writes all three for a host
//! that is handed text alone. The surface has two kinds of its own, and
//! every other kind is an engine's:
//!
//! - `request`: what was handed in is not what the operation reads, and no
//!   engine was asked anything;
//! - `unanswered`: an engine waited for an answer no host is asked for,
//!   which is a fault of the surface and never the caller's.
//!
//! A failure of an engine's error that is said by a message of its catalog
//! carries what it said, as `said`: the message's id and its arguments, each
//! private one marked so. No JSON of the failure writes it, so a binding that
//! hands it on, as PHP's `said()` does, reads it from the failure itself.
//!
//! A host whose package lets a caller make an engine's refusal itself, as
//! PHP's constructors do, asks the component's `refused` for it by its kind
//! and what it is about, and is answered the kind, the message and the
//! detail the engine gives it: the words are the engine's alone.
//!
//! # Versions
//!
//! [`versions`] names the components a build carries, each with its
//! version, as JSON: `{ "redact": "0.1.0" }`. A package hands its work only
//! to a build that carries its component at the package's own version. A
//! TypeScript package answers with its own code otherwise; every other
//! package refuses the build.
//!
//! A part of a component that is a feature of its own is named beside it,
//! so a TypeScript package does that part with its own code where the
//! build leaves it out.
//!
//! # The question loop
//!
//! An engine may take a port that only the host can answer: a store asked
//! whether a delivery was seen before, an application's own functions
//! asked to write a value, a resolver asked what a name stands for, or a
//! client asked to send a request. A host that cannot be called back, as
//! a C caller or a module with no imports cannot, answers it in a loop
//! instead.
//!
//! An operation that may ask answers a [`Step`]: [`Step::Done`] with its
//! answer or its failure, or [`Step::Asks`] with a [`Task`], in a build
//! that carries a component that asks: `cassette`, `egress`,
//! `messageformat` or `webhook`. The task's [`Task::question`] is JSON that
//! names the port, the call of it, and what the call is given:
//!
//! ```text
//! { "port": "seen", "call": "insert", "id": "stripe:…", "until": "2026-01-01T00:05:00Z" }
//! ```
//!
//! The host asks its port, and hands what it answered to [`Task::answer`]
//! as `{ "ok": <answer> }`, or as `{ "error": "<kind>" }` where the port
//! refused or failed, and is handed the next step. Each module says what
//! its ports answer.
//!
//! A kind is written as the vectors write one, so no words of another
//! system cross with it: what a store says of its failure may name how it
//! is reached. An answer of another shape ends the operation as a
//! `request`. A host that can be called back runs the same loop, as the
//! wasm module does with the promises of a JavaScript store.
//!
//! An engine that awaits its port is suspended: its future stands where the
//! port's call stands, and goes on from there with the answer. An engine
//! whose port is not awaited, and whose operation has nothing to undo, is
//! run again from the start with every answer given so far, until it asks
//! nothing new. The host sees the same loop for both.
//!
//! A port that is read at once and never awaited, a clock, is no question:
//! a host that can be called back hands over a function that reads it, and
//! one that cannot tells the bridge the time before it calls in. The ports
//! of `crypto` are answered by its pure implementation, which answers at
//! once, so nothing the bridge checks or signs with asks the host.
//!
//! An instant crosses as whole milliseconds since the Unix epoch, in JSON as
//! `{ "milliseconds": 1800000000000 }`, so that no count of seconds is read
//! as one. A length of time is in whole seconds, unless its name says another
//! unit.
//!
//! # Vectors
//!
//! `tests/vectors` answers every vector of each component the bridge
//! carries through this surface on the host, as a binding over it hands
//! them across: each request written as JSON, each answer read back from
//! JSON, and each question answered by a host of the test's own, the
//! application's functions of the conformance suite among them. A binding
//! over the bridge is then glue alone, and answers as the bridge does.

// A build that carries no component that asks has no `Step` and no `Task`,
// so their names link to the list of what each feature carries.
#![cfg_attr(
    not(any(
        feature = "cassette",
        feature = "egress",
        feature = "messageformat",
        feature = "webhook"
    )),
    doc = "",
    doc = "[`Step`]: #the-surface",
    doc = "[`Step::Done`]: #the-surface",
    doc = "[`Step::Asks`]: #the-surface",
    doc = "[`Task`]: #the-surface",
    doc = "[`Task::question`]: #the-surface",
    doc = "[`Task::answer`]: #the-surface"
)]
#![forbid(unsafe_code)]
#![deny(clippy::arithmetic_side_effects)]

#[cfg(feature = "cassette")]
pub mod cassette;
#[cfg(feature = "cloudevents")]
pub mod cloudevents;
#[cfg(feature = "doctor")]
pub mod doctor;
#[cfg(feature = "egress")]
pub mod egress;
mod failure;
#[cfg(any(
    feature = "cassette",
    feature = "cloudevents",
    feature = "egress",
    feature = "hls",
    feature = "messageformat",
    feature = "openid",
    feature = "problem",
    feature = "redact",
    feature = "session",
    feature = "statement",
    feature = "token",
    feature = "trace",
    feature = "webhook"
))]
mod given;
#[cfg(any(feature = "session", feature = "token", feature = "webauthn"))]
mod handed;
#[cfg(feature = "hls")]
pub mod hls;
#[cfg(feature = "http")]
pub mod http;
#[cfg(any(feature = "schedule", feature = "secret", feature = "webauthn"))]
mod instant;
#[cfg(feature = "locale")]
pub mod locale;
#[cfg(feature = "messageformat")]
pub mod messageformat;
#[cfg(any(
    feature = "cassette",
    feature = "cloudevents",
    feature = "egress",
    feature = "hls",
    feature = "http",
    feature = "messageformat",
    feature = "openid",
    feature = "redact",
    feature = "schedule",
    feature = "session",
    feature = "token",
    feature = "trace",
    feature = "webauthn",
    feature = "webhook"
))]
mod object;
#[cfg(feature = "openid")]
pub mod openid;
#[cfg(feature = "problem")]
pub mod problem;
#[cfg(feature = "redact")]
pub mod redact;
#[cfg(any(feature = "openid", feature = "webhook"))]
mod rfc3339;
#[cfg(feature = "schedule")]
pub mod schedule;
#[cfg(feature = "secret")]
pub mod secret;
#[cfg(feature = "session")]
pub mod session;
#[cfg(feature = "statement")]
pub mod statement;
#[cfg(any(
    feature = "cassette",
    feature = "egress",
    feature = "messageformat",
    feature = "webhook"
))]
mod task;
#[cfg(feature = "token")]
pub mod token;
#[cfg(feature = "trace")]
pub mod trace;
#[cfg(feature = "webauthn")]
pub mod webauthn;
#[cfg(feature = "webhook")]
pub mod webhook;

#[cfg(test)]
mod testing;

pub use failure::Failure;
#[cfg(any(feature = "schedule", feature = "secret", feature = "webauthn"))]
pub use instant::Instant;
#[cfg(any(
    feature = "cassette",
    feature = "egress",
    feature = "messageformat",
    feature = "webhook"
))]
pub use task::{Step, Task};

/// The version of every component the bridge carries. The components are
/// released in lockstep during 0.x (SPEC 6), each at the workspace's
/// version, which is this crate's too.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The components a build carries, and the parts of them that are features
/// of their own, by the features of the crate it is written in: a binding
/// built over the bridge has a feature of each name, and names what it
/// carries itself by writing this.
#[macro_export]
macro_rules! carried {
    () => {
        &[
            #[cfg(feature = "cassette")]
            "cassette",
            #[cfg(feature = "cloudevents")]
            "cloudevents",
            #[cfg(feature = "doctor")]
            "doctor",
            #[cfg(feature = "egress")]
            "egress",
            #[cfg(feature = "hls")]
            "hls",
            #[cfg(feature = "http")]
            "http",
            #[cfg(feature = "locale")]
            "locale",
            #[cfg(feature = "messageformat")]
            "messageformat",
            #[cfg(feature = "messageformat-dates")]
            "messageformat-dates",
            #[cfg(feature = "messageformat-lists")]
            "messageformat-lists",
            #[cfg(feature = "messageformat-numbers")]
            "messageformat-numbers",
            #[cfg(feature = "openid")]
            "openid",
            #[cfg(feature = "problem")]
            "problem",
            #[cfg(feature = "redact")]
            "redact",
            #[cfg(feature = "schedule")]
            "schedule",
            #[cfg(feature = "secret")]
            "secret",
            #[cfg(feature = "session")]
            "session",
            #[cfg(feature = "statement")]
            "statement",
            #[cfg(feature = "token")]
            "token",
            #[cfg(feature = "trace")]
            "trace",
            #[cfg(feature = "webauthn")]
            "webauthn",
            #[cfg(feature = "webhook")]
            "webhook",
            #[cfg(feature = "webhook-id-token")]
            "webhook-id-token",
            #[cfg(feature = "webhook-sign")]
            "webhook-sign",
            #[cfg(feature = "zones")]
            "zones",
        ]
    };
}

/// The components this build carries, by name, each with its version, as
/// JSON: `{ "redact": "0.1.0", … }`.
#[must_use]
pub fn versions() -> String {
    versions_of(carried!())
}

/// The components `carried` names, each with its version, as JSON. A
/// binding that carries fewer than the bridge it is built over names its
/// own: a build of the whole workspace turns on in the bridge whatever any
/// crate of it asks for.
#[must_use]
pub fn versions_of(carried: &[&str]) -> String {
    // Each is inserted rather than collected: a map collected from pairs
    // sorts them first, with a sort a module would carry for this alone,
    // and the map orders its keys either way.
    let mut versions = serde_json::Map::new();
    for component in carried {
        versions.insert((*component).to_owned(), VERSION.into());
    }
    failure::written(&versions)
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    /// Each component and part the build carries, by its feature, and no
    /// other: a build of a few of them names those few.
    #[test]
    fn every_component_carried_is_named_with_the_version_of_the_build() {
        let versions: Value = serde_json::from_str(&super::versions()).unwrap();
        let mut carried = serde_json::Map::new();
        for (on, name) in [
            (cfg!(feature = "cassette"), "cassette"),
            (cfg!(feature = "cloudevents"), "cloudevents"),
            (cfg!(feature = "doctor"), "doctor"),
            (cfg!(feature = "egress"), "egress"),
            (cfg!(feature = "hls"), "hls"),
            (cfg!(feature = "http"), "http"),
            (cfg!(feature = "locale"), "locale"),
            (cfg!(feature = "messageformat"), "messageformat"),
            (cfg!(feature = "messageformat-dates"), "messageformat-dates"),
            (cfg!(feature = "messageformat-lists"), "messageformat-lists"),
            (
                cfg!(feature = "messageformat-numbers"),
                "messageformat-numbers",
            ),
            (cfg!(feature = "openid"), "openid"),
            (cfg!(feature = "problem"), "problem"),
            (cfg!(feature = "redact"), "redact"),
            (cfg!(feature = "schedule"), "schedule"),
            (cfg!(feature = "secret"), "secret"),
            (cfg!(feature = "session"), "session"),
            (cfg!(feature = "statement"), "statement"),
            (cfg!(feature = "token"), "token"),
            (cfg!(feature = "trace"), "trace"),
            (cfg!(feature = "webauthn"), "webauthn"),
            (cfg!(feature = "webhook"), "webhook"),
            (cfg!(feature = "webhook-id-token"), "webhook-id-token"),
            (cfg!(feature = "webhook-sign"), "webhook-sign"),
            (cfg!(feature = "zones"), "zones"),
        ] {
            if on {
                carried.insert(name.to_owned(), json!(super::VERSION));
            }
        }
        assert_eq!(versions, Value::Object(carried));
        assert_eq!(
            super::versions_of(&["redact", "webhook"]),
            format!(r#"{{"redact":"{0}","webhook":"{0}"}}"#, super::VERSION)
        );
    }
}
