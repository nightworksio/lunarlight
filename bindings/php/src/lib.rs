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
//! `Lunarlight\<Component>\` do, under names of their own. Each component
//! registers its version as `LUNARLIGHT_<COMPONENT>_VERSION`, and a part of
//! one that a build may leave out its own beside it, as
//! `LUNARLIGHT_WEBHOOK_SIGN_VERSION`.
//!
//! The enums, the exceptions and the interfaces an application implements
//! are named `Lunarlight\<Component>\…`, as an application catches and
//! implements them whichever build it runs: a refusal is a
//! `Lunarlight\Webhook\Refused`, of the reason and in the words the engine
//! gives it. The extension declares the webhook component's enums,
//! exceptions and `Seen`, and locale's `Fault` and `Spelling`, itself; the
//! others are their packages' own, which are loaded where their native
//! classes are used.
//!
//! Nothing the extension holds can be printed. Its objects have no
//! properties but the ones the packages show too, none of them can be
//! serialised, and every parameter that may carry a credential is a
//! `SensitiveParameter`, so no trace shows it.
//!
//! This is the one crate of the workspace that may hold `unsafe` (SPEC 2.1,
//! principle 6). It holds it only where PHP's memory is read without a
//! safe wrapper, and every block says why that is sound.

#[cfg(any(feature = "locale", feature = "webhook"))]
mod cases;
#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "statement",
    feature = "webhook"
))]
mod failure;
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
#[cfg(any(feature = "redact", feature = "webhook"))]
mod php;
#[cfg(feature = "redact")]
mod redact;
#[cfg(feature = "statement")]
mod statement;
#[cfg(feature = "webhook")]
mod thrown;
mod version;
#[cfg(feature = "webhook")]
mod webhook;
