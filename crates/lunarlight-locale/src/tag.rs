//! A language tag, and the reading of one.

use std::fmt;
use std::ops::RangeInclusive;
use std::str::FromStr;

use crate::{TagError, registry};

/// A well-formed language tag (RFC 5646), such as `nl-BE` or `zh-Hant-TW`.
///
/// It is written in the case the RFC recommends, whatever case it was read
/// in, so two tags that differ in case alone are equal. Its subtags need not
/// exist: [`Tag::validate`] asks the registry.
///
/// ```
/// use lunarlight_locale::Tag;
///
/// let tag: Tag = "ZH-hant-tw".parse()?;
/// assert_eq!(tag.as_str(), "zh-Hant-TW");
/// assert_eq!(tag.region(), Some("TW"));
/// # Ok::<(), lunarlight_locale::TagError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Tag {
    text: String,
    starts: Starts,
}

/// Where each part of a tag starts in its text, which is where the part
/// before it ended, one past its hyphen.
///
/// A tag without a language, for private use or grandfathered, is all `rest`.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Starts {
    extlang: usize,
    script: usize,
    region: usize,
    variants: usize,
    extensions: usize,
    rest: usize,
}

impl Tag {
    /// The longest tag that is read, in bytes. The RFC sets no limit, and a
    /// tag often comes from a stranger.
    pub const MOST_BYTES: usize = 128;

    /// Reads a tag from bytes, as a header or a file hands it over.
    ///
    /// # Errors
    ///
    /// [`TagError::TooLong`] for more than [`MOST_BYTES`](Self::MOST_BYTES) bytes,
    /// whatever they hold, [`TagError::NotUtf8`] for bytes that are not
    /// UTF-8, and otherwise as [`str::parse`] refuses the text.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, TagError> {
        text(bytes)?.parse()
    }

    /// The tag, as it is written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// The primary language: `nl` of `nl-BE`.
    ///
    /// A tag for private use (`x-ours`) has none. Nor does a grandfathered
    /// one (`i-klingon`), whose parts mean nothing apart: most have a
    /// language once they are [`canonical`](Tag::canonical).
    #[must_use]
    pub fn language(&self) -> Option<&str> {
        self.part(0, self.starts.extlang)
    }

    /// The extended language: `yue` of `zh-yue`.
    #[must_use]
    pub fn extlang(&self) -> Option<&str> {
        self.part(self.starts.extlang, self.starts.script)
    }

    /// The script: `Hant` of `zh-Hant-TW`.
    #[must_use]
    pub fn script(&self) -> Option<&str> {
        self.part(self.starts.script, self.starts.region)
    }

    /// The region: `BE` of `nl-BE`, `419` of `es-419`.
    #[must_use]
    pub fn region(&self) -> Option<&str> {
        self.part(self.starts.region, self.starts.variants)
    }

    /// The variants: `1996` of `de-1996`.
    pub fn variants(&self) -> impl Iterator<Item = &str> {
        self.part(self.starts.variants, self.starts.extensions)
            .into_iter()
            .flat_map(|variants| variants.split('-'))
    }

    /// The extensions, as they are written: `u-ca-buddhist` of
    /// `th-u-ca-buddhist`.
    #[must_use]
    pub fn extensions(&self) -> Option<&str> {
        self.part(self.starts.extensions, self.starts.rest)
    }

    /// What is for private use, with its `x`: `x-ours` of `en-x-ours`.
    #[must_use]
    pub fn private_use(&self) -> Option<&str> {
        self.rest().filter(|rest| rest.starts_with('x'))
    }

    /// What is for private use, or the whole of a grandfathered tag.
    pub(crate) fn rest(&self) -> Option<&str> {
        self.text.get(self.starts.rest..)
    }

    fn part(&self, start: usize, next: usize) -> Option<&str> {
        self.text.get(start..next.checked_sub(1)?)
    }

    /// The tag read by the grammar alone, even where it is grandfathered:
    /// UTS #35 reads `art-lojban` as a language and a variant. A
    /// grandfathered tag the grammar cannot read, such as `i-klingon`, is
    /// refused.
    pub(crate) fn regular(&self) -> Result<Self, TagError> {
        Ok(Self {
            text: self.text.clone(),
            starts: starts(&self.text)?,
        })
    }
}

impl FromStr for Tag {
    type Err = TagError;

    fn from_str(text: &str) -> Result<Self, TagError> {
        if text.len() > Self::MOST_BYTES {
            return Err(TagError::TooLong);
        }
        let starts = if registry::is_grandfathered(&text.to_ascii_lowercase()) {
            Starts::default()
        } else {
            starts(text)?
        };
        Ok(Self {
            text: cased(text),
            starts,
        })
    }
}

impl fmt::Display for Tag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(&self.text)
    }
}

/// The text of a tag handed over as bytes. The length is checked first, so
/// a stranger's long run of bytes is refused before any of it is decoded.
pub(crate) fn text(bytes: &[u8]) -> Result<&str, TagError> {
    if bytes.len() > Tag::MOST_BYTES {
        return Err(TagError::TooLong);
    }
    std::str::from_utf8(bytes).map_err(|_| TagError::NotUtf8)
}

/// Reads the subtags of a text from its first to its last.
struct Reader<'t> {
    text: &'t str,
    at: usize,
}

impl<'t> Reader<'t> {
    /// The next subtag, when it is `wanted` there.
    fn take(&mut self, wanted: impl Fn(&str) -> bool) -> Option<&'t str> {
        let subtag = self.next().filter(|subtag| wanted(subtag))?;
        self.at = self.at.saturating_add(subtag.len().saturating_add(1));
        Some(subtag)
    }

    /// Subtags of `lengths` for as long as there are any: what an
    /// extension's letter, or the `x` of private use, must have after it.
    fn contents(&mut self, of: &str, lengths: RangeInclusive<usize>) -> Result<(), TagError> {
        let content = |subtag: &str| alphanumeric(subtag) && lengths.contains(&subtag.len());
        self.take(content).ok_or_else(|| malformed(of))?;
        while self.take(content).is_some() {}
        Ok(())
    }

    fn next(&self) -> Option<&'t str> {
        self.text.get(self.at..)?.split('-').next()
    }
}

/// Where each part of `text` starts, by the grammar of RFC 5646 (2.1).
fn starts(text: &str) -> Result<Starts, TagError> {
    let mut reader = Reader { text, at: 0 };
    let mut starts = Starts::default();
    if let Some(language) = reader.take(|subtag| letters(subtag) && subtag.len() >= 2) {
        starts.extlang = reader.at;
        if language.len() <= 3 {
            for _ in 0..3 {
                reader.take(|subtag| letters(subtag) && subtag.len() == 3);
            }
        }
        starts.script = reader.at;
        reader.take(|subtag| letters(subtag) && subtag.len() == 4);
        starts.region = reader.at;
        reader.take(region);
        starts.variants = reader.at;
        let mut seen = Vec::new();
        while let Some(subtag) = reader.take(variant) {
            once(&mut seen, subtag)?;
        }
        starts.extensions = reader.at;
        while let Some(subtag) = reader.take(|subtag| singleton(subtag) && !private(subtag)) {
            once(&mut seen, subtag)?;
            reader.contents(subtag, 2..=8)?;
        }
        starts.rest = reader.at;
    }
    if let Some(subtag) = reader.take(private) {
        reader.contents(subtag, 1..=8)?;
    }
    reader
        .next()
        .map_or(Ok(starts), |left| Err(malformed(left)))
}

pub(crate) fn malformed(subtag: &str) -> TagError {
    TagError::Malformed {
        subtag: subtag.to_owned(),
    }
}

/// Refuses a second `subtag`: which of the two is meant cannot be told.
fn once(seen: &mut Vec<String>, subtag: &str) -> Result<(), TagError> {
    let subtag = subtag.to_ascii_lowercase();
    if seen.contains(&subtag) {
        return Err(TagError::Repeated { subtag });
    }
    seen.push(subtag);
    Ok(())
}

pub(crate) fn alphanumeric(subtag: &str) -> bool {
    subtag.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

/// Letters alone, and not more than any subtag has.
pub(crate) fn letters(subtag: &str) -> bool {
    subtag.len() <= 8 && subtag.bytes().all(|byte| byte.is_ascii_alphabetic())
}

pub(crate) fn region(subtag: &str) -> bool {
    match subtag.len() {
        2 => letters(subtag),
        3 => subtag.bytes().all(|byte| byte.is_ascii_digit()),
        _ => false,
    }
}

pub(crate) fn variant(subtag: &str) -> bool {
    alphanumeric(subtag)
        && match subtag.len() {
            4 => subtag.starts_with(|first: char| first.is_ascii_digit()),
            length => (5..=8).contains(&length),
        }
}

fn private(subtag: &str) -> bool {
    subtag.eq_ignore_ascii_case("x")
}

/// Whether `subtag` is the letter or digit that opens an extension or what
/// is for private use.
pub(crate) fn singleton(subtag: &str) -> bool {
    subtag.len() == 1 && alphanumeric(subtag)
}

/// `text` in the case RFC 5646 (2.1.1) recommends: a script as `Latn`, a
/// region as `NL`, and the rest in lower case.
pub(crate) fn cased(text: &str) -> String {
    let mut cased = String::with_capacity(text.len());
    let mut opened = false;
    for (at, subtag) in text.split('-').enumerate() {
        if at > 0 {
            cased.push('-');
        }
        opened |= singleton(subtag);
        let capitals = match subtag.len() {
            2 if at > 0 && !opened => 2,
            4 if at > 0 && !opened => 1,
            _ => 0,
        };
        cased.extend(subtag.chars().enumerate().map(|(at, character)| {
            if at < capitals {
                character.to_ascii_uppercase()
            } else {
                character.to_ascii_lowercase()
            }
        }));
    }
    cased
}
