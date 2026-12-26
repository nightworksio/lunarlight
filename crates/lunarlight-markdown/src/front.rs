//! Front matter: where it is, what its fields say, and a field changed with
//! every other byte left as it was.
//!
//! Front matter is YAML between `---` lines or TOML between `+++` lines, at
//! the start of a document. A field is a text value under the keys that
//! lead to it: `title`, or `seo`, `title` for `title` in the mapping or the
//! table `seo`. Values in lists and arrays, and values that are not text,
//! are no fields: they are kept as they are, and nothing names them.
//!
//! YAML is read and set by `lunarlight-yaml`, so front matter that reader
//! refuses is refused here, for its reason: readers of YAML disagree on
//! what a tag, a merge key or a key written twice says, and a field read
//! from such a text could be what another reader reads as something else.
//! `12`, `true` and a value written as nothing are what the core schema of
//! YAML 1.2 says, and no text.
//!
//! TOML is read by `lunarlight-toml`, and a new value is written as it
//! writes a string. Front matter whose structure that reader refuses is
//! refused here: a key or a table written twice, or a string, an array or
//! an inline table that is not written as TOML writes one. So is a
//! number, a date or a time that is not spelt as TOML spells one, though
//! none is a field: front matter is TOML whole, as the generator of the
//! site it is for reads it.

mod toml;
mod write;
mod yaml;

use std::fmt;
use std::ops::Range;

use lunarlight_lines::Ends;

use crate::{Error, Kind, Limits, Options};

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
    /// A value in its style: a YAML scalar, or a TOML string on one line.
    Inline(Style),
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
#[derive(Clone, PartialEq, Eq)]
pub struct Field {
    path: Vec<String>,
    value: String,
    /// Where the value is written. For TOML it ends where the value does,
    /// quotes included, and a new value replaces these bytes; YAML is
    /// written by `lunarlight-yaml`, which finds its own, and it is empty.
    span: Range<usize>,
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

    /// Where the value starts in the document, in bytes: at its quote or
    /// its block's mark, where it has one. A YAML anchor or tag before the
    /// value, and a comment between them, are not part of it. A tagged YAML
    /// value written as nothing is where a new one would be written, after
    /// its tag.
    #[must_use]
    pub const fn at(&self) -> usize {
        self.span.start
    }

    /// How the value is written.
    #[must_use]
    pub fn style(&self) -> Style {
        match &self.layout {
            Layout::Inline(style) | Layout::Multiline { style, .. } => *style,
        }
    }

    /// Whether the keys that lead to the value are `path`.
    fn is(&self, path: &[&str]) -> bool {
        self.path.len() == path.len() && self.path.iter().zip(path).all(|(key, named)| key == named)
    }
}

impl fmt::Debug for Field {
    /// How many keys lead to it, how it is written and where, and not what
    /// it says: front matter may hold a credential, as a site's settings
    /// do.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Field")
            .field("keys", &self.path.len())
            .field("style", &self.style())
            .field("at", &self.span.start)
            .finish_non_exhaustive()
    }
}

/// A field as a reader finds it, with its place in the front matter's own
/// text: where its value is written, which is empty at its start for YAML.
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
        let mut lines = lunarlight_lines::split(text, Ends::All);
        // The mark is on the first line, before the fence.
        let first = lines.next()?;
        let marker = fence(text.get(start..first.content.end)?)?;
        let language = if marker == b'-' {
            Language::Yaml
        } else {
            Language::Toml
        };
        let after = first.whole.end;
        let mut before = first.content.end;
        for line in lines {
            if text.get(line.content.clone()).and_then(fence) == Some(marker) {
                return Some(Self {
                    language,
                    whole: start..line.content.end,
                    inner: after..before.max(after),
                });
            }
            before = line.content.end;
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
    /// are written. `options` say how large and how deep it may be, and
    /// whether YAML's tags are taken; what they say of the document's
    /// syntax does not matter here.
    ///
    /// # Errors
    ///
    /// [`Kind::TooLarge`] when what is between the fences is longer than
    /// the limits allow, [`Kind::TooDeep`] when its mappings, tables, lists
    /// or arrays nest deeper, [`Kind::FrontMatter`] when it is not written
    /// in its language, and [`Kind::Yaml`] when it is YAML that
    /// `lunarlight-yaml` refuses, for the reason it names.
    pub fn fields(&self, text: &str, options: &Options) -> Result<Vec<Field>, Error> {
        let written = self.written(text, options.limits)?;
        let read = match self.language {
            Language::Yaml => yaml::fields(written, &options.yaml()),
            Language::Toml => toml::fields(written, options.limits.most_depth()),
        };
        let mut found =
            read.map_err(|(kind, at)| Error::new(kind, text, self.inner.start.saturating_add(at)))?;
        found.sort_by_key(|(_, _, at, _)| at.start);
        Ok(found
            .into_iter()
            .map(|(path, value, at, layout)| Field {
                path,
                value,
                span: self.inner.start.saturating_add(at.start)
                    ..self.inner.start.saturating_add(at.end),
                layout,
            })
            .collect())
    }

    /// What is between the fences of `text`, within `limits`.
    fn written<'t>(&self, text: &'t str, limits: Limits) -> Result<&'t str, Error> {
        if self.inner.len() > limits.most_bytes() {
            let at = self.inner.start.saturating_add(limits.most_bytes());
            return Err(Error::new(
                Kind::TooLarge {
                    limit: limits.most_bytes(),
                },
                text,
                at,
            ));
        }
        Ok(text.get(self.inner.clone()).unwrap_or_default())
    }

    /// `text` with the value at `path` holding `value`, and every other
    /// byte as it was.
    ///
    /// YAML is written as `lunarlight_yaml::edit::set` writes it: in the
    /// value's own style where that style holds the new one, a block after
    /// `|` or `>` among them, quoted where it would read as another type,
    /// such as `12` or `true`, and over any scalar `path` names, a value of
    /// no field such as one written as nothing among them.
    ///
    /// With [`Options::yaml_quoting`] a text that YAML 1.1 reads as another
    /// type, such as `no` or `2001-12-14`, is quoted too. YAML refuses a value reached through an anchor or
    /// an alias, which would change the others with it.
    ///
    /// TOML is written in the field's own style where that reads back as
    /// `value`, and between double quotes where it does not. What is
    /// written is read again, and it must give `value` at `path` and every
    /// other field as it was.
    ///
    /// # Errors
    ///
    /// Those of [`fields`](Self::fields), [`Kind::NoField`] when no field
    /// is at `path`, or in YAML no scalar, [`Kind::Yaml`] when YAML
    /// refuses the change, and [`Kind::Unwritable`] when no way of writing
    /// `value` reads back as it, or when the front matter would then be
    /// larger than the limits allow.
    pub fn set(
        &self,
        text: &str,
        path: &[&str],
        value: &str,
        options: &Options,
    ) -> Result<String, Error> {
        let written = self.written(text, options.limits)?;
        match self.language {
            Language::Yaml => self.set_yaml(text, written, path, value, options),
            Language::Toml => self.set_toml(text, path, value, options),
        }
    }

    /// `text` with the YAML value at `path` set to `value`.
    fn set_yaml(
        &self,
        text: &str,
        written: &str,
        path: &[&str],
        value: &str,
        options: &Options,
    ) -> Result<String, Error> {
        let changed = yaml::set(written, path, value, &options.yaml()).map_err(|(kind, at)| {
            let at = at.map_or_else(
                // The text that would be written passes a bound: the place
                // is the field's, where the path names one.
                || {
                    self.fields(text, options)
                        .ok()
                        .and_then(|fields| fields.into_iter().find(|field| field.is(path)))
                        .map_or(self.inner.start, |field| field.at())
                },
                |at| self.inner.start.saturating_add(at),
            );
            Error::new(kind, text, at)
        })?;
        // Every line `lunarlight-yaml` writes past the value's first is a
        // block's, which is empty or starts with a space, and a text it
        // writes otherwise is on one line, a line end in it escaped
        // between double quotes. So it writes no fence, and the front
        // matter ends where it did.
        let before = text.get(..self.inner.start).unwrap_or_default();
        let after = text.get(self.inner.end..).unwrap_or_default();
        Ok([before, &changed, after].concat())
    }

    /// `text` with the TOML field at `path` set to `value`.
    fn set_toml(
        &self,
        text: &str,
        path: &[&str],
        value: &str,
        options: &Options,
    ) -> Result<String, Error> {
        let fields = self.fields(text, options)?;
        // TOML refuses a key written twice, so one field at most has the
        // path.
        let Some((index, field)) = fields.iter().enumerate().find(|(_, field)| field.is(path))
        else {
            return Err(Error::new(Kind::NoField, text, self.whole.start));
        };
        if field.value == value {
            return Ok(text.to_owned());
        }
        // The field's place was cut from `text` on character boundaries, so
        // both sides of it are there.
        let before = text.get(..field.span.start).unwrap_or_default();
        let after = text.get(field.span.end..).unwrap_or_default();
        for candidate in write::candidates(value, &field.layout) {
            let changed = [before, &candidate, after].concat();
            let moved = self
                .whole
                .end
                .saturating_add(candidate.len())
                .saturating_sub(field.span.len());
            let read_back = Self::find(&changed)
                .filter(|front| front.whole.end == moved)
                .and_then(|front| front.fields(&changed, options).ok());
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
        Err(Error::new(Kind::Unwritable, text, field.span.start))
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

#[cfg(test)]
mod tests;
