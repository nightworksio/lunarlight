//! The formats a type's schema may name.
//!
//! A `format` is a word a schema says about a value, and a schema reads one
//! it does not know as saying nothing. A type that names `emali` would then
//! be held to nothing where its writer meant an address, and its body would
//! pass. So a type names only formats that are known: the ones a value is held
//! to, and the widths a generated type's whole number is written in.

use std::fmt;

use lunarlight_codegen::WIDTHS;
use lunarlight_json::{Node, Options, Value, parse};
use lunarlight_named::{Budget, nearest};
use lunarlight_schema::FORMATS;

use crate::keyword::schemas;

/// The formats of a number that is not whole, as `OpenAPI` names them. What
/// is generated holds a number of either in 64 bits, so neither is read as a
/// width, and both are what a description of a number says.
const FLOATS: [&str; 2] = ["float", "double"];

/// The types a format is said of, which a schema that names no type may be
/// any of.
const TYPES: [&str; 3] = ["string", "integer", "number"];

/// How far a format may be from one that is known and still be taken for it: two edits, which two letters set the other way round are, or
/// one for every three letters of a longer name.
const NEAR: Budget = Budget::new(2, 3);

/// Where the formats are listed, said of a format that is near none.
const LISTED: &str = "; a string's formats are `lunarlight_schema::FORMATS`, a whole number's \
                      `lunarlight_codegen::WIDTHS`, and a number's `float` and `double`";

/// A `format` in a type's schema that is not one known for a value of its
/// type: the type, where the keyword is in its schema, the
/// name written, and the one it most likely meant.
///
/// It names what the schema's author wrote, and nothing of a value that is held
/// to it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Unknown {
    of: String,
    pointer: String,
    name: String,
    meant: Option<&'static str>,
}

impl Unknown {
    /// The `format` of the type `name`'s `schema` that is not one known for its
    /// schema's type, the first in the text where there are several: none where
    /// each is known, or the text is no JSON, which is refused as what it is
    /// where the schema is read.
    ///
    /// A width said of a string, or a string's format of a number, is found as a
    /// name no one knows is: nothing reads it, and no value is held to it, so it
    /// would say what nothing keeps.
    ///
    /// ```
    /// use lunarlight_typed::Unknown;
    ///
    /// let found = Unknown::find("Contact", r#"{"type": "string", "format": "emali"}"#);
    /// assert_eq!(found.and_then(|unknown| unknown.meant()), Some("email"));
    /// ```
    #[must_use]
    pub fn find(name: &str, schema: &str) -> Option<Self> {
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
                let unknown = Self {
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

/// The formats a schema of the type `kind` may name: a string's are the
/// ones a value is held to, a whole number's the widths a generator reads, and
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

#[cfg(test)]
mod tests;
