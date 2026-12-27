//! Moth, a feature crate: the language of whoever sends an application a
//! request, found once and handed to a handler, with each refusal and each
//! problem told in it.
//!
//! The languages are `lunarlight-locale`'s, which reads their tags and
//! chooses one by RFC 4647, and the messages `lunarlight-catalog`'s, whose
//! `Catalogs` puts one into a language. This crate joins the two to an
//! application: [`Languages`] is handed to `App::readers`, and a handler
//! takes a [`Language`].
//!
//! ```
//! use lunarlight_catalog::{Catalog, Catalogs, Limits};
//! use lunarlight_moth::{App, TestHost};
//! use lunarlight_moth_locale::{Language, Languages, Source};
//! use lunarlight_said::Sentence;
//! use lunarlight_testkit::answered;
//!
//! // An application's own catalog, which it keeps beside its code.
//! let english = "[hello]\nnote = \"On the first page.\"\nmessage = \"Hello\"";
//! let dutch = "[hello]\nmessage = \"Hallo\"\nstate = \"reviewed\"\nsource = \"185f8db32271fe25\"";
//! let own = [("catalog.toml", "prefix = \"acme\""), ("en.toml", english), ("nl.toml", dutch)];
//! // A machine wrote the core's Dutch, so it is shown where drafts are.
//! let faults = |found: Vec<lunarlight_catalog::Finding>| found[0].to_string();
//! let mut catalogs = Catalogs::new().drafts();
//! for files in [own].into_iter().chain(lunarlight_moth::CATALOGS) {
//!     catalogs = catalogs.with(&Catalog::read(files, Limits::new())?).map_err(faults)?;
//! }
//!
//! // Its languages, the first for whoever asks for none of them.
//! let languages = Languages::new("en".parse()?, catalogs)
//!     .and("nl".parse()?)
//!     .by(Source::Choice("language".to_owned()))
//!     .by(Source::Header);
//!
//! async fn hello(language: Language) -> String {
//!     language.say(&Sentence::plain("acme.hello", "Hello")).text
//! }
//! let app = App::new(()).readers(languages).get("/", hello)?;
//!
//! let host = answered(TestHost::start(app))??;
//! host.get("/").header("accept-language", "nl-BE, en;q=0.5").answer()?.text("Hallo")?;
//! host.get("/").answer()?.text("Hello")?;
//! host.get("/none")
//!     .header("accept-language", "nl")
//!     .answer()?
//!     .member("kind", &"not_found".into())?
//!     .header("content-language", "nl")?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Where the language is found
//!
//! The application says which languages it has, and names each [`Source`] in
//! the order it is asked: the first part of the path, a cookie, and
//! `Accept-Language`. The first that names one of the application's languages
//! settles it, and with none the first language stands. There is no source an
//! application did not name.
//!
//! A language is offered because the application says so, and not because a
//! catalog has it, so a page and the refusal beside it are in one language.
//! A message that is not in that language is told in English.
//!
//! # A page, a mail and a problem
//!
//! - A handler takes a [`Language`], and says each of its sentences with
//!   [`Language::say`], from the functions `lunarlight-check messages
//!   --write` writes of the application's own catalog. What it says comes
//!   with the language it is in, which is a page's `lang` and its
//!   `Content-Language`.
//! - A page of several sentences says them [`Language::together`], so that all
//!   of them are in one language, and so does a mail to whoever sent the
//!   request. One to anybody else is rendered by the `Catalogs` in the language
//!   the application keeps of them.
//! - A refusal and a problem made of messages are told by the application's
//!   pipeline, with `Content-Language`. The log stays in English.
//!
//! # Caches
//!
//! An answer whose text was chosen by a header says so in its `Vary`, so a
//! cache hands nobody a page in another's language. It names the headers that
//! were asked, and none where the path settled the language: an address of
//! its own for each language is what a cache and a search engine read best.
//!
//! A page with an entity tag of its own needs another in each language, which
//! [`Language::etag`] makes of the one it has.
//!
//! # Its place
//!
//! A feature crate is a part an application may leave out, builds for both
//! wasm32 targets, and reaches no runtime. This one names Moth's core and the
//! components. It has no error: a catalog with a fault is refused as it is
//! added to `Catalogs`, before there is an application.
//!
//! How a language writes a number, a list or a date is large data, so each
//! is a feature, `numbers`, `lists` and `dates`, off by default.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod language;
mod languages;

pub use language::Language;
pub use languages::{Languages, Source};
