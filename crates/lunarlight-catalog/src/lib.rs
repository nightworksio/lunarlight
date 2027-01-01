//! Layer 2, engines: the messages a crate or an application says to a
//! person, in a TOML file for each language.
//!
//! A text written into code can be translated by nobody who does not read
//! the code, and one copied into a second language of code drifts from the
//! first. So a crate's texts are in one place, its catalog: the directory
//! `messages/` beside its manifest.
//!
//! | File | Holds |
//! |------|-------|
//! | `catalog.toml` | what the catalog is of, and the ids that are retired |
//! | `en.toml` | each message in English, with a note for whoever translates it and the kind of each argument |
//! | `nl.toml`, `pt-BR.toml`, … | each message in that language, how far it is, and which English it was made from |
//!
//! - [`Catalog::read`] reads the files within [`Limits`], and refuses one
//!   that is not written as a catalog's is, at its line.
//! - [`check`] finds everything wrong with what the messages say, and what
//!   is left to translate. A [`Finding`] is a fault, or work to do:
//!   [`FindingKind::is_fault`] tells them apart.
//! - [`check_translation`] finds the same of one message in another
//!   language, a [`Translated`] held to its [`Entry`], with no catalog
//!   around it: for the page a translator writes on.
//! - [`agreed`] holds several catalogs to one another: one English text is
//!   put into a language one way in all of them, but for a pair a catalog
//!   keeps [`Apart`] on purpose.
//! - [`source_of`] is what a translation names the English it was made from
//!   by, so that one made from older words is found.
//!
//! ```toml
//! # messages/en.toml
//! [tag.too_long]
//! note = "A language tag, such as nl-BE, was longer than one is read."
//! message = "the language tag is longer than {$most :integer useGrouping=never} bytes"
//! arguments.most = { kind = "whole", shown = "public" }
//! ```
//!
//! ```toml
//! # messages/nl.toml
//! [tag.too_long]
//! message = "de taaltag is langer dan {$most :integer useGrouping=never} bytes"
//! state = "draft"
//! source = "4fb427c1eff17538"
//! ```
//!
//! # A message
//!
//! A message is one of Unicode `MessageFormat` 2, read by
//! `lunarlight-messageformat`. Its id is the catalog's prefix and its key
//! path, `locale.tag.too_long`.
//!
//! Each argument is declared with its kind, one of [`ArgumentKind`], and
//! with `shown`, which says whether whoever reads the message may see it:
//! `public` or `private`. A catalog that leaves either out is refused. A
//! text a stranger sent, or a path on the machine the program runs on, is
//! private, and `lunarlight-said` keeps it back.
//!
//! A text says whose it is, by `holds`, as [`Holds`] has it. A `name` is the
//! same in every language. The `words` of somebody else, such as a server's,
//! are introduced by a colon or in quotes wherever they are shown. A sentence
//! of our own is neither: handed over as a text it would stay in English, so
//! it is an argument of the kind `message`.
//!
//! Words an application wrote itself, such as a phrase of its own settings,
//! are an argument of the kind `phrase`: "the bot will {$what}". No catalog
//! has them, so every language writes them as they are and the sentence
//! stays in its reader's language, where a message no catalog has would
//! send it whole to English. A phrase needs no `holds`: it is neither a
//! name nor a stranger's words.
//!
//! A message that a stranger reads in English, as a problem's document has
//! it, is in a group `catalog.toml` lists under `sentences`. A private
//! argument in one is a fault, and its function answers a
//! `lunarlight_said::Sentence`, the one thing such a document takes.
//!
//! A text a stranger sent is quoted by `{$subtag :lunarlight:quoted}`,
//! [`QUOTED`], a function of our own: in double quotes, with what hides in
//! it escaped.
//!
//! # A length
//!
//! A message shown where a longer text is cut, such as a chat's button,
//! says the most characters it is: `most = 75` beside its `message`. A
//! character is a Unicode scalar value, so `é` and `😀` are one each.
//!
//! [`check`] measures the text as it is sent: its longest variant, each
//! argument as long as the `most` it declares, and in a language read
//! from the right two marks more around each value. Every language is
//! held to the English's most, and a message longer is a fault.
//!
//! An argument of such a message declares a `most` of its own, or the
//! message is a fault: its length is told, never guessed. It counts what
//! the message writes of it, quotes and separators included, and a private
//! one counts as no fewer than `[withheld]`.
//!
//! An argument of the kind `message` says the most the message it is given
//! writes: its longest variant, each number in it as long as that
//! message's own `most` says. Which message is given is the caller's to
//! know, so the argument says it, the inner message's own `most` where it
//! has one.
//!
//! A length of time says its `most` in characters too, the longest words
//! any language writes for the times the caller gives. Worked out from the
//! longest time instead, it would hold no bound: a day less a second is
//! written in seconds.
//!
//! # An id
//!
//! A message that is reworded keeps its id, and its translations are stale
//! until someone looks at them. One that means something else, or takes
//! other arguments, is another message with an id of its own. The old id is
//! listed as [`Retired`] with its successor, stays listed for good, and is
//! never given to a message again. [`dropped`] finds an id that an earlier
//! version of the catalog had and this one lists nowhere.
//!
//! # The code
//!
//! With the `generate` feature, which is off by default,
//! `Catalog::code` writes the code that says the messages in English: a
//! Rust module, and a module for the crate's TypeScript twin, each with a
//! function for a message, over `lunarlight-said`. The files are kept beside
//! the code that calls them, and a test holds them to the catalog.
//!
//! It writes a module for a Python package, and a file for a Go, a Swift and a
//! Java one, too. None of those languages has a `lunarlight-said`, so a function
//! there answers the English as a text, and a message with a list, a time, a
//! size, a quoted text or a number with commas is refused.
//!
//! # Another language
//!
//! [`Catalogs`] holds the messages of several catalogs, an application's and
//! those of the crates it is built with, and puts a `lunarlight_said::Said`
//! into its reader's language: [`Catalogs::render`] answers the text and the
//! language it is in. A message that is a draft, stale or missing is shown
//! in English.
//!
//! How a language writes a number, a list or a date is large data, so each
//! is a feature, `numbers`, `lists` and `dates`, off by default: without the
//! first a number has plain digits. The plural rules are there without any.
//!
//! An [`Error`] says the file, the line and what is wrong. A translation
//! is a stranger's text as often as not, so the key path, which is keys
//! its author wrote, is in neither its message, its `Debug` nor the detail
//! of a problem: [`Error::with_path`] writes it, for the tool that shows the
//! author their own file.
//!
//! With the `problem` feature, which is off by default, an [`Error`]
//! explains itself as a `lunarlight_problem::Problem`.
//!
//! The answers are in `vectors/catalog/`, for every implementation that
//! reads them.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod catalog;
mod catalogs;
mod check;
mod error;
mod fit;
#[cfg(feature = "generate")]
mod generate;
mod length;
mod limits;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
#[cfg(feature = "problem")]
mod problem;
mod read;
mod settings;
mod source;
mod translation;

pub use catalog::{Catalog, SETTINGS, SOURCE};
pub use catalogs::{Catalogs, Quoted, Rendered, WITHHELD};
pub use check::check_translation;
pub use check::{Finding, FindingKind, agreed, check, dropped};
pub use error::{Error, ErrorKind};
pub use fit::QUOTED;
#[cfg(feature = "generate")]
pub use generate::Code;
pub use limits::Limits;
pub use settings::{Apart, Retired, Settings, Target, Written};
pub use source::{ArgumentKind, Declared, Entry, Holds, source_of};
pub use translation::{State, Translated, Translation};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// why a catalog is not read into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];

/// The longest id of a message that is read, in bytes, without the prefix.
/// An id is a few words, and each of its parts is a table of the file.
pub const MOST_ID_BYTES: usize = 128;
