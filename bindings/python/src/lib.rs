//! Bindings: the engines of Lunarlight as a Python extension,
//! `lunarlight_native`, which the packages of Python's own are a layer
//! over.
//!
//! Every engine is reached through `lunarlight-bridge`, the surface of JSON
//! and bytes that every binding is a layer over, and this crate is the glue
//! between it and Python. It is built with `pyo3` against the stable ABI of
//! Python 3.11 (abi3): one wheel for each platform serves every Python from
//! 3.11 on.
//!
//! What crosses is text, bytes, numbers and the objects the bridge hands
//! out, and each package under `packages/python` builds its own typed
//! values from what it is answered, in one place. No value of a host is
//! read here.
//!
//! Each component is behind a feature of its name, as in the bridge:
//!
//! - `cassette`: HTTP exchanges read, scrubbed, written and played back, and
//!   recorded through the host's own client, asked through the question loop;
//! - `cloudevents`: an event as CloudEvents 1.0 writes one, read from JSON, a
//!   batch and HTTP, and written as each;
//! - `doctor`: a doctor's report, from what its checks found, and its
//!   renderings;
//! - `egress`: a dial and a WebSocket's handshake judged by a policy of
//!   where a connection may lead, every name looked up by the host's own
//!   resolver, asked through the question loop;
//! - `locale`: language tags, the ranges someone asks for,
//!   `Accept-Language`, and how systems spell a language;
//! - `messageformat`: reading, checking and writing translated messages,
//!   with the application's own functions asked through the question loop,
//!   the plural rules of a locale, and gettext's `Plural-Forms`; with
//!   `messageformat-dates`, `messageformat-lists` and
//!   `messageformat-numbers`, how a locale writes each;
//! - `problem`: a problem's document and its exit code, problems said once,
//!   whether a code is explained, and what a retry comes to;
//! - `redact`: a redactor made from rules, its text, a batch of texts, a
//!   value and a stream, and the values learned while the process runs,
//!   the gate, the spellings of a value, the matching by shape and whether
//!   a name is one left as a reference beside it;
//! - `secret`: the hosts a secret is bound to, which are no secret, read
//!   from a list as it is written and from the host of a request's URL;
//! - `statement`: detecting and reading a bank's export, and its
//!   self-check;
//! - `trace`: a span's context read and carried on, and a tracer, a meter
//!   and a logger that keep what they are told, each text through a
//!   redactor, until the package sends it through its own client;
//! - `webhook`: verifying a delivery or a pushed token, accepting either
//!   once, and releasing one whose handling failed; with `webhook-id-token`,
//!   checking an ID token against the rules a caller states and naming the
//!   keys of the Bot Framework's set endorsed for a channel and those passed
//!   over, and with `webhook-sign`, signing a delivery as its vendor would.
//!
//! A secret itself is not carried: it is a value of Python's own, which the
//! `lunarlight-secret` package holds. Its value crosses only where an
//! engine reads it, as text in a list handed beside the request, whose JSON
//! names it by its place, `{ "secret": 0 }`. The module holds it as the
//! bridge's secret handle from there, and no credential is written into
//! JSON.
//!
//! # Calls
//!
//! A function or a method takes what the bridge's function takes, `str`
//! for text and JSON and `bytes` for bytes, and answers what it answers:
//! `str`, `bytes`, a number, a flag, `None` where the bridge answers
//! nothing, or an object of this module, which holds the bridge's own and
//! is used from any thread.
//!
//! Its names are the bridge's: a function of a component is named
//! `<component>_<function>`, and a class by the bridge's type.
//!
//! A call that fails raises `Failure`, whose first argument is the failure as
//! JSON, `{ "kind", "message", "detail" }`: its kind, the name the vectors
//! expect and every language shares; its message, which names no secret it
//! was given; and its detail, what else it says, from which a package
//! builds its own error.
//!
//! Its second argument is what the engine's error said in no language,
//! `{ "id", "arguments" }` with each private argument `null`, or `None`
//! where it is said in words alone. The exception's `said` reads it, and
//! `failed()` reads both.
//!
//! Each package's exception of an engine's failure is a `Refusal`, whose
//! `said` is its failure's, given by `error()`. One the caller's own code
//! raised says `None`.
//!
//! The bridge's kinds `request`, of what was handed in wrong, and
//! `unanswered` are joined by `fault`, of a call that broke off where the
//! library panicked, which no code of it does on purpose: the panic is
//! caught at the boundary, which it cannot cross, and told with words that
//! quote nothing it said.
//!
//! # The question loop
//!
//! An operation that may ask the host, writing a message with the
//! application's own functions, accepting a delivery once or releasing it,
//! judging a connection whose host is a name, or sending a request that is
//! recorded, answers its answer, or a `Task` where it asks.
//!
//! The package reads the task's `question`, JSON that names the port and
//! the call, asks the application's port, and hands the answer,
//! `{ "ok": … }` or `{ "error": "<kind>" }`, to the task's `answer`, which
//! answers as the operation did: the answer, or the next task. A task is
//! answered once.
//!
//! A Python host can be called back, and the one port read at once and
//! never awaited, the clock of the values learned and of a recorder, is a
//! function the package hands over, which reads the milliseconds since the
//! Unix epoch.
//!
//! A trace is told the time with each call that reads it, and handed the
//! random bytes each span's ids are drawn from as it is begun, as the
//! bridge has a host do, so the package reads its clock and its source
//! itself.
//!
//! # Versions
//!
//! `versions` names the components a build carries, each with its version,
//! as JSON, so a package refuses a build of another version when it is
//! imported.
//!
//! # Vectors
//!
//! The vectors of each component are answered by its package, through this
//! module, with pytest: `packages/python/<component>/tests`.

#![forbid(unsafe_code)]
#![deny(clippy::arithmetic_side_effects)]

#[cfg(feature = "cassette")]
mod cassette;
// The feature `cassette`, whose recorder has a clock, turns `redact` on.
#[cfg(feature = "redact")]
mod clock;
#[cfg(feature = "cloudevents")]
mod cloudevents;
#[cfg(feature = "doctor")]
mod doctor;
#[cfg(feature = "egress")]
mod egress;
mod failure;
#[cfg(feature = "locale")]
mod locale;
#[cfg(feature = "messageformat")]
mod messageformat;
#[cfg(feature = "problem")]
mod problem;
#[cfg(feature = "redact")]
mod redact;
#[cfg(feature = "secret")]
mod secret;
#[cfg(any(
    feature = "cassette",
    feature = "doctor",
    feature = "egress",
    feature = "redact",
    feature = "webhook"
))]
mod secrets;
#[cfg(feature = "statement")]
mod statement;
#[cfg(any(
    feature = "cassette",
    feature = "egress",
    feature = "messageformat",
    feature = "webhook"
))]
mod task;
#[cfg(feature = "trace")]
mod trace;
#[cfg(feature = "webhook")]
mod webhook;

use pyo3::prelude::*;

/// The components this build carries, each with its version, as JSON:
/// `{ "redact": "0.1.0", … }`.
///
/// They are named from this crate's own features: the bridge may carry
/// more where a build of another crate turns them on, and the extension
/// carries no more than its features say.
#[pyfunction]
fn versions() -> String {
    lunarlight_bridge::versions_of(&[
        #[cfg(feature = "cassette")]
        "cassette",
        #[cfg(feature = "cloudevents")]
        "cloudevents",
        #[cfg(feature = "doctor")]
        "doctor",
        #[cfg(feature = "egress")]
        "egress",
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
    ])
}

/// The engines of Lunarlight, reached through its bridge: the module the
/// packages of Python's own are a layer over.
#[pymodule(name = "_native")]
fn native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    let failure = module.py().get_type::<failure::Failure>();
    failure::told(&failure)?;
    module.add("Failure", failure)?;
    module.add_function(wrap_pyfunction!(versions, module)?)?;
    #[cfg(any(
        feature = "cassette",
        feature = "egress",
        feature = "messageformat",
        feature = "webhook"
    ))]
    module.add_class::<task::Task>()?;
    #[cfg(feature = "cassette")]
    cassette::register(module)?;
    #[cfg(feature = "cloudevents")]
    cloudevents::register(module)?;
    #[cfg(feature = "doctor")]
    doctor::register(module)?;
    #[cfg(feature = "egress")]
    egress::register(module)?;
    #[cfg(feature = "locale")]
    locale::register(module)?;
    #[cfg(feature = "messageformat")]
    messageformat::register(module)?;
    #[cfg(feature = "problem")]
    problem::register(module)?;
    #[cfg(feature = "redact")]
    redact::register(module)?;
    #[cfg(feature = "secret")]
    secret::register(module)?;
    #[cfg(feature = "statement")]
    statement::register(module)?;
    #[cfg(feature = "trace")]
    trace::register(module)?;
    #[cfg(feature = "webhook")]
    webhook::register(module)?;
    Ok(())
}
