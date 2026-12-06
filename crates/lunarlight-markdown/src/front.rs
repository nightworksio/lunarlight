//! Front matter: where it is, what its fields say, and a field changed with
//! every other byte left as it was.
//!
//! Front matter is YAML between `---` lines or TOML between `+++` lines, at
//! the start of a document. A field is a text value under the keys that
//! lead to it: `title`, or `seo`, `title` for `title` in the mapping or the
//! table `seo`. Values in lists and arrays, keys that are not text, and
//! values that are not text in TOML are no fields: they are kept as they
//! are, and nothing names them.

mod toml;
mod write;
mod yaml;

use std::ops::Range;

use crate::{Error, Kind, Limits};

/// What front matter is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Language {
    /// YAML, between `---` lines.
    Yaml,
    /// TOML, between `+++` lines.
    Toml,
}

/// How a value is written, so that a new one is written the same way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Style {
    /// YAML without quotes.
    Plain,
    /// YAML between `'`.
    Single,
    /// YAML between `"`.
    Double,
    /// A YAML block that keeps its line ends, after `|`.
    Literal,
    /// A YAML block that folds its lines, after `>`.
    Folded,
    /// TOML between `"`.
    Basic,
    /// TOML between `'`.
    LiteralString,
    /// TOML between `"""`.
    MultilineBasic,
    /// TOML between `'''`.
    MultilineLiteral,
}

/// How a value is laid out, beyond its style: what a new one needs to be
/// written in its place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Layout {
    /// A value on one line, in its style.
    Inline(Style),
    /// A YAML block.
    Block {
        /// `|`, `>-` or the like.
        head: String,
        /// What each of its lines starts with.
        indent: String,
        /// The line end after its last line, if there is one.
        end: String,
        /// The line end between its lines.
        newline: &'static str,
    },
    /// TOML between `"""` or `'''`, with the line end that may follow the
    /// opening quotes, which TOML does not count as part of the value.
    Multiline {
        /// [`Style::MultilineBasic`] or [`Style::MultilineLiteral`].
        style: Style,
        /// The line end after the opening quotes, or nothing.
        open: &'static str,
    },
}

/// A text value of the front matter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    path: Vec<String>,
    value: String,
    at: Range<usize>,
    layout: Layout,
}

impl Field {
    /// The keys that lead to the value, the outermost first.
    #[must_use]
    pub fn path(&self) -> &[String] {
        &self.path
    }

    /// The value, as its language reads it: unquoted, unescaped and, for a
    /// block, with its lines joined.
    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }

    /// Where the value is written in the document, quotes included. A YAML
    /// anchor or tag before the value is not part of it, and is kept when
    /// the value is changed. An empty YAML value is where a new one would be
    /// written: after its `:` or its tag.
    #[must_use]
    pub fn at(&self) -> Range<usize> {
        self.at.clone()
    }

    /// How the value is written.
    #[must_use]
    pub fn style(&self) -> Style {
        match &self.layout {
            Layout::Inline(style) | Layout::Multiline { style, .. } => *style,
            Layout::Block { head, .. } if head.starts_with('>') => Style::Folded,
            Layout::Block { .. } => Style::Literal,
        }
    }

    /// Whether the keys that lead to the value are `path`.
    fn is(&self, path: &[&str]) -> bool {
        self.path.len() == path.len() && self.path.iter().zip(path).all(|(key, named)| key == named)
    }
}

/// A field as a reader finds it, with its place in the front matter's own
/// text.
pub(crate) type Found = (Vec<String>, String, Range<usize>, Layout);

/// Where a document's front matter is.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FrontMatter {
    language: Language,
    whole: Range<usize>,
    inner: Range<usize>,
}

impl FrontMatter {
    /// The front matter at the start of `text`, after a byte order mark if
    /// there is one, or `None`.
    ///
    /// It opens with `---` for YAML or `+++` for TOML, alone on its line
    /// but for spaces and tabs after it, and the same three characters
    /// close it on a line of their own. Without a closing line there is no
    /// front matter. A line ends at `\n`, `\r\n` or `\r`. These are the
    /// rules `CommonMark` parsers that read front matter keep.
    #[must_use]
    pub fn find(text: &str) -> Option<Self> {
        let start = if text.starts_with('\u{feff}') { 3 } else { 0 };
        let mut lines = Lines {
            text,
            rest: text.get(start..).unwrap_or_default(),
        };
        let (first, after) = lines.next()?;
        let marker = fence(text.get(first.clone())?)?;
        let language = if marker == b'-' {
            Language::Yaml
        } else {
            Language::Toml
        };
        let mut before = first.end..after;
        for (line, next) in lines {
            if text.get(line.clone()).and_then(fence) == Some(marker) {
                return Some(Self {
                    language,
                    whole: start..line.end,
                    inner: after..before.start.max(after),
                });
            }
            before = line.end..next;
        }
        None
    }

    /// What it is written in.
    #[must_use]
    pub const fn language(&self) -> Language {
        self.language
    }

    /// Where it is, from its opening fence to the end of its closing one,
    /// without the line end after it.
    #[must_use]
    pub fn whole(&self) -> Range<usize> {
        self.whole.clone()
    }

    /// What is between its fences, without the line end before the closing
    /// one.
    #[must_use]
    pub fn inner(&self) -> Range<usize> {
        self.inner.clone()
    }

    /// Every text value of the front matter of `text`, in the order they
    /// are written.
    ///
    /// # Errors
    ///
    /// [`Kind::TooLarge`] when what is between the fences is longer than
    /// `limits` allows, [`Kind::TooDeep`] when its mappings, tables, lists
    /// or arrays nest deeper, and [`Kind::FrontMatter`] when it is not
    /// written in its language.
    pub fn fields(&self, text: &str, limits: Limits) -> Result<Vec<Field>, Error> {
        if self.inner.len() > limits.bytes {
            let at = self.inner.start + limits.bytes;
            return Err(Error::new(
                Kind::TooLarge {
                    limit: limits.bytes,
                },
                text,
                at,
            ));
        }
        let written = text.get(self.inner.clone()).unwrap_or_default();
        let read = match self.language {
            Language::Yaml => yaml::fields(written, limits.depth),
            Language::Toml => toml::fields(written, limits.depth),
        };
        let mut found = read.map_err(|(kind, at)| Error::new(kind, text, self.inner.start + at))?;
        found.sort_by_key(|(_, _, at, _)| at.start);
        Ok(found
            .into_iter()
            .map(|(path, value, at, layout)| Field {
                path,
                value,
                at: self.inner.start + at.start..self.inner.start + at.end,
                layout,
            })
            .collect())
    }

    /// `text` with the field at `path` holding `value`, and every other
    /// byte as it was.
    ///
    /// The value is written in the field's own style where that reads back
    /// as `value`, and between double quotes where it does not. A YAML
    /// value that would read as another type, such as `yes` or `12`, is
    /// quoted. What is written is read again, and it must give `value` at
    /// `path` and every other field as it was: an anchored YAML value
    /// changes what its aliases say, as YAML means it to.
    ///
    /// # Errors
    ///
    /// Those of [`fields`](Self::fields), [`Kind::NoField`] when no field
    /// is at `path`, [`Kind::DuplicateField`] when two are, and
    /// [`Kind::Unwritable`] when no way of writing `value` reads back as it,
    /// or when the front matter would then be larger than `limits` allow.
    pub fn set(
        &self,
        text: &str,
        path: &[&str],
        value: &str,
        limits: Limits,
    ) -> Result<String, Error> {
        let fields = self.fields(text, limits)?;
        let mut named = fields
            .iter()
            .enumerate()
            .filter(|(_, field)| field.is(path));
        let Some((index, field)) = named.next() else {
            return Err(Error::new(Kind::NoField, text, self.whole.start));
        };
        if let Some((_, second)) = named.next() {
            return Err(Error::new(Kind::DuplicateField, text, second.at.start));
        }
        if field.value == value {
            return Ok(text.to_owned());
        }
        // The field's place was cut from `text` on character boundaries, so
        // both sides of it are there.
        let before = text.get(..field.at.start).unwrap_or_default();
        let after = text.get(field.at.end..).unwrap_or_default();
        // A value written where there was none is set off from the `:` or
        // the tag before it.
        let gap = field.at.is_empty() && !before.ends_with([' ', '\t']);
        for candidate in write::candidates(value, &field.layout) {
            let candidate = if gap {
                format!(" {candidate}")
            } else {
                candidate
            };
            let changed = [before, &candidate, after].concat();
            let moved = self.whole.end + candidate.len() - field.at.len();
            let read_back = Self::find(&changed)
                .filter(|front| front.whole.end == moved)
                .and_then(|front| front.fields(&changed, limits).ok());
            let holds = read_back.is_some_and(|after| {
                after.len() == fields.len()
                    && after
                        .iter()
                        .zip(&fields)
                        .enumerate()
                        .all(|(at, (now, was))| {
                            now.path == was.path
                                && if at == index {
                                    now.value == value
                                } else {
                                    now.value == was.value
                                }
                        })
            });
            if holds {
                return Ok(changed);
            }
        }
        Err(Error::new(Kind::Unwritable, text, field.at.start))
    }
}

/// `text` with the bytes of `range` read as blank lines: each one a space
/// but for the line ends, so that every byte after it is where it was.
pub(crate) fn blanked(text: &str, range: Range<usize>) -> String {
    let blank: String = text
        .get(range.clone())
        .unwrap_or_default()
        .bytes()
        .map(|byte| match byte {
            b'\n' | b'\r' => char::from(byte),
            _ => ' ',
        })
        .collect();
    let before = text.get(..range.start).unwrap_or_default();
    let after = text.get(range.end..).unwrap_or_default();
    [before, &blank, after].concat()
}

/// The fence a line is, `-` or `+`: three of the same character, then
/// nothing but spaces and tabs.
fn fence(line: &str) -> Option<u8> {
    let bytes = line.as_bytes();
    let marker = *bytes.first()?;
    let rest = bytes.get(3..)?;
    let fenced = matches!(marker, b'-' | b'+')
        && bytes.get(..3) == Some(&[marker; 3][..])
        && rest.iter().all(|byte| matches!(byte, b' ' | b'\t'));
    fenced.then_some(marker)
}

/// The lines of a text from a byte on: where each one's content is, and
/// where the next starts. A line ends at `\n`, `\r\n` or `\r`.
///
/// What is left is kept as the end of the text rather than as a byte to
/// count from. Each line is cut off its front, at least a byte at a time,
/// so the lines come to an end whatever the text is.
struct Lines<'t> {
    text: &'t str,
    rest: &'t str,
}

impl Iterator for Lines<'_> {
    type Item = (Range<usize>, usize);

    fn next(&mut self) -> Option<Self::Item> {
        let line = Some(self.rest).filter(|rest| !rest.is_empty())?;
        let content = line.split(['\n', '\r']).next().unwrap_or_default();
        let ending = line.get(content.len()..).unwrap_or_default();
        self.rest = ["\r\n", "\n", "\r"]
            .into_iter()
            .find_map(|end| ending.strip_prefix(end))
            .unwrap_or(ending);
        let at = |rest: &str| self.text.len() - rest.len();
        Some((at(line)..at(ending), at(self.rest)))
    }
}

#[cfg(test)]
mod tests;
