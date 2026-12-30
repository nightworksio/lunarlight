//! Layer 2, engines: files other programs own, edited a value at a time
//! with every other byte as it was.
//!
//! A program that wires itself to others writes into their files: an
//! environment file Docker Compose reads, the INI file a Qt program keeps
//! its settings in, the YAML of a service's configuration, a project's
//! TOML manifest, the PHP arrays of an application's settings and
//! translations. Those files are the other program's, and often a
//! person's too, whose comments say why each setting is what it is.
//!
//! A writer that read the values and wrote them out again would lose every
//! comment and the order the author chose. So each change here rewrites
//! the bytes of one value, and a file read and written back unchanged is
//! the same bytes.
//!
//! - [`Dotenv`] reads an environment file as Compose reads it, quotes, escapes,
//!   `export`, `KEY: value`, a key alone and `$$` among them, and writes a
//!   value so that Compose reads back exactly that value and expands nothing in
//!   it.
//! - [`Ini`] reads an INI file as Qt's settings do: its sections and keys
//!   unescaped, a key's groups parted by `/`, and each value a
//!   [`ini::Value`] of the type Qt reads, text, a list, bytes, a geometry,
//!   no value or a binary stream kept as written; and it writes a value as
//!   Qt writes it.
//! - [`Toml`] is `lunarlight-toml`'s file, beside that crate's values, limits
//!   and errors: it reads a TOML file's structure as a TOML reader does, a
//!   table or a key defined twice refused among it, each value a
//!   [`toml::Value`](lunarlight_toml::Value) of the types every language reads
//!   alike, a whole table among them, which is written as a section of its own
//!   where a header can open it, or in braces wherever it goes,
//!   `token = { secret = "NAME" }`, as a `toml::Value::Inline`. `sectioned`
//!   says which of the two the file writes a table or an array of tables as. It
//!   is read within these [`Limits`], and its refusal is a
//!   [`toml::Error`](lunarlight_toml::Error), which `?` makes this crate's
//!   [`Error`].
//! - [`Php`] reads a PHP file that returns an array, and never runs it:
//!   each value a [`php::Value`], a string's text, an array, or any other
//!   expression, which is kept as written. One can be stepped past, taken
//!   out or written over, and is never read as text nor written.
//!
//! Each of the four is edited with the edits of `lunarlight-json`'s
//! session, which mean what they mean there:
//!
//! - `set` a value the file has, `put` one with what is missing on the way
//!   added, `insert` a key the file or its table lacks, `remove` and
//!   `rename`;
//! - in an environment file, `remove_last` the setting of a key that is
//!   read, where it is set more than once, which brings back the one it hid;
//! - `insert_at` an index among a TOML table's or a PHP array's members;
//! - and in TOML, `push` an item onto an array or an array of tables,
//!   `[[…]]`, `clear` a table so that it is filled again in its place,
//!   `splice` in another file's table or item of an array of tables with
//!   its own bytes, as a preset is taken over, and `comment` what a path
//!   names with a line above it.
//!
//! A key that is missing is refused as [`Kind::NoPath`], a step into a value
//! of another kind as [`Kind::Mismatch`], and a key added that is there as
//! [`Kind::KeyExists`], each within a [`Kind::Toml`] where the file is
//! TOML, under the same name. A PHP value that holds an expression is
//! refused as [`Kind::Php`]. Every other byte stays as it was.
//!
//! - [`path`] reaches a value by a dotted path, `server.auth.token`, in a
//!   YAML, an INI, a `.env`, a TOML, a PHP, a JSON or an XML file alike,
//!   through [`Format`]. YAML is read and edited by `lunarlight-yaml`, TOML
//!   by `lunarlight-toml` and JSON by `lunarlight-json`. In XML, read by
//!   `lunarlight-xml`, a path names an element by its name from the root's
//!   on, or an attribute as `@name`.
//! - [`Regions`] are blocks of another program's file that the caller
//!   writes and owns, between a line that opens one and a line that closes
//!   it, each naming the owner.
//! - [`Marker`] is the first line of a file the caller writes whole, which
//!   carries the SHA-256 of the rest, so that a file somebody changed is
//!   told from one nobody did.
//! - [`Error::toml`] reads a TOML reader's refusal of a program's own settings,
//!   `toml`'s, `toml_edit`'s or the program's check of a value it holds the
//!   span of, into the line, the column and the key path of the setting it is
//!   at, and its message into a [`toml::Reason`](lunarlight_toml::Reason), as
//!   `lunarlight-toml` reads one: so a program that reads its settings from
//!   TOML says where they are wrong as this crate says it of the files it
//!   edits. [`Error::toml_setting`] goes the other way, for a setting the
//!   program refuses by a check of its own after the reader took it: from its
//!   key path to the place it is written. Each carries its reason's
//!   [`fix`](Error::fix), a short sentence that says how to put it right.
//! - [`Limits`] bound the bytes and the lines of a file of any format, a YAML
//!   file's too, before it is read, on the lines its errors are placed on, and
//!   what a YAML file is then read within.
//! - A file of any format past its bytes, its lines or its depth is refused as
//!   `too_large`, `too_many_lines` or `too_deep`, with the limit it passed, and
//!   `Kind::is_bound` tells a bound from a fault.
//! - An [`Error`] says what is wrong and, where the file is the reason,
//!   where: the byte, and the line and the column an editor shows, the
//!   column in characters on the lines the format reads. Where it is about
//!   one setting, it holds that setting's key path, as [`path::get`]
//!   reaches it, in every format. It never quotes the file, the key path
//!   included, which the caller shows where it chooses. With the `problem`
//!   feature, which is off by default, it explains itself as a
//!   `lunarlight_problem::Problem`.
//!
//! Nothing here touches a disk: text goes in and text comes out, so the
//! caller writes a file the way it writes any other.
//!
//! # A line
//!
//! A line ends at `\n`, and a `\r` before it is part of its end, so a file
//! written on Windows is read as the same lines. A lone `\r` is a
//! character of its line, as Compose and Qt read one. A line that is added
//! to a file is written with the line end the file's first line ends with,
//! or `\n` in a file of one line.
//!
//! # Whose a file is
//!
//! A [`Marker`]'s digest is computed one way in every language: SHA-256 of
//! every byte after the first `\n` of the file, as they are, written as 64
//! lower-case hexadecimal digits straight after the caller's prefix on the
//! first line. A `\r` before that `\n` is part of the line end.
//!
//! ```
//! use lunarlight_config::{Dotenv, Format, Limits, Marker, Regions, Standing, Toml, path};
//! use lunarlight_toml as toml;
//!
//! let mut env = Dotenv::read("# Where the stack keeps its data.\nDATA=./data\n", Limits::new())?;
//! env.put("TOKEN", "${OTHER}")?;
//! assert_eq!(env.text(), "# Where the stack keeps its data.\nDATA=./data\nTOKEN=\"\\${OTHER}\"\n");
//! assert_eq!(env.get("TOKEN").map(|value| value.text()), Some("${OTHER}"));
//!
//! let mut manifest = Toml::read("[package]\nversion = \"1.0.0\" # bumped by CI\n", Limits::new())?;
//! manifest.set(&["package", "version"], &toml::Value::Text("1.1.0".to_owned()))?;
//! manifest.put(&["tool", "app", "strict"], &toml::Value::Bool(true))?;
//! assert_eq!(
//!     manifest.text(),
//!     "[package]\nversion = \"1.1.0\" # bumped by CI\n\n[tool.app]\nstrict = true\n",
//! );
//!
//! let qt = "[Preferences]\nWebUI\\Port=8080\n";
//! let steps = path::dotted("Preferences.WebUI.Port")?;
//! let steps: Vec<&str> = steps.iter().map(String::as_str).collect();
//! assert_eq!(path::get(Format::Ini, qt, &steps, &Limits::new())?.as_deref(), Some("8080"));
//! let yaml = "service:\n  port: 80 # inside\n";
//! let changed = path::set(Format::Yaml, yaml, &["service", "port"], "8080", &Limits::new())?;
//! assert_eq!(changed, "service:\n  port: 8080 # inside\n");
//! let xml = "<config>\n  <port>80</port> <!-- inside -->\n</config>\n";
//! let changed = path::set(Format::Xml, xml, &["config", "port"], "8080", &Limits::new())?;
//! assert_eq!(changed, "<config>\n  <port>8080</port> <!-- inside -->\n</config>\n");
//!
//! let regions = Regions::new("# >>> app: ", "# <<< app: ")?;
//! let wired = regions.put("other: settings\n", "proxy", "route: /app\n")?;
//! assert_eq!(regions.within(&wired, "proxy"), Some("route: /app\n"));
//! assert_eq!(regions.without(&wired, "proxy").as_deref(), Some("other: settings\n"));
//!
//! let marker = Marker::new("# app wrote this; sha256 ")?;
//! let written = marker.mark("key: value\n");
//! assert_eq!(marker.check(&written), Standing::Ours("key: value\n"));
//! assert_eq!(marker.check(&written.replace("value", "mine")), Standing::Changed);
//! # Ok::<(), lunarlight_config::Error>(())
//! ```

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

pub mod dotenv;
mod error;
pub mod ini;
mod json;
mod limits;
mod lined;
mod ours;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
pub mod path;
pub mod php;
#[cfg(feature = "problem")]
mod problem;
mod region;
#[cfg(test)]
mod tables;
pub mod xml;

pub use dotenv::Dotenv;
pub use error::{Error, Kind};
pub use ini::Ini;
pub use limits::Limits;
pub use ours::{Marker, Standing};
pub use path::Format;
pub use php::Php;
pub use region::Regions;

// What this crate's own signatures name of the crates below it, handed on
// so that a caller names it without a dependency of its own: a TOML file,
// read and edited by `lunarlight-toml`, as this crate's other formats are.
pub use lunarlight_toml::Toml;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application says
/// why a file of settings is not read, or not changed, in its reader's
/// language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
