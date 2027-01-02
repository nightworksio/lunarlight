//! Layer 1, values: what a code generator writes for each language it
//! writes, so that what it writes compiles and says what it was given.
//!
//! A generator of SDKs, of typed accessors or of a plugin's code takes
//! names and texts from a description someone else wrote, and writes them
//! into code in several languages. Each such generator writes the same
//! few pieces again, and each gets a different one wrong:
//!
//! - a field called `type` that does not compile in Rust;
//! - a class called `List` that does not in PHP;
//! - `IPv4` cased two ways in two languages;
//! - a description with `*/` in it that ends a comment early;
//! - a description with a block of code in it that `cargo test` runs;
//! - a `$` that PHP works out as a variable;
//! - a right-to-left override that shows a literal backwards.
//!
//! They are written once here, for [`Language::Rust`],
//! [`Language::TypeScript`], [`Language::Php`], [`Language::Python`],
//! [`Language::Go`], [`Language::Java`] and [`Language::Swift`]:
//!
//! - `lunarlight-named`'s [`words`](lunarlight_named::words) and
//!   [`Casing`]: a name split into words and joined in any case, by one
//!   rule for acronyms and digits.
//! - [`Language::reserved`], [`Language::unreserved`] and
//!   [`Language::identifier`]: the words a name cannot be in each
//!   [`Place`], each list cited, and a name kept clear of them.
//! - [`Scope`]: the names of one scope, each of its own. A name that is
//!   taken is numbered as the generator numbers one, or a text is cased
//!   and reported as a typed [`ScopeError`]: a text that gives no name, two
//!   sources that give one, a word the language keeps, a letter beyond
//!   ASCII that a name would leave out.
//! - [`Language::literal`]: a string literal that reads back as exactly its
//!   text, in a [`Style`] where the language leaves a choice.
//! - [`property`]: a property's name as TypeScript writes one, bare where
//!   that is the same name and quoted where it is not, and `__proto__`
//!   where it is a name and nothing else.
//! - [`Writer`]: lines indented by an [`Indent`], with doc comments and
//!   comments in the form of each language, which nothing in their text
//!   can end early.
//! - [`inert`] and [`span`]: a text from anywhere written for a doc
//!   comment so that it stays plain text to whatever reads one, with no
//!   block rustdoc or `doctest` runs, no tag, no link and no HTML; and one
//!   written as inline code that its own backticks cannot end.
//! - [`Generator`]: the types of a client, written from the model of a
//!   JSON Schema (`lunarlight_schema::Model`) with the pieces above, a
//!   [`File`] for each type: serde's structs and enums in Rust, interfaces
//!   in TypeScript, classes with phpstan's types in PHP and dataclasses in
//!   Python. A field that may be left out is told apart from one that may
//!   be null in each. [`Generator::open`] writes types that hold a value
//!   the schema does not name yet, for a client released apart from its
//!   service, and [`Generator::shapes`] writes PHP as phpstan's types of the
//!   arrays `json_decode` gives and Python as a `TypedDict` for each object.
//!   A description is written through [`inert`],
//!   unless [`Generator::live_markdown`] keeps its Markdown for a schema the
//!   caller vouches for: in Rust it still holds no block of code, so
//!   `cargo test` runs none. Two names a language writes alike are a
//!   [`Collided`],
//!   and [`Generator::kept`] keeps no file the language's own grammar does
//!   not read back.
//! - What the model marks as a secret is in no printed form of a type, nested
//!   ones too: a `_Secret` in Rust and TypeScript, and a field no `repr`,
//!   `var_dump` or `print_r` shows in Python and PHP. A shape would print it,
//!   and is refused as [`Shown`], unless [`Generator::shapes_with_secrets`]
//!   asks for Python's, with a table of where the secrets are, a function that
//!   answers a copy without them, and a dict that prints without them.
//! - [`Generator::defaults`] writes a field as what its schema's `default` says
//!   where it is left out. For Rust, [`Generator::single_option`] writes one
//!   `Option` for a field that may be left out or null, and
//!   [`Generator::fields_in_place`] the fields of a tagged union's variant in
//!   the variant.
//! - [`names`], [`Objects`] and [`named_objects`], for what writes a client
//!   beside those types: the name each type of the model is written by in a
//!   language, the objects a value of one may be, for a language that checks
//!   a value's class when it runs, as PHP does, and which types are objects
//!   at all.
//! - [`Opened`]: which parts of a model [`Generator::open`] opens, asked of
//!   the parts themselves, for what reads a value by the model rather than
//!   by the types, as a client in TypeScript does.
//! - [`WIDTHS`]: each `format` that names how wide a whole number is, with
//!   the Rust type a number of it is held in, the one list of them.
//! - The Rust is written as rustfmt writes it and the TypeScript as
//!   Prettier does, each with its defaults: `cargo fmt --check` and
//!   `prettier --check` pass over the files, however long a schema's names.
//!
//! The answers are in `vectors/codegen/`, for every implementation that
//! reads them, and the TypeScript package and the PHP extension give the same.
//!
//! The two layouts are held to `tests/fixtures/layout.json`, each case of it
//! as rustfmt or Prettier itself writes it. `just codegen-layout` makes it
//! again with both and compares.
//!
//! With the `problem` feature, which is off by default, a [`Collided`], a
//! [`Shown`], an [`Unread`], a [`GenerateError`] and a [`ScopeError`] each explain themselves as
//! a `lunarlight_problem::Problem`.
//!
//! ```
//! use lunarlight_codegen::{Casing, Language, Place, Style, Writer};
//!
//! let field = "type";
//! let name = Language::Rust.identifier(field, Casing::Snake, Place::Member);
//! assert_eq!(name.as_deref(), Some("r#type"));
//!
//! let mut writer = Writer::new(Language::TypeScript);
//! writer
//!     .doc("What kind of note it is.")
//!     .line(&format!(
//!         "const KIND = {};",
//!         Language::TypeScript.literal("it's new", Style::default())
//!     ));
//! assert_eq!(
//!     writer.finish(),
//!     "/** What kind of note it is. */\nconst KIND = \"it's new\";\n",
//! );
//! ```

#![forbid(unsafe_code)]
// A writer counts its lines and its depth, and an overflow there panics in
// a debug build and wraps in a release one. Each count saturates, and a
// depth of more levels than memory holds is never reached.
#![deny(clippy::arithmetic_side_effects)]

mod doc;
mod escape;
mod generate;
mod language;
mod literal;
#[cfg(feature = "problem")]
mod problem;
mod property;
#[cfg(test)]
mod random;
#[cfg(test)]
mod read;
mod reserved;
mod scope;
#[cfg(test)]
mod tables;
mod writer;

pub use doc::{inert, span};
pub use generate::{
    Collided, Collision, File, GenerateError, Generator, Objects, Opened, Shown, Unread, WIDTHS,
    named_objects, names,
};
pub use language::Language;
pub use literal::{Quote, Style};
pub use property::property;
pub use reserved::Place;
pub use scope::{Named, Scope, ScopeError};
pub use writer::{Indent, Writer};

// What this crate's own signatures name of the crates below it, handed on
// so that a caller names it without a dependency of its own: the case a
// name's words are joined in, `named`'s, written there for every component
// that reads a name.
pub use lunarlight_named::Casing;
