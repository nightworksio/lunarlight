//! Bindings: the engines of Lunarlight as a PHP extension, `ext-lunarlight`.
//!
//! Each engine is behind a feature of its own name (SPEC 2.3): `redact`,
//! `webhook`, `statement`, `locale` and `messageformat`. The extension
//! registers each one's version as `LUNARLIGHT_<COMPONENT>_VERSION`, which
//! the Composer package of that component compares with its own before it
//! hands anything over.
//!
//! This is the one crate of the workspace that may hold `unsafe` (SPEC 2.1,
//! principle 6), and every block says why it is sound.

mod module;
mod version;
