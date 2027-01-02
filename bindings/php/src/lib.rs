//! Bindings: the engines of Lunarlight as a PHP extension, `ext-lunarlight`.
//!
//! Each component is behind a feature of its own name (SPEC 2.3), and
//! `Cargo.toml` says beside each feature what it carries.
//!
//! Every component is glue over its crate (ADR-0017): its classes turn
//! PHP's values into the crate's types, call the crate's typed API, and turn
//! what it answers into PHP's values, with no JSON between them. A port only
//! PHP can answer, an application's functions, a recorder's client, the
//! store a delivery is accepted once by or a clock, is called as the crate
//! calls its own port, and answered by the callable or the object PHP handed
//! over.
//!
//! Every class is under `Lunarlight\<Component>\`, as an application names,
//! catches and implements it whichever build it runs, and the extension
//! declares it itself: a refusal is a `Lunarlight\Webhook\Refused`, of the
//! reason and in the words the engine gives it. Each takes and gives what the
//! crate's API does, in PHP's values. Each component registers its version as
//! `LUNARLIGHT_<COMPONENT>_VERSION`, and a part of one that a build may leave
//! out its own beside it, as `LUNARLIGHT_WEBHOOK_SIGN_VERSION`.
//!
//! Nothing the extension holds can be printed. Its objects have no properties
//! but plain values, read-only, none of them can be serialised, and every
//! parameter that may carry a credential is a `SensitiveParameter`, so no
//! trace shows it. A panic, which none of its code makes on purpose, is thrown
//! as an `Error` that quotes nothing the panic said, the bridge's fault, and
//! the extension's panic hook writes nothing of it; a panic not the
//! extension's it hands to the hook before it (`fault`).
//!
//! Two objects of the extension are equal only where they are one object,
//! since what their properties show is not all they hold (`identity`).
//!
//! This is the one crate of the workspace that may hold `unsafe` (SPEC 2.1,
//! principle 6). It holds it only where PHP's memory is read or written
//! without a safe wrapper, and every block says why that is sound.

// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

#[cfg(feature = "activitypub")]
mod activitypub;
#[cfg(asked)]
mod asked;
#[cfg(signed_at)]
mod at;
#[cfg(feature = "backoff")]
mod backoff;
#[cfg(any(debug_assertions, calling))]
mod calling;
#[cfg(cases)]
mod cases;
#[cfg(feature = "cassette")]
mod cassette;
#[cfg(feature = "cbor")]
mod cbor;
#[cfg(feature = "ci")]
mod ci;
#[cfg(feature = "clock")]
mod clock;
#[cfg(feature = "cloudevents")]
mod cloudevents;
#[cfg(feature = "codegen")]
mod codegen;
#[cfg(feature = "codeowners")]
mod codeowners;
#[cfg(feature = "config")]
mod config;
#[cfg(feature = "crawl")]
mod crawl;
#[cfg(feature = "crypto")]
mod crypto;
#[cfg(feature = "csv")]
mod csv;
#[cfg(decoded)]
mod decoded;
#[cfg(feature = "doctor")]
mod doctor;
#[cfg(feature = "egress")]
mod egress;
#[cfg(thrown)]
mod entries;
#[cfg(enumeration)]
mod enumeration;
#[cfg(failure)]
mod failure;
mod fault;
#[cfg(feature = "gateway")]
mod gateway;
#[cfg(feature = "glob")]
mod glob;
#[cfg(feature = "http")]
mod http;
#[cfg(feature = "ical")]
mod ical;
#[cfg(feature = "ident")]
mod ident;
#[cfg(identity)]
mod identity;
#[cfg(interface)]
mod interface;
#[cfg(feature = "ip")]
mod ip;
#[cfg(feature = "json")]
mod json;
#[cfg(feature = "jsonld")]
mod jsonld;
#[cfg(any(feature = "merge", feature = "redact"))]
mod keys;
#[cfg(any(feature = "crypto", feature = "egress"))]
mod lent;
#[cfg(feature = "locale")]
mod locale;
#[cfg(feature = "mail")]
mod mail;
#[cfg(feature = "merge")]
mod merge;
#[cfg(feature = "messageformat")]
mod messageformat;
#[cfg(any(mirrored, mirrored_case_of))]
mod mirrored;
mod module;
#[cfg(feature = "named")]
mod named;
mod number;
#[cfg(feature = "oauth")]
mod oauth;
#[cfg(feature = "openid")]
mod openid;
#[cfg(php)]
mod php;
#[cfg(any(feature = "crypto", feature = "egress"))]
mod polled;
#[cfg(feature = "problem")]
mod problem;
mod property;
#[cfg(feature = "prose")]
mod prose;
#[cfg(feature = "redact")]
mod redact;
#[cfg(feature = "http")]
mod refusal;
#[cfg(refused)]
mod refused;
#[cfg(says)]
mod says;
#[cfg(feature = "schedule")]
mod schedule;
#[cfg(feature = "secret")]
mod secret;
#[cfg(feature = "shown")]
mod shown;
#[cfg(feature = "socket")]
mod socket;
#[cfg(feature = "sse")]
mod sse;
#[cfg(feature = "statement")]
mod statement;
#[cfg(steps)]
mod steps;
#[cfg(thrown)]
mod thrown;
#[cfg(failure_new)]
mod time;
#[cfg(feature = "token")]
mod token;
#[cfg(feature = "toml")]
mod toml;
#[cfg(feature = "trace")]
mod trace;
#[cfg(feature = "units")]
mod units;
#[cfg(debug_assertions)]
mod unmet;
mod version;
#[cfg(feature = "webhook")]
mod webhook;
#[cfg(feature = "webpush")]
mod webpush;
#[cfg(feature = "yaml")]
mod yaml;
#[cfg(any(feature = "ical", feature = "schedule"))]
mod zone;
