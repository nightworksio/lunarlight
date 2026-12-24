//! The formats a type an application declares may name.
//!
//! A `format` is a word a schema says about a value, and a schema reads one
//! it does not know as saying nothing. A type that names `emali` would then
//! be held to nothing where its writer meant an address, and its body would
//! pass. So a schema the application declares names only formats the
//! contract knows: the ones a body is held to, and the widths a client's
//! whole number is written in.

use std::fmt;

use lunarlight_codegen::WIDTHS;
use lunarlight_json::{Node, Options, Value, parse};
use lunarlight_named::{Budget, nearest};
use lunarlight_schema::FORMATS;

use crate::keyword::schemas;

/// The formats of a number that is not whole, as `OpenAPI` names them. A
/// client holds a number of either in 64 bits, so neither is read as a
/// width, and both are what a description of a number says.
const FLOATS: [&str; 2] = ["float", "double"];

/// The types a format is said of, which a schema that names no type may be
/// any of.
const TYPES: [&str; 3] = ["string", "integer", "number"];

/// How far a format may be from one the contract knows and still be taken
/// for it: two edits, which two letters set the other way round are, or
/// one for every three letters of a longer name.
const NEAR: Budget = Budget::new(2, 3);

/// Where the formats are listed, said of a format that is near none.
const LISTED: &str = "; a string's formats are `lunarlight_schema::FORMATS`, a whole number's \
                      `lunarlight_codegen::WIDTHS`, and a number's `float` and `double`";

/// A `format` in a type's schema that is not one the contract knows for a
/// value of its type: the type, where the keyword is in its schema, the
/// name written, and the one it most likely meant.
///
/// It names what the application wrote in its own schema, and nothing a
/// request carries.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Unknown {
    of: String,
    pointer: String,
    name: String,
    meant: Option<&'static str>,
}

impl Unknown {
    /// The name of the type whose schema names the format.
    #[must_use]
    pub fn of(&self) -> &str {
        &self.of
    }

    /// The JSON Pointer of the `format` keyword in the type's schema.
    #[must_use]
    pub fn pointer(&self) -> &str {
        &self.pointer
    }

    /// The format as the schema names it.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The format of its schema's type it most likely meant, where one is
    /// near it.
    #[must_use]
    pub const fn meant(&self) -> Option<&'static str> {
        self.meant
    }
}

impl fmt::Display for Unknown {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "`{}` at `{}` of `{}`", self.name, self.pointer, self.of)?;
        match self.meant {
            Some(meant) => write!(f, "; did you mean `{meant}`?"),
            None => f.write_str(LISTED),
        }
    }
}

/// Whether the types a contract takes are held to the formats it knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Formats {
    /// The application declares them, so each format is one the contract
    /// knows.
    Known,
    /// They are read from a document another wrote, which names what it
    /// will: a format of any name is kept as it is written.
    Any,
}

impl Formats {
    /// Refuses the type `name` of `schema` where it is held to the formats
    /// the contract knows and names another.
    pub(crate) fn hold(self, name: &str, schema: &str) -> Result<(), Unknown> {
        match self {
            Self::Known => match unknown(name, schema) {
                Some(unknown) => Err(unknown),
                None => Ok(()),
            },
            Self::Any => Ok(()),
        }
    }
}

/// The formats a schema of the type `kind` may name: a string's are the
/// ones a body is held to, a whole number's the widths a client reads, and
/// a number's the two `OpenAPI` has. A value of another type has none.
fn said_of(kind: &str) -> Vec<&'static str> {
    match kind {
        "string" => FORMATS.to_vec(),
        "integer" => WIDTHS.iter().map(|(format, _)| *format).collect(),
        "number" => FLOATS.to_vec(),
        _ => Vec::new(),
    }
}

/// The formats `schema` may name: those of each type it says it is, and of
/// every type where it says none, since its value may then be any.
fn known(schema: Node<'_>) -> Vec<&'static str> {
    let kinds: Vec<&str> = match schema.get("type".into()).map(|kind| kind.value()) {
        Some(Value::String(kind)) => vec![kind],
        Some(Value::Array(kinds)) => kinds.items().filter_map(|kind| kind.as_str()).collect(),
        _ => TYPES.to_vec(),
    };
    kinds.into_iter().flat_map(said_of).collect()
}

/// The `format` of the type `name`'s `schema` that is not one the contract
/// knows for its schema's type, the first in the text where there are
/// several: none where each is known, or the text is no JSON, which is
/// refused as what it is where the schema is read.
///
/// A width said of a string, or a string's format of a number, is refused
/// as a name no one knows is: no client reads it, and no body is held to
/// it, so it would say what nothing keeps.
pub(crate) fn unknown(name: &str, schema: &str) -> Option<Unknown> {
    let document = parse(schema, &Options::new()).ok()?;
    schemas(document.root())
        .into_iter()
        .filter_map(|schema| {
            let format = schema.get("format".into())?;
            let written = format.as_str()?;
            let known = known(schema);
            if known.contains(&written) {
                return None;
            }
            // A name another type has is no slip of the pen: what is wrong
            // is where it is said, which the lists say and a near name of
            // this type would not.
            let elsewhere = TYPES
                .into_iter()
                .flat_map(said_of)
                .any(|other| other == written);
            let meant = if elsewhere {
                None
            } else {
                nearest(written, known, NEAR)
            };
            let unknown = Unknown {
                of: name.to_owned(),
                pointer: format.pointer().to_string(),
                name: written.to_owned(),
                meant,
            };
            Some((format.span().start, unknown))
        })
        .min_by_key(|(at, _)| *at)
        .map(|(_, unknown)| unknown)
}

#[cfg(test)]
mod tests;
