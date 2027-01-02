//! A file, TOML or JSON, walked a key at a time.
//!
//! Only a few paths of a Wrangler file are read, none more than five steps
//! deep, so each is asked for by its path, and the file is never read into
//! a tree of its own: a float or a date elsewhere in it, which `toml` reads
//! no value of, leaves these whole, and no file nests deep enough here to
//! matter.

use lunarlight_json::{Document, Node, Options, Value as Json};
use lunarlight_toml::{Limits, Toml, Value as Setting};

use crate::error::WranglerError;

/// What a file holds at a path, however it is written.
pub(crate) trait Walk {
    /// Whether the file sets anything at `path`.
    fn is_set(&self, path: &[String]) -> bool;

    /// The text at `path`, where it holds one.
    fn text(&self, path: &[String]) -> Option<String>;

    /// How many items the array at `path` holds, where it holds one.
    fn items(&self, path: &[String]) -> Option<usize>;

    /// The keys of the table at `path`, in the order the file writes them,
    /// where it holds one.
    fn keys(&self, path: &[String]) -> Option<Vec<String>>;
}

/// A wrangler.toml, read.
pub(crate) struct TomlFile(Toml);

impl TomlFile {
    pub(crate) fn read(text: &str) -> Result<Self, WranglerError> {
        Toml::read(text, Limits::new())
            .map(Self)
            .map_err(WranglerError::Toml)
    }
}

impl Walk for TomlFile {
    fn is_set(&self, path: &[String]) -> bool {
        self.0.span(path).is_some()
    }

    fn text(&self, path: &[String]) -> Option<String> {
        match self.0.get(path)? {
            Setting::Text(text) => Some(text),
            _ => None,
        }
    }

    fn items(&self, path: &[String]) -> Option<usize> {
        self.0.len(path)
    }

    fn keys(&self, path: &[String]) -> Option<Vec<String>> {
        self.0.keys(path)
    }
}

/// A wrangler.json or a wrangler.jsonc, read.
pub(crate) struct JsonFile<'t>(Document<'t>);

impl<'t> JsonFile<'t> {
    /// Reads `plain`, a file's text with its comments and its commas
    /// before a closing bracket blanked, as [`blanked`] writes it.
    pub(crate) fn read(plain: &'t str) -> Result<Self, WranglerError> {
        lunarlight_json::parse(plain, &Options::new())
            .map(Self)
            .map_err(WranglerError::Json)
    }

    /// The value at `path`: a step into an object is a key, and into an
    /// array an index. Of a key written twice, the last is the one read, as
    /// JavaScript reads it.
    fn node(&self, path: &[String]) -> Option<Node<'_>> {
        let mut node = self.0.root();
        for step in path {
            node = match node.value() {
                Json::Object(object) => object.get(step)?,
                Json::Array(array) => array.get(step.parse().ok()?)?,
                _ => return None,
            };
        }
        Some(node)
    }
}

impl Walk for JsonFile<'_> {
    fn is_set(&self, path: &[String]) -> bool {
        self.node(path).is_some()
    }

    fn text(&self, path: &[String]) -> Option<String> {
        self.node(path)?.as_str().map(str::to_owned)
    }

    fn items(&self, path: &[String]) -> Option<usize> {
        match self.node(path)?.value() {
            Json::Array(array) => Some(array.len()),
            _ => None,
        }
    }

    fn keys(&self, path: &[String]) -> Option<Vec<String>> {
        match self.node(path)?.value() {
            Json::Object(object) => {
                let keys = object.members().map(|member| member.name().to_owned());
                Some(keys.collect())
            }
            _ => None,
        }
    }
}

/// Where a reader of JSON with comments is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum At {
    Json,
    Text,
    /// Just after a backslash in a text.
    Escaped,
    /// In a comment that ends with its line.
    Line,
    /// In a comment that ends with `*/`.
    Block,
}

/// `text`, JSON with comments as Wrangler reads it, written as JSON: every
/// comment and every comma before a closing bracket blanked, each byte of
/// them a space but a line's end, so that what `json` refuses is at the
/// line and the column it is at in the file.
///
/// Other tools read their own files so, and a caller that reads one of those
/// hands it over alike.
///
/// ```
/// let plain = lunarlight_wrangler::blanked("{\"a\": 1, // one\n}");
/// assert_eq!(plain, "{\"a\": 1        \n}");
/// ```
#[must_use]
pub fn blanked(text: &str) -> String {
    trailed(&uncommented(text))
}

/// `text` with each comment blanked.
fn uncommented(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut at = At::Json;
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        let next = characters.peek().copied();
        let plain = &mut plain;
        at = match at {
            At::Json => match character {
                '/' if next == Some('/') => opened(plain, &mut characters, At::Line),
                '/' if next == Some('*') => opened(plain, &mut characters, At::Block),
                _ => outside(plain, character),
            },
            At::Text | At::Escaped => inside(plain, character, at),
            At::Line => match character {
                '\n' | '\r' => kept(plain, character, At::Json),
                _ => blank(plain, character, At::Line),
            },
            At::Block => match character {
                '\n' | '\r' => kept(plain, character, At::Block),
                '*' if next == Some('/') => opened(plain, &mut characters, At::Json),
                _ => blank(plain, character, At::Block),
            },
        };
    }
    plain
}

/// Keeps `character`, read outside a text, which opens one where it is a
/// quote.
fn outside(plain: &mut String, character: char) -> At {
    let then = if character == '"' { At::Text } else { At::Json };
    kept(plain, character, then)
}

/// Keeps `character`, read in a text, `at` saying whether it follows a
/// backslash: a quote that does not ends the text.
fn inside(plain: &mut String, character: char, at: At) -> At {
    let then = match (at, character) {
        (At::Text, '\\') => At::Escaped,
        (At::Text, '"') => At::Json,
        _ => At::Text,
    };
    kept(plain, character, then)
}

/// Keeps `character`, and goes on `then`.
fn kept(plain: &mut String, character: char, then: At) -> At {
    plain.push(character);
    then
}

/// Blanks `character`, and goes on `then`.
fn blank(plain: &mut String, character: char, then: At) -> At {
    for _ in 0..character.len_utf8() {
        plain.push(' ');
    }
    then
}

/// Blanks the two characters that open or close a comment, the second
/// taken from `characters`, and goes on `then`.
fn opened(
    plain: &mut String,
    characters: &mut std::iter::Peekable<std::str::Chars<'_>>,
    then: At,
) -> At {
    characters.next();
    plain.push_str("  ");
    then
}

/// `plain`, JSON with no comments, with each comma before a closing bracket
/// blanked.
fn trailed(plain: &str) -> String {
    let mut written = String::with_capacity(plain.len());
    let mut at = At::Json;
    for (index, character) in plain.char_indices() {
        at = match at {
            At::Json if character == ',' && closes(plain, index) => {
                blank(&mut written, character, At::Json)
            }
            At::Json => outside(&mut written, character),
            // No comment is left, so a text is all there is to be in.
            At::Text | At::Escaped | At::Line | At::Block => inside(&mut written, character, at),
        };
    }
    written
}

/// Whether the comma at `index` of `plain` is the last of an object or an
/// array: what follows it but blanks is a closing bracket.
fn closes(plain: &str, index: usize) -> bool {
    let after = plain.get(index.saturating_add(1)..).unwrap_or_default();
    after
        .trim_start_matches([' ', '\t', '\n', '\r'])
        .starts_with(['}', ']'])
}

#[cfg(test)]
mod tests;
