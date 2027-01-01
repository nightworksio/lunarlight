//! Layer 1, values: YAML a stranger wrote, read within bounds into the
//! values the core schema of YAML 1.2 says it holds.
//!
//! YAML is where settings, workflows and manifests are kept, and it is the
//! format with the most ways to surprise whoever reads it: an alias that
//! multiplies ten lines into ten thousand million values, a `no` that is a
//! boolean to one reader and text to the next, a tag that asks the reader
//! to build a type of its own.
//!
//! A reader that takes all of it gives each caller another answer. This one
//! takes the part every reader agrees on, and refuses the rest by name.
//!
//! - [`read`] reads the one document of a text into a [`Document`], and
//!   [`read_all`] every document of a stream.
//! - A [`Node`] is a value and where it starts in the text: a [`Value`] is
//!   a null, a boolean, an integer, a float, text, a [`Sequence`] or a
//!   [`Mapping`]. Text is written in a [`Style`], and [`Node::text_at`]
//!   finds where its own text starts, past its anchor and its tag.
//! - [`Options`] hold the bounds: the bytes and the depth of [`Limits`],
//!   and the number of values; and whether a tag is taken, what a plain
//!   `<<` key is, as [`MergeKeys`] says, and which readers an edit quotes
//!   a text for, as [`Quoting`] says.
//! - A [`Yaml`] is a file read once and edited a value at a time, with
//!   every other byte of the text as it was, comments and blank lines among
//!   them: [`Yaml::set`] writes a [`Scalar`] at a path, or a [`Tree`] of
//!   sequences and mappings of them, [`Yaml::put`] adds the keys on the way
//!   that a block mapping does not have, [`Yaml::put_at`] before a member it
//!   names, and [`Yaml::push`], [`Yaml::insert_at`] and [`Yaml::remove_at`]
//!   add an item to a sequence and take one out, in a block or in brackets,
//!   with the comments and the layout around it kept.
//! - An [`Error`] says what is wrong, where, and on which line, and never
//!   quotes the document. With the `problem` feature, which is off by
//!   default, it explains itself as a `lunarlight_problem::Problem`.
//!
//! # Which YAML is read
//!
//! The syntax is YAML 1.2, as `saphyr-parser` reads it: block and flow
//! collections, plain, quoted and block scalars, comments, directives,
//! document markers, anchors and aliases. What a value is follows the
//! **core schema of YAML 1.2.2** (section 10.3), whatever a `%YAML`
//! directive says:
//!
//! | Written without quotes | Is |
//! |------------------------|----|
//! | `null`, `Null`, `NULL`, `~`, or nothing | a null |
//! | `true`, `True`, `TRUE`, `false`, `False`, `FALSE` | a boolean |
//! | `12`, `-12`, `+12`, `0o17`, `0x1f` | an integer |
//! | `1.5`, `1.`, `.5`, `1e3`, `-1.5E-3`, `.inf`, `-.Inf`, `.NAN` | a float |
//! | anything else | text |
//!
//! So `yes`, `no`, `on`, `off`, `y` and `n` are text, as are `1_000`,
//! `0b101`, `1:30`, `2001-12-14` and `-0x1f`: YAML 1.1 read those as
//! booleans, numbers and dates, and the core schema does not. `017` is
//! seventeen, and `0o17` fifteen. A scalar written in quotes or as a block
//! is always text.
//!
//! An integer is 64 bits, signed. A float is the double nearest to what is
//! written, so `1e999` is infinity.
//!
//! A mapping's key is text: what its scalar says, however it is written.
//! `1`, `true` and `~` are the keys `"1"`, `"true"` and `"~"`.
//!
//! An alias is the value its anchor is on: the very same [`Node`], never a
//! copy. A text is read in the time and the memory its own bytes take,
//! however its aliases multiply.
//!
//! # What is refused
//!
//! | In the text | Is refused as |
//! |-------------|---------------|
//! | anything that is not YAML, an alias to an anchor its document does not set | [`Kind::Syntax`] |
//! | no document at all, asked for one | [`Kind::Empty`] |
//! | a second document, asked for one | [`Kind::Documents`] |
//! | any tag: `!!str`, `!!binary`, `!custom`, `!`, but a scalar's where [`Options::tags`] takes them | [`Kind::Tag`] |
//! | a merge key, `<<` without quotes, but where [`Options::merge_keys`] reads it as a key | [`Kind::MergeKey`] |
//! | a key that is a sequence, a mapping or an alias | [`Kind::Key`] |
//! | a key twice in one mapping | [`Kind::DuplicateKey`] |
//! | an alias inside the value it names | [`Kind::Alias`] |
//! | an integer that 64 bits do not hold | [`Kind::Overflow`] |
//! | more bytes than [`Limits`] allow | [`Kind::TooLarge`] |
//! | more values than [`Options::values`] allows, aliases expanded | [`Kind::TooMany`] |
//! | values that say more text than [`Limits`] allow bytes, aliases expanded | [`Kind::TooLong`] |
//! | nesting deeper than [`Limits`] allow, aliases expanded | [`Kind::TooDeep`] |
//!
//! The first of these in the text is the one the error names. Where one
//! value is refused for more than one reason, a tag comes first, then a
//! key that is no scalar, a merge key and a key written twice, then the
//! bounds in the order of the table, then an integer too large.
//!
//! A file of settings may name a value it keeps elsewhere by a tag its own
//! program reads, as `password: !secret db_password` does. With
//! [`Options::tags`], which is off by default, a tagged scalar is read as
//! the text it says, with its tag as written, which [`Node::tag`] answers;
//! a tag is not followed, so `!!int 5` is the text `5`.
//!
//! A merge key is a type of YAML 1.1 that the core schema does not have: to a
//! reader that merges, `<<: *base` copies the members of `base` in, and to one
//! that does not, `<<` is a key like any other.
//!
//! With [`MergeKeys::Plain`], which [`Options::merge_keys`] sets, a plain `<<`
//! is read as the key it is written as, as GitHub reads a workflow; a key twice
//! is refused still, and nothing is ever merged. Written in quotes, `"<<"` is
//! the key `<<` whichever is set.
//!
//! The three bounds on what the text expands to are what refuse a "billion
//! laughs": each value is counted where it is written and again wherever
//! an alias names it, with every value, every key, every byte of text and
//! every level it holds. The count is kept as the text is read, so a text
//! is refused at the first alias that passes a bound, and nothing is ever
//! expanded to find out.
//!
//! Flow collections nest at most 255 deep in the parser, whatever the
//! limits say; a text that passes that is refused as [`Kind::Syntax`].
//!
//! # Editing
//!
//! A file of settings someone else owns is changed one value at a time, and
//! only that value's bytes change.
//!
//! [`Yaml::read`] reads the text as [`read`] does, and keeps the document
//! between edits. [`Yaml::set`] finds the scalar a path names, and writes
//! the new value in its place, in the style the old one was written in
//! where that style holds it.
//!
//! A text written over a block, `|` or `>` and its lines, is a block of the
//! same mark at the same column, its chomping indicator saying how the text
//! ends. In a folded one, after `>`, a line of the text is one line, however
//! long, with an empty line more where the block would join two. A text no
//! block can hold there is plain or quoted.
//!
//! A text is quoted where the core schema would read it as anything else. A
//! file that a reader of YAML 1.1 reads too is edited with
//! [`Options::quoting`] set to [`Quoting::Yaml11`], which also quotes what
//! 1.1 reads as a type of its own: `no`, `on`, `1:30`, `1_000`,
//! `2001-12-14`, `=` and the rest. It quotes a plain `no` that is set to
//! `no`, too.
//!
//! A key that [`Yaml::put`] adds goes in a line of its own after the last
//! member of its block mapping, at the column of its keys, with the text's
//! own line end. [`Yaml::put_at`] writes it before the member at an index,
//! above the comments right above that member. Keys put under a null, as `a:`
//! with nothing after it is, make it a mapping.
//!
//! An item that [`Yaml::push`] or [`Yaml::insert_at`] adds is a line of its
//! own at the column of the others' `-`, or stands in the brackets as the
//! others do, and one that [`Yaml::remove_at`] takes out takes its own lines
//! and nothing else: every comment around it stays, and `[]` is left of a
//! sequence whose last item goes. An item pushed where a null is makes it a
//! sequence.
//!
//! A [`Tree`], a sequence or a mapping of values, is a block where it stands
//! in one: a line for each item and each key, a mapping and a sequence
//! indented past their key as far as the text indents its first of each, two
//! spaces where it has none.
//!
//! Written over a scalar, it goes below the key and
//! leaves the comment beside the key. In brackets it is written in some of its
//! own, and one that holds nothing is `[]` or `{}` anywhere. A sequence or a
//! mapping that is there is never written over, as the comments in it would go
//! with it.
//!
//! A [`Scalar::Tagged`] is written with its tag, `!secret db_password`, where
//! [`Options::tags`] takes tags.
//!
//! Every edit reads the text it writes again before the file takes it, and
//! holds it to the old one event for event, but for the value set, the keys
//! added or the item added or taken out: one that would change any other
//! value is refused, and leaves the file as it was. That read is the only
//! one an edit makes, and its document is the one the next edit starts
//! from.
//!
//! What an edit refuses:
//!
//! | The path | Is refused as |
//! |----------|---------------|
//! | names anything but keys to put, in a file that holds no document | [`Kind::Empty`] |
//! | names a key or an index that is not there (a key, with [`Yaml::set`]) | [`Kind::NoPath`] |
//! | steps into a scalar, or names an item by what is no index | [`Kind::Mismatch`] |
//! | names a sequence or a mapping | [`Kind::NotScalar`] |
//! | reaches its value through an alias or an anchor | [`Kind::Shared`] |
//! | would add a key to a flow mapping | [`Kind::Flow`] |
//! | would add an item to what is no sequence and no null | [`Kind::Mismatch`] |
//! | would write a tag where tags are not taken, or what is none | [`Kind::Tag`] |
//! | takes out an item with an anchor in it | [`Kind::Shared`] |
//! | cannot be edited with every other value as it is, as where a comment left behind would be read as a block's text | [`Kind::Layout`] |
//! | would add a key written in more than 1024 characters, which a reader takes for no key on its line | [`Kind::LongKey`] |
//!
//! ```
//! use lunarlight_yaml::{Options, Scalar, Yaml};
//!
//! let text = "# Where the service is reached.\nservice:\n  url: http://a:80 # inside\n";
//! let mut yaml = Yaml::read(text, &Options::new())?;
//! yaml.set(&["service", "url"], Scalar::Text("http://b:80"))?;
//! assert_eq!(yaml.text(), "# Where the service is reached.\nservice:\n  url: http://b:80 # inside\n");
//! yaml.put(&["service", "port"], Scalar::Integer(80))?;
//! assert!(yaml.text().ends_with("  url: http://b:80 # inside\n  port: 80\n"));
//! # Ok::<(), lunarlight_yaml::Error>(())
//! ```
//!
//! ```
//! use lunarlight_yaml::{Kind, Options, Value, read};
//!
//! let text = "name: deploy\non: push\nretries: 3\nenv: &env {REGION: eu}\njobs:\n  - env: *env\n";
//! let document = read(text, &Options::new())?;
//! let root = document.root();
//! assert_eq!(root.get("name").and_then(|name| name.as_str()), Some("deploy"));
//! // `on` is a key, and no boolean.
//! assert_eq!(root.get("on").and_then(|on| on.as_str()), Some("push"));
//! assert_eq!(root.get("retries").and_then(|retries| retries.as_i64()), Some(3));
//! let job = root.get("jobs").and_then(|jobs| jobs.item(0)).expect("it is there");
//! let region = job.get("env").and_then(|env| env.get("REGION"));
//! assert!(matches!(region.map(|region| region.value()), Some(Value::String("eu"))));
//!
//! // Ten values, named ten times over, four times: more than a hundred
//! // thousand, in five lines.
//! let bomb = "a: &a [x, x, x, x, x, x, x, x, x, x]\n\
//!             b: &b [*a, *a, *a, *a, *a, *a, *a, *a, *a, *a]\n\
//!             c: &c [*b, *b, *b, *b, *b, *b, *b, *b, *b, *b]\n\
//!             d: &d [*c, *c, *c, *c, *c, *c, *c, *c, *c, *c]\n\
//!             e: [*d, *d, *d, *d, *d, *d, *d, *d, *d, *d]\n";
//! let refused = read(bomb, &Options::new()).expect_err("it is refused");
//! assert_eq!(refused.reason(), Kind::TooMany { limit: 100_000 });
//! assert_eq!(refused.line(), 5);
//! # Ok::<(), lunarlight_yaml::Error>(())
//! ```

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod document;
mod edit;
mod error;
mod file;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod offsets;
mod options;
#[cfg(feature = "problem")]
mod problem;
mod read;
mod scalar;
#[cfg(test)]
mod tables;

pub use document::{Document, Key, Mapping, Node, Sequence, Style, Value};
pub use edit::{Scalar, Tree};
pub use error::{Error, Kind};
pub use file::Yaml;
pub use options::{Limits, MergeKeys, Options, Quoting};
pub use read::{read, read_all};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// a refused text into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
