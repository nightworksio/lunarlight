//! Moth's derives: each writes an `impl` an application otherwise writes by
//! hand, a line for each field of a struct.
//!
//! Nothing needs this crate. Each trait a derive writes is written by hand
//! against public API, as the documentation of its own crate shows first,
//! and a derive writes that same `impl` and nothing else.
//!
//! # A row by the names of its columns
//!
//! `lunarlight-sql` reads a row into a struct by the names of its
//! columns, a line for each field:
//!
//! ```
//! use lunarlight_sql::{Columns, Named, SqlError};
//!
//! struct Note {
//!     id: i64,
//!     owner: String,
//!     rank: Option<i32>,
//! }
//!
//! impl Named for Note {
//!     fn named(columns: &mut Columns<'_>) -> Result<Self, SqlError> {
//!         Ok(Self {
//!             id: columns.get("id")?,
//!             owner: columns.get("owner_name")?,
//!             rank: columns.get("rank")?,
//!         })
//!     }
//! }
//! ```
//!
//! [`Named`] writes those lines, each column by its field's name unless
//! the field's `#[column(…)]` names another:
//!
//! ```
//! use lunarlight_moth_derive::Named;
//! use lunarlight_sql::{Columns, Named, SqlError, Value};
//!
//! #[derive(Debug, PartialEq, Named)]
//! struct Note {
//!     id: i64,
//!     #[column(name = "owner_name")]
//!     owner: String,
//!     rank: Option<i32>,
//! }
//!
//! let names = ["rank".to_owned(), "id".to_owned(), "owner_name".to_owned()];
//! let row = vec![Value::Null, Value::Integer(7), Value::Text("ada".to_owned())];
//! let note = Note::named(&mut Columns::new(&names, row)?)?;
//! assert_eq!(note, Note { id: 7, owner: "ada".to_owned(), rank: None });
//! # Ok::<(), SqlError>(())
//! ```
//!
//! # A type's schema
//!
//! `lunarlight-moth-contract` holds a body to the JSON Schema its type
//! says through `lunarlight-typed`'s trait, a constant written beside the
//! type:
//!
//! ```
//! use lunarlight_typed::Typed;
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
//! use lunarlight_moth_derive::Typed;
//! use lunarlight_typed::Typed;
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
//! `::lunarlight_sql::Named` and `::lunarlight_typed::Typed`, so the
//! application names that crate in its manifest under the name it is
//! published by, whether it is an application of Moth's or not.
//!
//! A program that has the trait under another path, such as
//! `lunarlight::typed` through the umbrella, says on each struct which path
//! that is, written as it is for any path:
//!
//! ```
//! use lunarlight_moth_derive::Typed;
//! use lunarlight_typed::Typed;
//!
//! #[derive(Typed)]
//! #[schema(crate = "lunarlight_typed")]
//! struct City {
//!     city: String,
//! }
//!
//! assert_eq!(City::NAME, "City");
//! ```

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

use proc_macro::TokenStream;

mod input;
mod mirror;
mod row;
mod schema;
#[cfg(test)]
mod testing;
mod words;

/// Writes `lunarlight_sql::Named` for a struct: each field read from
/// the column of its name, as `Columns::get` reads it.
///
/// The names are those the database reports for the rows a statement
/// answers, compared whatever the case of their ASCII letters, so the
/// order the statement lists its columns in is none the struct depends
/// on. A field's type is any `Columns::get` reads, and an `Option` reads
/// a column that holds `NULL`.
///
/// The words of a field's `#[column(…)]`, parted by commas:
///
/// | The word | What it says |
/// |---|---|
/// | `name = "…"` | the column's name, where it is not the field's |
/// | `optional` | a row with no such column is read, the field as `None` |
///
/// A field marked `optional` is an `Option`, read as `None` from a row
/// of a statement that leaves the column out, as one of two statements
/// that share the struct does. A column that is there is read as any
/// other is, and refused as any other where it is off.
///
/// ```
/// use lunarlight_moth_derive::Named;
/// use lunarlight_sql::{Columns, Named, SqlError, Value};
///
/// #[derive(Debug, PartialEq, Named)]
/// struct Note {
///     id: i64,
///     #[column(optional)]
///     rank: Option<i32>,
/// }
///
/// let names = ["id".to_owned(), "rank".to_owned()];
/// let with = Note::named(&mut Columns::new(&names, vec![Value::Integer(7), Value::Integer(2)])?)?;
/// assert_eq!(with, Note { id: 7, rank: Some(2) });
///
/// let without = Note::named(&mut Columns::new(&names[..1], vec![Value::Integer(7)])?)?;
/// assert_eq!(without, Note { id: 7, rank: None });
///
/// // The same line written by hand.
/// #[derive(Debug, PartialEq)]
/// struct ByHand {
///     id: i64,
///     rank: Option<i32>,
/// }
///
/// impl Named for ByHand {
///     fn named(columns: &mut Columns<'_>) -> Result<Self, SqlError> {
///         Ok(Self {
///             id: columns.get("id")?,
///             rank: match columns.get("rank") {
///                 Err(SqlError::Missing { .. }) => None,
///                 read => read?,
///             },
///         })
///     }
/// }
///
/// let by_hand = ByHand::named(&mut Columns::new(&names[..1], vec![Value::Integer(7)])?)?;
/// assert_eq!(by_hand, ByHand { id: 7, rank: None });
/// # Ok::<(), SqlError>(())
/// ```
///
/// A word that is off is an error of the compiler's at that word.
/// `optional` on a field that is no `Option`:
///
/// ```compile_fail
/// #[derive(lunarlight_moth_derive::Named)]
/// struct Note {
///     #[column(optional)]
///     rank: i32,
/// }
/// ```
///
/// Two fields that read one column, whatever the case of its letters:
///
/// ```compile_fail
/// #[derive(lunarlight_moth_derive::Named)]
/// struct Note {
///     id: i64,
///     #[column(name = "ID")]
///     key: i64,
/// }
/// ```
///
/// A name of no character, and one that is no text:
///
/// ```compile_fail
/// #[derive(lunarlight_moth_derive::Named)]
/// struct Note {
///     #[column(name = "")]
///     id: i64,
/// }
/// ```
///
/// ```compile_fail
/// #[derive(lunarlight_moth_derive::Named)]
/// struct Note {
///     #[column(name = id)]
///     id: i64,
/// }
/// ```
///
/// A word the derive does not know, one written twice, one given what it
/// does not take, and an attribute of no word:
///
/// ```compile_fail
/// #[derive(lunarlight_moth_derive::Named)]
/// struct Note {
///     #[column(rename = "key")]
///     id: i64,
/// }
/// ```
///
/// ```compile_fail
/// #[derive(lunarlight_moth_derive::Named)]
/// struct Note {
///     #[column(optional, optional)]
///     id: Option<i64>,
/// }
/// ```
///
/// ```compile_fail
/// #[derive(lunarlight_moth_derive::Named)]
/// struct Note {
///     #[column(optional = true)]
///     id: Option<i64>,
/// }
/// ```
///
/// ```compile_fail
/// #[derive(lunarlight_moth_derive::Named)]
/// struct Note {
///     #[column]
///     id: i64,
/// }
/// ```
///
/// A struct the derive does not read: one with no named field, one that
/// takes a parameter, an attribute on the struct, and an `enum`:
///
/// ```compile_fail
/// #[derive(lunarlight_moth_derive::Named)]
/// struct Note(i64);
/// ```
///
/// ```compile_fail
/// #[derive(lunarlight_moth_derive::Named)]
/// struct Note<T> {
///     id: T,
/// }
/// ```
///
/// ```compile_fail
/// #[derive(lunarlight_moth_derive::Named)]
/// #[column(name = "notes")]
/// struct Note {
///     id: i64,
/// }
/// ```
///
/// ```compile_fail
/// #[derive(lunarlight_moth_derive::Named)]
/// enum Note {
///     One,
/// }
/// ```
#[proc_macro_derive(Named, attributes(column))]
pub fn named(written: TokenStream) -> TokenStream {
    input::handed(row::derive(written.into())).into()
}

/// Writes `lunarlight_typed::Typed` for a struct: its name, and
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
/// | any other name | `{"$ref":"#/$defs/Name"}`, `Name` the type's `Typed::NAME`, and `uses` adds the type |
///
/// A type is read by the last name of its path as the field writes it,
/// so an alias of `String` is taken for a type of the contract's, and the
/// compiler says it is not `Typed`. A type of the contract is referred to
/// by the `NAME` it is held by, which the compiler reads from its `impl`:
/// an alias of one, or one whose `NAME` is written by hand as another
/// than its name in Rust, is referred to as the contract holds it.
///
/// The words of a field's `#[schema(…)]`, parted by commas:
///
/// | The word | What it says |
/// |---|---|
/// | `name = "…"` | the member's name, the one serde reads it by |
/// | `optional` | the member is not `required`, where serde says nothing of it |
/// | `min_length = 1`, `max_length = 80` | `minLength` and `maxLength`, of a `String` |
/// | `minimum = 1`, `maximum = 5` | `minimum` and `maximum`, of a number, each a whole number |
/// | `format = "email"` | `format`, of a `String`: one a schema asserts, which `Valid` holds a body to |
///
/// serde reads the body, so the derive reads serde's words where they
/// change a member, and the schema says what serde reads:
///
/// | serde's word | What the member is |
/// |---|---|
/// | `rename = "…"` on a field | named so |
/// | `rename_all = "…"` on the struct | each field's name written by the rule, unless `rename` names it |
/// | `default` on a field or the struct | not `required` |
/// | `skip_serializing_if = "…"` | not `required`, as an answer may leave it out |
/// | `skip` | no member, and its type is not read |
///
/// A `name` that is not the one serde reads is a compile error at the
/// `name`, and so is a `rename` that writes a field by one name and reads it
/// by another. A word that shapes the body otherwise, `flatten`, `tag`,
/// `untagged`, `with`, `transparent`, `skip_serializing` and the like, is
/// refused with the advice to write `impl Typed` by hand. `alias`, `bound`,
/// `borrow`, `crate`, `expecting`, `deny_unknown_fields` and a struct's own
/// `rename` change no member, and are passed over.
///
/// The struct itself carries one word, `crate = "…"`: the path of the crate
/// it has `Typed` from, where that is not `lunarlight-typed` under the name
/// it is published by.
///
/// ```
/// use lunarlight_moth_derive::Typed;
/// use lunarlight_typed::{Described, Typed, Types};
///
/// #[derive(serde::Deserialize, Typed)]
/// struct Owner {
///     #[serde(rename = "ownerEmail")]
///     #[schema(format = "email")]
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
/// An alias of `String`, which is read as a type of the contract's:
///
/// ```compile_fail
/// type Text = String;
///
/// #[derive(lunarlight_moth_derive::Typed)]
/// struct Note {
///     text: Text,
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
