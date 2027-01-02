//! Bindings: the engines of Lunarlight as a C ABI, for every language that
//! calls a C function.
//!
//! Every engine is reached through `lunarlight-bridge`, the surface of JSON
//! and bytes that every binding to a host that cannot call a crate is a
//! layer over, and this crate is the glue between it and C: what crosses is
//! pointers and lengths, and what the bridge answers.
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
//! - `openid`: an `OpenID` Connect ID token, or a bearer token, checked
//!   against the rules a caller states, or screened against them with no
//!   key, and what a token that was checked says;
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
//! - `session`: a cookie session's id drawn from random bytes the host
//!   hands, the key it is kept under, where it stands against its limits,
//!   and the check that a request which changes something came from the
//!   application's own pages;
//! - `statement`: detecting and reading a bank's export, and its
//!   self-check;
//! - `token`: short signed tokens for a purpose minted and read under a
//!   ring of keys, a token of random bytes alone and its hash, one-time
//!   codes minted and held to their kept form, and TOTP codes;
//! - `trace`: a span's context read from a request and carried on, and a
//!   tracer, a meter and a logger that keep what they are told, each text
//!   through a redactor, until the host sends it to its collector as OTLP,
//!   with a meter's metrics written as Prometheus' text beside;
//! - `webauthn`: a passkey's registration and authentication, each begun
//!   with a challenge drawn from random bytes the host hands and finished
//!   against the ceremony it began, and a configuration, a credential
//!   record and a ceremony read;
//! - `webhook`: verifying a delivery or a pushed token, and accepting either
//!   once; with `webhook-id-token`, which carries `openid`, the token
//!   Microsoft's Bot Framework sends, and an ID token taken once as a
//!   delivery is, and with `webhook-sign`, signing a delivery as its vendor
//!   would.
//!
//! A library carries every component, or those `LUNARLIGHT_C_FEATURES` names
//! to `.github/scripts/c.sh`. Go's module carries each component it has a
//! package of, every one this library carries, as `carried` in
//! `.github/scripts/go.sh` names them. With `fast-patterns`, a module for
//! WebAssembly redacts some three times faster.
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
//!
//! An instant is an `int64_t` of milliseconds after the Unix epoch, and in
//! JSON `{ "milliseconds": n }`; one before the year -9999 or past the year
//! 9999 is refused. A length of time is a `uint64_t`, of the unit its name or
//! its docs say. C turns a `double` into either without a word, so a function
//! of the clock, of a value kept, of a secret's expiry or of how long a span
//! lasted has the unit in its name.
//!
//! A text that may be absent, such as a secret's name, is the exception:
//! null is its absence, and a pointer that is not null with a length of 0
//! is an empty text.
//!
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
//! The hook is put in place at the first call, once. A program that links
//! the static library beside Rust of its own shares one panic hook with it,
//! so a hook that program sets after that call wraps the one in place
//! (`take_hook` first), or a panic's payload reaches it.
//!
//! A `_free` function has no failure to write and catches nothing: it drops
//! what it is handed, and no `Drop` of the library panics.
//!
//! A call that breaks off may leave a handle it was lent half-written: a
//! stream that lost its place among the bytes of a secret it was holding
//! back. Such a handle is marked broken, and every later call it is lent to
//! is a `fault` too, so the host frees it and makes another.
//!
//! A handle is used by one call at a time, from any thread. One that a call
//! changes, a stream, is lent as `LunarlightStream *`; one it only reads as
//! a `const` pointer.
//!
//! Every call that takes a credential is lent it as a `LunarlightSecret`
//! handle, one of a list lent as a pointer and a count, which its JSON names
//! by its place, the first being 0, so no credential crosses as text. That
//! holds for:
//!
//! - a doctor's evidence;
//! - a handshake's URL and headers;
//! - a cassette's requests and scrubs;
//! - a playlist's address, and those it is rewritten with;
//! - a session's id and a form's tokens;
//! - a token's keys, a token and a one-time code;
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
//! A credential the library makes is handed back the same way: a value a
//! redactor takes out of a text and each spelling of a value, the value
//! itself lent as a handle, come back in a `LunarlightSecretList`, whose
//! secrets the host takes by their place with
//! `lunarlight_secret_list_secret` and frees with
//! `lunarlight_secret_list_free`.
//!
//! A call whose answer names a credential it made, such as a session's id
//! drawn or a token minted, writes its JSON to one out-parameter and the
//! list to the next, and the JSON names each secret by its place in the
//! list. A TOTP code, which is the whole answer, is handed back as a
//! `LunarlightSecret` alone.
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
//! library handed over and has not freed.
//!
//! The library reads an out-parameter, the failure and a handle as Rust
//! references, so each is aligned for its type, none of them points into
//! another or into what the call is lent, and no other call uses one while
//! this one runs. A buffer, a failure and a handle are freed once, and
//! used no more.
//!
//! A null pointer where an answer is needed is a failure of kind `request`,
//! and never read: the call refuses it before it reads or does anything
//! else, so a stream, a replay or a handle it was lent is as it was.
//!
//! Every function checks what it is handed in one order: the places its
//! answers are written to, then the handles it is lent, then the bytes it
//! reads.
//!
//! `boundary!` in `src/abi.rs` writes that from one line, with the
//! `SAFETY` of each read, so a new function writes its signature, its doc
//! and what it does, and nothing of the boundary itself. The signature and
//! its doc stay written out, as cbindgen reads the source and not what a
//! macro writes.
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
//!
//! `tests/names` holds the library to what the bridge has: a function of the
//! bridge's that no function here calls is listed there, with why.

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
#[cfg(feature = "openid")]
pub mod openid;
#[cfg(feature = "problem")]
pub mod problem;
#[cfg(feature = "redact")]
pub mod redact;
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
pub mod task;
#[cfg(feature = "token")]
pub mod token;
#[cfg(feature = "trace")]
pub mod trace;
mod versions;
#[cfg(feature = "webauthn")]
pub mod webauthn;
#[cfg(feature = "webhook")]
pub mod webhook;

use std::mem::MaybeUninit;

pub use abi::{FAULT, LunarlightBuffer, LunarlightFailure, LunarlightStatus, LunarlightStr};

use abi::{answered, boundary};
pub use versions::versions;

/// The components this build carries, each with its version, as JSON.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_versions(
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out] => {
        Ok(answered(out, versions()))
    })
}
