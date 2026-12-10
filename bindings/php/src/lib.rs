//! Bindings: the engines of Lunarlight as a PHP extension, `ext-lunarlight`.
//!
//! Each engine is behind a feature of its own name (SPEC 2.3), and its classes
//! are under `Lunarlight\Native\<Component>\`:
//!
//! - `redact`: keys, shapes, a redactor, its stream and its report;
//! - `webhook`: verifying a delivery or a pushed token, checking an ID token
//!   against the rules a caller states, and accepting either once;
//! - `webhook-sign`: `webhook`, and signing a delivery as its vendor would;
//! - `statement`: detecting and reading a bank's export, and its self-check;
//! - `locale`: language tags, ranges, `Accept-Language` and spellings;
//! - `messageformat`: reading, checking and writing translated messages.
//!
//! Every class is glue over `lunarlight-bridge`, the surface of JSON and
//! bytes every binding is a layer over: it turns PHP's values into what the
//! bridge reads and what the bridge answers into PHP's, and names no
//! engine. A port only PHP can answer, an application's functions or the
//! store a delivery is accepted once by, is asked through the bridge's
//! question loop, and answered by the callable or the object PHP handed
//! over.
//!
//! The classes take and give what the classes of the Composer packages under
//! `Lunarlight\<Component>\` do, under names of their own, so a package is
//! loaded beside the extension and falls back to its own code where the
//! extension is missing or of another version. Each component registers its
//! version as `LUNARLIGHT_<COMPONENT>_VERSION`, which the package compares
//! with its own before it hands anything over, and a part of one that a build
//! may leave out its own beside it, as `LUNARLIGHT_WEBHOOK_SIGN_VERSION`.
//!
//! The enums and exceptions the extension takes and gives are the packages'
//! own: a refusal is the same `Lunarlight\Webhook\Refused`, with the same
//! reason and the same message, whichever code made it. So a package's
//! classes are loaded where its native classes are used, which is always the
//! case behind the package.
//!
//! Nothing the extension holds can be printed. Its objects have no
//! properties but the ones the packages show too, none of them can be
//! serialised, and every parameter that may carry a credential is a
//! `SensitiveParameter`, so no trace shows it.
//!
//! This is the one crate of the workspace that may hold `unsafe` (SPEC 2.1,
//! principle 6). It holds it only where PHP's memory is read without a
//! safe wrapper, and every block says why that is sound.

#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "statement",
    feature = "webhook"
))]
mod failure;
#[cfg(feature = "guard")]
mod guard;
#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "statement",
    feature = "webhook"
))]
mod json;
#[cfg(feature = "locale")]
mod locale;
#[cfg(feature = "messageformat")]
mod messageformat;
mod module;
#[cfg(any(feature = "locale", feature = "redact", feature = "webhook"))]
mod php;
#[cfg(feature = "redact")]
mod redact;
#[cfg(feature = "statement")]
mod statement;
mod version;
#[cfg(feature = "webhook")]
mod webhook;
