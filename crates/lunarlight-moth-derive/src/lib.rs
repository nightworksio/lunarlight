//! Moth's derives: each writes an `impl` an application otherwise writes by
//! hand, a line for each field of a struct.
//!
//! Nothing needs this crate. Each trait a derive writes is written by hand
//! against public API, as the documentation of its own crate shows first,
//! and a derive writes that same `impl` and nothing else.
//!
//! # A type's schema
//!
//! `lunarlight-moth-contract` holds a body to the JSON Schema its type
//! says, a constant written beside the type:
//!
//! ```
//! use lunarlight_moth_contract::Typed;
//!
//! struct NewNote {
//!     text: String,
//!     stars: Option<u8>,
//! }
//!
//! impl Typed for NewNote {
//!     const NAME: &str = "NewNote";
//!     const SCHEMA: &str = r#"{
//!         "type": "object",
//!         "properties": {
//!             "text": {"type": "string", "minLength": 1, "maxLength": 80},
//!             "stars": {"type": "integer", "format": "uint8", "minimum": 1, "maximum": 5}
//!         },
//!         "required": ["text"]
//!     }"#;
//! }
//! ```
//!
//! [`Typed`] writes it from the fields, each rule a word of the field's
//! `#[schema(…)]`, and the schema with no white space:
//!
//! ```
//! use lunarlight_moth_contract::Typed;
//! use lunarlight_moth_derive::Typed;
//!
//! #[derive(Typed)]
//! struct NewNote {
//!     #[schema(min_length = 1, max_length = 80)]
//!     text: String,
//!     #[schema(minimum = 1, maximum = 5)]
//!     stars: Option<u8>,
//! }
//!
//! assert_eq!(NewNote::NAME, "NewNote");
//! assert_eq!(
//!     NewNote::SCHEMA,
//!     concat!(
//!         r#"{"type":"object","properties":{"#,
//!         r#""text":{"type":"string","minLength":1,"maxLength":80},"#,
//!         r#""stars":{"type":"integer","format":"uint8","minimum":1,"maximum":5}"#,
//!         r#"},"required":["text"]}"#,
//!     )
//! );
//! ```
//!
//! # What a derive refuses
//!
//! A derive reads a struct as it is written and knows no type by more
//! than its name. What it cannot write well it refuses while the
//! application is compiled, at the place that is off, with what to write
//! there: a word it does not know, a rule the field's type takes none
//! of, a bound the type does not hold. A struct it does not read, one
//! that takes a parameter or has no named field, keeps its `impl` by hand.
//!
//! # Where it stands
//!
//! No crate of Moth names this one, for its tests either: it stands above
//! every other in the architecture table, alone, and an application that
//! wants the shorter spelling names it beside the crate whose trait it
//! derives. Its row lists the three outside crates a procedural macro is
//! written with, `proc-macro2`, `quote` and `syn`.
//!
//! A procedural macro is built for the machine that compiles an
//! application and runs in the compiler, so this is no core crate: no
//! wasm32 build compiles it, and it is in no application that runs.
//!
//! The `impl` a derive writes names its trait by the crate's own name,
//! `::lunarlight_moth_contract::Typed`, so the application names that
//! crate in its manifest under the name it is published by.

#![forbid(unsafe_code)]

use proc_macro::TokenStream;

mod input;
mod schema;
#[cfg(test)]
mod testing;
mod words;

/// Writes `lunarlight_moth_contract::Typed` for a struct: its name, and
/// the JSON Schema of an object with a member for each field.
///
/// A field's type says its member's:
///
/// | The field | Its member |
/// |---|---|
/// | `String` | `{"type":"string"}` |
/// | `bool` | `{"type":"boolean"}` |
/// | `f32`, `f64` | `{"type":"number"}` |
/// | `i64` | `{"type":"integer"}` |
/// | `i8`, `i16`, `i32` | an integer of the `format` `int8`, `int16`, `int32`, between the least and the most it holds |
/// | `u8`, `u16`, `u32` | an integer of the `format` `uint8`, `uint16`, `uint32`, between 0 and the most it holds |
/// | `u64`, `usize` | an integer of the `format` `uint64`, `uint`, of 0 at least |
/// | `isize` | an integer of the `format` `int` |
/// | `Vec<T>` | `{"type":"array","items":…}`, of `T`'s |
/// | `Option<T>` | `T`'s, and the member is not `required` |
/// | any other name | `{"$ref":"#/$defs/Name"}`, and `uses` adds the type |
///
/// A type is read by the last name of its path as the field writes it,
/// so an alias of `String` is taken for a type of the contract's, and the
/// compiler says it is not `Typed`. A type named so is `Typed` under its
/// own name, as one this derive writes is.
///
/// The words of a field's `#[schema(…)]`, parted by commas:
///
/// | The word | What it says |
/// |---|---|
/// | `name = "…"` | the member's name, where it is not the field's |
/// | `optional` | the member is not `required`, as one serde gives a default is not |
/// | `min_length = 1`, `max_length = 80` | `minLength` and `maxLength`, of a `String` |
/// | `minimum = 1`, `maximum = 5` | `minimum` and `maximum`, of a number, each a whole number |
/// | `format = "email"` | `format`, of a `String`: one a schema asserts |
///
/// A member's name is the field's own unless `name` gives it, so a field
/// serde renames is given the same name here.
///
/// ```
/// use lunarlight_moth_contract::{Described, Typed, Types};
/// use lunarlight_moth_derive::Typed;
///
/// #[derive(Typed)]
/// struct Owner {
///     #[schema(name = "ownerEmail", format = "email")]
///     email: String,
/// }
///
/// #[derive(Typed)]
/// struct Note {
///     owners: Vec<Owner>,
///     #[schema(optional)]
///     pinned: bool,
/// }
///
/// assert_eq!(
///     Owner::SCHEMA,
///     r#"{"type":"object","properties":{"ownerEmail":{"type":"string","format":"email"}},"required":["ownerEmail"]}"#
/// );
/// assert_eq!(
///     Note::SCHEMA,
///     r##"{"type":"object","properties":{"owners":{"type":"array","items":{"$ref":"#/$defs/Owner"}},"pinned":{"type":"boolean"}},"required":["owners"]}"##
/// );
///
/// // The same as `uses` written by hand: the contract holds `Owner` too.
/// struct ByHand;
///
/// impl Typed for ByHand {
///     const NAME: &str = "Note";
///     const SCHEMA: &str = Note::SCHEMA;
///
///     fn uses(types: &mut Types) {
///         types.add::<Owner>();
///     }
/// }
///
/// assert_eq!(Described::of::<Note>(), Described::of::<ByHand>());
/// ```
///
/// A word that is off is an error of the compiler's at that word. A rule
/// of another type's:
///
/// ```compile_fail
/// #[derive(lunarlight_moth_derive::Typed)]
/// struct Note {
///     #[schema(minimum = 1)]
///     text: String,
/// }
/// ```
///
/// A bound the type does not hold:
///
/// ```compile_fail
/// #[derive(lunarlight_moth_derive::Typed)]
/// struct Note {
///     #[schema(maximum = 256)]
///     stars: u8,
/// }
/// ```
///
/// A lower bound above the higher:
///
/// ```compile_fail
/// #[derive(lunarlight_moth_derive::Typed)]
/// struct Note {
///     #[schema(min_length = 5, max_length = 4)]
///     text: String,
/// }
/// ```
///
/// A format no schema asserts:
///
/// ```compile_fail
/// #[derive(lunarlight_moth_derive::Typed)]
/// struct Note {
///     #[schema(format = "e-mail")]
///     text: String,
/// }
/// ```
///
/// A word the derive does not know, and one written twice:
///
/// ```compile_fail
/// #[derive(lunarlight_moth_derive::Typed)]
/// struct Note {
///     #[schema(rename = "body")]
///     text: String,
/// }
/// ```
///
/// ```compile_fail
/// #[derive(lunarlight_moth_derive::Typed)]
/// struct Note {
///     #[schema(name = "body", name = "text")]
///     text: String,
/// }
/// ```
///
/// A word given what it does not take, and an attribute of no word:
///
/// ```compile_fail
/// #[derive(lunarlight_moth_derive::Typed)]
/// struct Note {
///     #[schema(min_length = "1")]
///     text: String,
/// }
/// ```
///
/// ```compile_fail
/// #[derive(lunarlight_moth_derive::Typed)]
/// struct Note {
///     #[schema]
///     text: String,
/// }
/// ```
///
/// `optional` on a field that is an `Option`, which is left out already:
///
/// ```compile_fail
/// #[derive(lunarlight_moth_derive::Typed)]
/// struct Note {
///     #[schema(optional)]
///     text: Option<String>,
/// }
/// ```
///
/// Two fields of one member's name:
///
/// ```compile_fail
/// #[derive(lunarlight_moth_derive::Typed)]
/// struct Note {
///     text: String,
///     #[schema(name = "text")]
///     body: String,
/// }
/// ```
///
/// A field of a type the derive does not read, and a struct it does not:
///
/// ```compile_fail
/// #[derive(lunarlight_moth_derive::Typed)]
/// struct Note {
///     text: &'static str,
/// }
/// ```
///
/// ```compile_fail
/// #[derive(lunarlight_moth_derive::Typed)]
/// struct Note<T> {
///     text: T,
/// }
/// ```
///
/// ```compile_fail
/// #[derive(lunarlight_moth_derive::Typed)]
/// struct Note(String);
/// ```
///
/// ```compile_fail
/// #[derive(lunarlight_moth_derive::Typed)]
/// #[schema(name = "NewNote")]
/// struct Note {
///     text: String,
/// }
/// ```
#[proc_macro_derive(Typed, attributes(schema))]
pub fn typed(written: TokenStream) -> TokenStream {
    input::handed(schema::derive(written.into())).into()
}
