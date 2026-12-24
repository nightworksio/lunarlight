//! Language tags, the ranges someone asks for, `Accept-Language`, how
//! systems spell a language their own way, and the words a language
//! addresses its reader with.
//!
//! A tag or a range is read from its bytes, as the engine reads bytes: their
//! length first, and then that they are UTF-8. A refusal is a [`Failure`] of
//! the kind of the engine's `TagError`, with the part of the tag it is
//! refused for as `subtag` in its detail where it names one.
//!
//! Where an operation takes several tags or ranges, they are a JSON list of
//! their texts, and a choice among the available tags answers with its
//! position in the list it was given, so a package hands back the very
//! object it was handed.

use std::ptr;

use lunarlight_locale::{Address, AddressWords};
use serde_json::{Map, Value, json};

use crate::failure::{Failure, read, tag, written};

/// A well-formed language tag (RFC 5646), such as `nl-BE` or `zh-Hant-TW`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag(lunarlight_locale::Tag);

impl Tag {
    /// The tag `text` writes.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of the kind of the `TagError`: `too_long`, `not_utf8`,
    /// `malformed` or `repeated`.
    pub fn parse(text: &[u8]) -> Result<Self, Failure> {
        lunarlight_locale::Tag::from_bytes(text)
            .map(Self)
            .map_err(|error| tag(&error))
    }

    /// The tag, as it is written.
    #[must_use]
    pub fn text(&self) -> String {
        self.0.as_str().to_owned()
    }

    /// Its parts, as JSON: `tag`, the whole in its own case, and
    /// `language`, `extlang`, `script`, `region`, `variants` (a list),
    /// `extensions` and `private_use` where it has them.
    #[must_use]
    pub fn parts(&self) -> String {
        let variants: Vec<&str> = self.0.variants().collect();
        let parts: Map<String, Value> = [
            ("tag", json!(self.0.as_str())),
            ("language", json!(self.0.language())),
            ("extlang", json!(self.0.extlang())),
            ("script", json!(self.0.script())),
            ("region", json!(self.0.region())),
            (
                "variants",
                json!((!variants.is_empty()).then_some(variants)),
            ),
            ("extensions", json!(self.0.extensions())),
            ("private_use", json!(self.0.private_use())),
        ]
        .into_iter()
        .filter(|(_, part)| !part.is_null())
        .map(|(name, part)| (name.to_owned(), part))
        .collect();
        written(&parts)
    }

    /// The one form of the tags that mean the same (RFC 5646, 4.5).
    #[must_use]
    pub fn canonical(&self) -> Self {
        Self(self.0.canonical())
    }

    /// Asks the IANA registry whether each subtag exists.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `unregistered`, with the first subtag that
    /// does not exist.
    pub fn validate(&self) -> Result<(), Failure> {
        self.0.validate().map_err(|error| tag(&error))
    }

    /// The tag with the script and region it leaves out, as CLDR finds
    /// them likely.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `no_likely_subtags` for a language CLDR knows
    /// nothing of.
    pub fn maximize(&self) -> Result<Self, Failure> {
        self.0.maximize().map(Self).map_err(|error| tag(&error))
    }

    /// The shortest tag that [`Tag::maximize`] gives the same tag for.
    ///
    /// # Errors
    ///
    /// As [`Tag::maximize`].
    pub fn minimize(&self) -> Result<Self, Failure> {
        self.0.minimize().map(Self).map_err(|error| tag(&error))
    }

    /// What CLDR calls the language in English.
    #[must_use]
    pub fn english_name(&self) -> Option<String> {
        self.0.english_name().map(str::to_owned)
    }

    /// What CLDR calls the language in that language.
    #[must_use]
    pub fn own_name(&self) -> Option<String> {
        self.0.own_name().map(str::to_owned)
    }

    /// The language the bytes of `name` are the English or the own name of,
    /// matched without case or accents. Bytes that are not UTF-8 name none.
    #[must_use]
    pub fn named(name: &[u8]) -> Option<Self> {
        let name = std::str::from_utf8(name).ok()?;
        lunarlight_locale::Tag::named(name).map(Self)
    }

    /// Which way the language is written: `ltr` or `rtl`.
    #[must_use]
    pub fn direction(&self) -> &'static str {
        self.0.direction().name()
    }

    /// What is known of how the language addresses its reader, as JSON:
    /// `addressing`, which is `words`, `one_way` or `unknown`, and with
    /// `words` the lists `formal` and `informal` of its words, each
    /// `{ "word", "exact", "ambiguous", "ambiguous_at_start" }`.
    ///
    /// `unknown` says no list is held, and nothing of the language.
    #[must_use]
    pub fn addressing(&self) -> String {
        let (mut answer, words) = self.known();
        if let Some(words) = words {
            for address in [Address::Formal, Address::Informal] {
                let listed: Vec<Value> = words
                    .words()
                    .filter(|word| word.address() == address)
                    .map(|word| {
                        json!({
                            "word": word.as_str(),
                            "exact": word.is_exact(),
                            "ambiguous": word.is_ambiguous(),
                            "ambiguous_at_start": word.is_ambiguous_at_start(),
                        })
                    })
                    .collect();
                answer.insert(address.name().to_owned(), json!(listed));
            }
        }
        written(&answer)
    }

    /// The words of `text` that address its reader, as JSON: `addressing`,
    /// as [`Tag::addressing`] answers it, and with `words` the list `marks`,
    /// each `{ "address", "word", "ambiguous", "start", "end" }`, in the
    /// order of the text.
    ///
    /// `start` and `end` are bytes of the text's UTF-8, the end not
    /// included, whatever the host counts a text in.
    #[must_use]
    pub fn address_marks(&self, text: &str) -> String {
        let (mut answer, words) = self.known();
        if let Some(words) = words {
            let marks: Vec<Value> = words
                .marks(text)
                .iter()
                .map(|mark| {
                    let range = mark.range();
                    json!({
                        "address": mark.address().name(),
                        "word": mark.word().as_str(),
                        "ambiguous": mark.is_ambiguous(),
                        "start": range.start,
                        "end": range.end,
                    })
                })
                .collect();
            answer.insert("marks".to_owned(), json!(marks));
        }
        written(&answer)
    }

    /// What is known of how the language addresses its reader, as the
    /// answer every question of it starts with, and its words where it has
    /// them.
    fn known(&self) -> (Map<String, Value>, Option<AddressWords>) {
        let addressing = self.0.addressing();
        let answer = [("addressing".to_owned(), json!(addressing.name()))];
        (answer.into_iter().collect(), addressing.words())
    }
}

/// Whether the bytes of `code` are a code of ISO 639-1, in any case.
#[must_use]
pub fn is_iso_639_1(code: &[u8]) -> bool {
    std::str::from_utf8(code).is_ok_and(lunarlight_locale::is_iso_639_1)
}

/// What someone asks for: a language tag, or a pattern of one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Range(lunarlight_locale::Range);

impl Range {
    /// The range `text` writes.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of the kind of the `TagError`.
    pub fn parse(text: &[u8]) -> Result<Self, Failure> {
        lunarlight_locale::Range::from_bytes(text)
            .map(Self)
            .map_err(|error| tag(&error))
    }

    /// The range that asks for `tag` and what is more specific than it.
    #[must_use]
    pub fn of(tag: &Tag) -> Self {
        Self(lunarlight_locale::Range::from(&tag.0))
    }

    /// The range, as it is written.
    #[must_use]
    pub fn text(&self) -> String {
        self.0.as_str().to_owned()
    }

    /// Whether the range matches `tag`, by extended filtering (RFC 4647,
    /// 3.3.2).
    #[must_use]
    pub fn matches(&self, tag: &Tag) -> bool {
        self.0.matches(&tag.0)
    }
}

/// The tags of `texts`, a JSON list of their texts.
fn tags(texts: &str) -> Result<Vec<lunarlight_locale::Tag>, Failure> {
    let texts: Vec<String> = read(texts)?;
    texts
        .iter()
        .map(|text| text.parse().map_err(|error| tag(&error)))
        .collect()
}

/// The ranges of `texts`, a JSON list of their texts.
fn ranges(texts: &str) -> Result<Vec<lunarlight_locale::Range>, Failure> {
    let texts: Vec<String> = read(texts)?;
    texts
        .iter()
        .map(|text| text.parse().map_err(|error| tag(&error)))
        .collect()
}

/// The position in `available` of `chosen`, which is one of them.
fn position(
    chosen: &lunarlight_locale::Tag,
    available: &[lunarlight_locale::Tag],
) -> Option<usize> {
    available.iter().position(|tag| ptr::eq(tag, chosen))
}

fn texts<'a>(of: impl IntoIterator<Item = &'a lunarlight_locale::Range>) -> String {
    written(
        &of.into_iter()
            .map(lunarlight_locale::Range::as_str)
            .collect::<Vec<_>>(),
    )
}

/// `text`, and what is left of it each time a subtag is dropped from its
/// end, longest first, as a JSON list. The text is taken as it is given: it
/// need not be a tag, and it is never refused.
#[must_use]
pub fn shortened(text: &str) -> String {
    written(&lunarlight_locale::shortened(text).collect::<Vec<_>>())
}

/// The positions of the `available` tags that any of the `ranges` matches,
/// in the order of the ranges, as a JSON list. Both are JSON lists of
/// texts.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where either is not a list of texts, and
/// of the kind of the `TagError` of a text that is no range or no tag.
pub fn filter(ranges: &str, available: &str) -> Result<String, Failure> {
    let (ranges, available) = (self::ranges(ranges)?, tags(available)?);
    let chosen: Vec<usize> = lunarlight_locale::filter(&ranges, &available)
        .into_iter()
        .filter_map(|chosen| position(chosen, &available))
        .collect();
    Ok(written(&chosen))
}

/// The position of the one available tag that is best for someone who asks
/// for `ranges`, their first choice first (RFC 4647, 3.4), or `null`, as
/// JSON.
///
/// # Errors
///
/// As [`filter`].
pub fn lookup(ranges: &str, available: &str) -> Result<String, Failure> {
    let (ranges, available) = (self::ranges(ranges)?, tags(available)?);
    let chosen = lunarlight_locale::lookup(&ranges, &available)
        .and_then(|chosen| position(chosen, &available));
    Ok(written(&chosen))
}

/// The tags to look for, most specific first, for someone who asks for
/// `tags`, a JSON list of texts, as a JSON list of texts.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where `tags` is not a list of texts, and
/// of the kind of the `TagError` of a text that is no tag.
pub fn fallbacks(tags: &str) -> Result<String, Failure> {
    let fallbacks = lunarlight_locale::fallbacks(&self::tags(tags)?);
    Ok(written(
        &fallbacks
            .iter()
            .map(lunarlight_locale::Tag::as_str)
            .collect::<Vec<_>>(),
    ))
}

/// What an `Accept-Language` header asks for (RFC 9110, 12.5.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcceptLanguage(lunarlight_locale::AcceptLanguage);

impl AcceptLanguage {
    /// The value of the header, read from its bytes. It is never refused:
    /// an entry that cannot be read, and every entry past the first 32, is
    /// passed over.
    #[must_use]
    pub fn read(header: &[u8]) -> Self {
        Self(lunarlight_locale::AcceptLanguage::read_bytes(header))
    }

    /// The ranges that are asked for, the most wanted first, as a JSON list
    /// of texts.
    #[must_use]
    pub fn ranges(&self) -> String {
        texts(self.0.ranges())
    }

    /// The ranges that are not acceptable, which have a weight of zero, as
    /// a JSON list of texts.
    #[must_use]
    pub fn refused(&self) -> String {
        texts(self.0.refused())
    }

    /// The position of the one available tag that is best, among those
    /// that are not refused, or `null`, as JSON. `available` is a JSON list
    /// of texts.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `available` is not a list of
    /// texts, and of the kind of the `TagError` of a text that is no tag.
    pub fn lookup(&self, available: &str) -> Result<String, Failure> {
        let available = tags(available)?;
        let chosen = self
            .0
            .lookup(&available)
            .and_then(|chosen| position(chosen, &available));
        Ok(written(&chosen))
    }
}

/// The system named `name`: `posix`, `android`, `underscored` or `bcp47`.
fn spelling(name: &str) -> Result<lunarlight_locale::Spelling, Failure> {
    lunarlight_locale::Spelling::named(name)
        .ok_or_else(|| Failure::new(Failure::REQUEST, format_args!("{name:?} is no spelling")))
}

/// The language `text` spells in the system `spelling`: `posix`, `android`,
/// `underscored` or `bcp47`.
///
/// # Errors
///
/// A [`Failure`] of the kind of the `TagError`, and of kind `request` for a
/// spelling there is not.
pub fn read_spelled(spelling: &str, text: &[u8]) -> Result<Tag, Failure> {
    self::spelling(spelling)?
        .read_bytes(text)
        .map(Tag)
        .map_err(|error| tag(&error))
}

/// The language `text` spells in whichever system wrote it, and the name
/// of that system, told from the marks only it makes.
///
/// # Errors
///
/// A [`Failure`] of the kind of the `TagError` the system told refuses
/// `text` with.
pub fn read_any_spelled(text: &[u8]) -> Result<(Tag, &'static str), Failure> {
    lunarlight_locale::Spelling::read_any_bytes(text)
        .map(|(read, spelling)| (Tag(read), spelling.name()))
        .map_err(|error| tag(&error))
}

/// `tag` as the system `spelling` spells it.
///
/// # Errors
///
/// A [`Failure`] of kind `unspellable`, with the part that cannot be said,
/// and of kind `request` for a spelling there is not.
pub fn write_spelled(spelling: &str, tag: &Tag) -> Result<String, Failure> {
    self::spelling(spelling)?
        .write(&tag.0)
        .map_err(|error| self::tag(&error))
}

/// What a refusal a host makes itself is about, as JSON describes it:
/// `{ "subtag" }`, the part of the tag where the refusal names one.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct About {
    #[serde(default)]
    subtag: String,
}

/// The `TagError` of `kind` about what `about` describes, `{ "subtag" }` as
/// JSON, as the engine tells it: the same kind, message and detail, for a
/// host that makes one itself, as a PHP caller constructs one. One that
/// names a part of the tag names an empty one where it is given none.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where the engine has no `TagError` of
/// `kind`, or where `about` is not JSON of that shape.
pub fn refused(kind: &str, about: &str) -> Result<Failure, Failure> {
    use lunarlight_locale::TagError;
    let About { subtag } = read(about)?;
    let error = match kind {
        "too_long" => TagError::TooLong,
        "not_utf8" => TagError::NotUtf8,
        "malformed" => TagError::Malformed { subtag },
        "repeated" => TagError::Repeated { subtag },
        "unregistered" => TagError::Unregistered { subtag },
        "unspellable" => TagError::Unspellable { part: subtag },
        "no_likely_subtags" => TagError::NoLikelySubtags { language: subtag },
        _ => {
            return Err(Failure::new(
                Failure::REQUEST,
                "the engine refuses a language tag for no reason of that name",
            ));
        }
    };
    Ok(tag(&error))
}

#[cfg(test)]
mod tests;
