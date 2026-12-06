//! Bindings: the engines of Lunarlight as a PHP extension, `ext-lunarlight`.
//!
//! Each engine is behind a feature of its own name (SPEC 2.3), and its classes
//! are under `Lunarlight\Native\<Component>\`:
//!
//! - `redact`: keys, shapes, a redactor, its stream and its report;
//! - `webhook`: verifying a delivery or a pushed token, and accepting it once;
//! - `statement`: detecting and reading a bank's export, and its self-check;
//! - `locale`: language tags, ranges, `Accept-Language` and spellings;
//! - `messageformat`: reading, checking and writing translated messages.
//!
//! The classes take and give what the classes of the Composer packages under
//! `Lunarlight\<Component>\` do, under names of their own, so a package is
//! loaded beside the extension and falls back to its own code where the
//! extension is missing or of another version. Each component registers its
//! version as `LUNARLIGHT_<COMPONENT>_VERSION`, which the package compares
//! with its own before it hands anything over.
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
//! principle 6). It holds it only where the engine's memory is read without
//! a safe wrapper, and every block says why that is sound.

mod failure;
#[cfg(feature = "guard")]
mod guard;
#[cfg(any(feature = "statement", feature = "messageformat"))]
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
