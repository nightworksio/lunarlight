//! Bindings: the engines of Lunarlight as a C ABI, for every language that
//! calls a C function.
//!
//! Every engine is reached through `lunarlight-bridge`, the surface of JSON
//! and bytes that every binding is a layer over, and this crate is the glue
//! between it and C: what crosses is pointers and lengths, and what the
//! bridge answers.
//!
//! Its header, `lunarlight.h`, is what cbindgen writes from this crate, and
//! is committed beside it. The same crate is built as a native library, and
//! for `wasm32-unknown-unknown`, where it imports nothing, so a runtime with
//! no host functions of its own runs the same engines.
//!
//! Each component is behind a feature of its name, as in the bridge:
//!
//! - `secret`: a secret's value held as a handle, which nothing prints and
//!   which leaves only through `lunarlight_secret_expose`: the one way a
//!   secret crosses into the library; and the hosts a secret is bound to,
//!   which are no secret, read as text;
//! - `cassette`: reading a cassette of recorded HTTP exchanges, scrubbing
//!   it, replaying it, and recording one through the host's own client,
//!   asked through the question loop;
//! - `cloudevents`: an event as CloudEvents 1.0 writes one, read from JSON, a
//!   batch and HTTP, and written as each;
//! - `doctor`: a doctor's report, from what its checks found, and its seven
//!   renderings;
//! - `egress`: the address check, where a connection may be made by a
//!   policy, with the host's resolver asked through the question loop, and
//!   the ranges it refuses as internal;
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
//!   `messageformat-numbers`, how a locale writes each;
//! - `problem`: a problem's document and exit code, problems said once
//!   with how often they came, whether a code's declaration explains it,
//!   and how long a retry waits;
//! - `redact`: a redactor made from rules, its text, a batch of texts, a
//!   value and a stream, and the values learned while the process runs,
//!   the gate, the spellings of a value, the matching by shape and whether
//!   a name is one left as a reference beside it;
//! - `schedule`: when a cron expression or an interval fires, and whether a
//!   quiet window of every day or of chosen days holds, in a zone read from
//!   its file; with `zones`, a zone by its name, from a time zone database
//!   a build may leave out;
//! - `statement`: detecting and reading a bank's export, and its
//!   self-check;
//! - `trace`: a span's context read from a request and carried on, and a
//!   tracer, a meter and a logger that keep what they are told, each text
//!   through a redactor, until the host sends it to its collector as OTLP,
//!   with a meter's metrics written as Prometheus' text beside;
//! - `webhook`: verifying a delivery or a pushed token, and accepting either
//!   once; with `webhook-id-token`, checking an ID token against the rules a
//!   caller states, and with `webhook-sign`, signing a delivery as its vendor
//!   would.
//!
//! A library carries every component, or those `LUNARLIGHT_C_FEATURES` names
//! to `.github/scripts/c.sh`. Go's module leaves out `hls`, `http`,
//! `schedule` and `zones`, as it has no package of them: whoever adds one
//! names its feature in `carried` in `.github/scripts/go.sh`. With
//! `fast-patterns`, a module for WebAssembly redacts some three times faster.
//!
//! # Calls
//!
//! Every function is named `lunarlight_<what>_<call>`, and answers a
//! `LunarlightStatus`: `LUNARLIGHT_STATUS_DONE`, `LUNARLIGHT_STATUS_FAILED`,
//! or `LUNARLIGHT_STATUS_ASKS` where it asks the host a question, which the
//! docs of the functions call `DONE`, `FAILED` and `ASKS`.
//!
//! What it is handed is lent for the call: a text or bytes as a pointer and
//! a length, where a length of 0 is nothing whatever the pointer and one no
//! memory holds, such as a -1 without its sign, is refused; a text is UTF-8,
//! and JSON is written as the bridge's module of the component says.
//! What it answers is written through out-parameters, over what they hold
//! without reading it:
//!
//! - a `LunarlightBuffer`, bytes the host frees with
//!   `lunarlight_buffer_free`, which writes 0 over them first; a buffer
//!   whose pointer is null is an answer that is absent;
//! - a handle, such as a `LunarlightRedactor *`, which the host frees with
//!   its own `_free`, and which a null pointer is the absence of;
//! - a number or a flag;
//! - a `LunarlightStr`, text the library keeps, which the host reads and
//!   never frees: a failure's kind lasts as long as the library, and a
//!   task's question as long as its task.
//!
//! A function that fails writes a `LunarlightFailure`, where it is handed
//! one: its kind, the name the vectors expect and every language shares;
//! its message, which names no secret it was given; and its detail, a JSON
//! object of what else it says. The host frees it with
//! `lunarlight_failure_free`.
//!
//! Its `said` is what the engine's error said in no language, `{"id",
//! "arguments"}` with each private argument `null`, or a null `ptr` where
//! it is said in words alone.
//!
//! The bridge's kinds `request`, of what was handed in wrong, a null
//! pointer and a text that is not UTF-8 among it, and `unanswered` are
//! joined by one of this crate's, `fault`, of a call that broke off where
//! the library panicked, which no code of it does on purpose.
//!
//! The panic is caught at the boundary, which it cannot cross, and the
//! library's panic hook writes nothing of it, where Rust's own writes its
//! payload to standard error; a panic outside a call goes to the hook that
//! was there before. `wasm32-unknown-unknown` cannot unwind, so there a
//! panic traps instead, and the host reports the trap as it would that
//! fault.
//!
//! A handle is used by one call at a time, from any thread. One that a call
//! changes, a stream, is lent as `LunarlightStream *`; one it only reads as
//! a `const` pointer.
//!
//! Every call that takes a credential is lent it as a `LunarlightSecret`
//! handle in a `LunarlightSecrets`, a list of handles its JSON names by
//! their places, so no credential crosses as text. That holds for:
//!
//! - a doctor's evidence;
//! - a handshake's URL and headers;
//! - a cassette's requests and scrubs;
//! - a playlist's address, and those it is rewritten with;
//! - the values a redactor's rules know, a gate looks for and the values
//!   learned were sent;
//! - a webhook's keys and the headers it is verified by, and the key a
//!   delivery is signed with;
//! - an ID token and what it is held to;
//! - a collector's address and headers.
//!
//! A value the values learned keep is lent as its own handle, and each
//! secret an export's request names is handed back as one, which the host
//! exposes as it sends the request.
//!
//! # The question loop
//!
//! An operation that may ask the host, writing a message with the
//! application's own functions, accepting a delivery once, looking a name
//! up for the address check or sending a request a recorder records,
//! answers `ASKS` with a task where it asks.
//!
//! The host reads the task's question, JSON that names the port and the
//! call, asks its port, and hands the answer, `{ "ok": … }` or
//! `{ "error": "<kind>" }`, to `lunarlight_task_answer`. That takes the
//! task, whatever it comes to, and answers as the operation did: `DONE`
//! with its answer as JSON, `FAILED`, or `ASKS` with the next task.
//!
//! Every operation hands over the one kind of task, a `LunarlightTask`,
//! whose question is read with `lunarlight_task_question`, and one the host
//! gives up on is freed with `lunarlight_task_free`. The clock of the
//! values learned, and a recorder's, is told the time, a `LunarlightTold`,
//! since a C caller cannot be called back.
//!
//! # Versions
//!
//! `lunarlight_versions` names the components a build carries, each with
//! its version, as JSON, so a package refuses a library of another
//! version.
//!
//! # Safety
//!
//! A pointer a function is handed is null or valid for what it is: lent
//! bytes are readable for their length and not written while the call
//! reads them, an out-parameter is writable, and a handle is one the
//! library handed over and has not freed. A buffer, a failure and a handle
//! are freed once, and used no more.
//!
//! A null pointer where an answer is needed is a failure of kind `request`,
//! and never read: the call refuses it before it reads or does anything
//! else, so a stream, a replay or a handle it was lent is as it was.
//!
//! # Vectors
//!
//! `tests/vectors` answers every vector of each component the bridge
//! carries through these functions, with the bridge's own runners: each
//! request written and lent as a C caller lends it, and each answer read
//! back from the buffers and handles the library handed over.
//!
//! `tests/calls` calls each function for what the vectors do not ask: what
//! the bridge answers that no vector names, every null pointer and text
//! that is not UTF-8, and each buffer, failure and handle freed. Miri runs
//! those tests and the crate's own in CI, where it finds undefined
//! behaviour in what the unsafe blocks read and free.
//!
//! `tests/panic_hook` holds the library's panic hook in a binary of its
//! own, whose one test is all that sets the process's hook. Miri runs it
//! too.

#![deny(clippy::arithmetic_side_effects)]

pub mod abi;
#[cfg(feature = "cassette")]
pub mod cassette;
#[cfg(feature = "cloudevents")]
pub mod cloudevents;
#[cfg(feature = "doctor")]
pub mod doctor;
#[cfg(feature = "egress")]
pub mod egress;
#[cfg(feature = "hls")]
pub mod hls;
#[cfg(feature = "http")]
pub mod http;
#[cfg(feature = "locale")]
pub mod locale;
#[cfg(feature = "messageformat")]
pub mod messageformat;
#[cfg(feature = "problem")]
pub mod problem;
#[cfg(feature = "redact")]
pub mod redact;
#[cfg(feature = "schedule")]
pub mod schedule;
#[cfg(feature = "secret")]
pub mod secret;
#[cfg(feature = "statement")]
pub mod statement;
#[cfg(any(
    feature = "cassette",
    feature = "egress",
    feature = "messageformat",
    feature = "webhook"
))]
pub mod task;
#[cfg(feature = "trace")]
pub mod trace;
#[cfg(feature = "webhook")]
pub mod webhook;

use std::mem::MaybeUninit;

pub use abi::{FAULT, LunarlightBuffer, LunarlightFailure, LunarlightStatus, LunarlightStr};

use abi::{answered, called, place};

/// The components this build carries, by name, each with its version, as
/// JSON: `{ "redact": "0.1.0", … }`.
///
/// They are named from this crate's own features: a build of the whole
/// workspace turns on in the bridge whatever any crate of it asks for, and
/// the library carries no more than its features say.
#[must_use]
pub fn versions() -> String {
    lunarlight_bridge::versions_of(&[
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
        #[cfg(feature = "problem")]
        "problem",
        #[cfg(feature = "redact")]
        "redact",
        #[cfg(feature = "schedule")]
        "schedule",
        #[cfg(feature = "secret")]
        "secret",
        #[cfg(feature = "statement")]
        "statement",
        #[cfg(feature = "trace")]
        "trace",
        #[cfg(feature = "webhook")]
        "webhook",
        #[cfg(feature = "webhook-id-token")]
        "webhook-id-token",
        #[cfg(feature = "webhook-sign")]
        "webhook-sign",
        #[cfg(feature = "zones")]
        "zones",
    ])
}

/// The components this build carries, each with its version, as JSON.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_versions(
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(answered(out, versions()))
    })
}
