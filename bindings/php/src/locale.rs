//! `Lunarlight\Locale\…`: the component, over the bridge's `locale`.
//!
//! `Tag`, `Range`, `Languages` and `AcceptLanguage` are its classes, and a
//! choice among tags answers with the very objects it was handed. A case of
//! `Spelling` reads and writes a tag in its system's spelling. An error is a
//! `TagError`, of the same `Fault` in every language, and which way a
//! language is written a `Direction`. The words a language addresses its
//! reader with, and those a text has, are arrays as the engine describes
//! them.

mod fault;
mod spelling;
mod tag_error;

use std::convert::identity;

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_bridge::Failure;
use lunarlight_bridge::locale as bridge;
use serde_json::Value as Json;

pub(crate) use fault::{Direction, Fault};
pub(crate) use spelling::startup;
pub(crate) use tag_error::TagError;

use crate::identity::Classes;
use crate::{bridged, failure};

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .enumeration::<Fault>()
        .enumeration::<Direction>()
        .identity_class::<TagError>()
        .identity_class::<Tag>()
        .identity_class::<Range>()
        .identity_class::<Languages>()
        .identity_class::<AcceptLanguage>()
}

/// The `TagError` for `failure`, with the part of the tag it names where
/// it names one, in the engine's words.
///
/// What the bridge reads of a tag is what the extension wrote, a list of
/// texts or a case of `Spelling`, so a failure of a kind PHP knows no fault
/// of is an `Error` that names it, as `failure::case` says.
fn refusal(failure: Failure) -> PhpException {
    // A fault that names no part of the tag, as a tag that is too long, has
    // no subtag to give.
    let subtag = failure.detail.get("subtag").and_then(Json::as_str);
    let subtag = subtag.map(str::to_owned);
    let fault = Fault::try_from(failure.kind).ok();
    let why = "the engine refused a tag for no fault PHP knows";
    let fault = failure::case(&failure, why, fault);
    fault.map_or_else(identity, |fault| TagError::thrown(fault, subtag, failure))
}

/// The texts of a JSON list the bridge answered.
fn texts(answer: &str) -> Result<Vec<String>, PhpException> {
    bridged::typed(answer)
}

/// The position the bridge answered, or nothing.
fn position(answer: &str) -> Result<Option<usize>, PhpException> {
    bridged::typed(answer)
}

/// A well-formed language tag (RFC 5646), such as `nl-BE` or `zh-Hant-TW`.
#[php_class]
#[php(name = "Lunarlight\\Locale\\Tag")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Tag(bridge::Tag);

impl Tag {
    /// The tag the bridge wrote, which it reads again as it wrote it.
    ///
    /// The `Error` for one it does not is made before it is known to be
    /// needed, as a closure for it would be code no tag runs.
    fn written(text: &str) -> Result<Self, PhpException> {
        let unread = failure::failed("the bridge's tag cannot be read", text);
        bridge::Tag::parse(text.as_bytes())
            .map(Self)
            .or(Err(unread))
    }

    /// The part `name` of the tag, where it has one.
    fn part(&self, name: &str) -> Option<String> {
        let parts = bridged::read(&self.0.parts()).ok()?;
        parts.get(name)?.as_str().map(str::to_owned)
    }
}

#[php_impl]
impl Tag {
    /// The longest tag that is read, in bytes.
    const MOST_BYTES: i64 = 128;

    /// The tag the bytes of `text` write, as the engine reads bytes: their
    /// length first, and then that they are UTF-8.
    ///
    /// # Errors
    ///
    /// A `TagError` where `text` is not a language tag.
    #[php(sensitive(text))]
    pub fn parse(text: BinarySlice<u8>) -> Result<Self, PhpException> {
        bridge::Tag::parse(text.into()).map(Self).map_err(refusal)
    }

    /// The tag, as it is written.
    pub fn __to_string(&self) -> String {
        self.0.text()
    }

    /// The primary language: `nl` of `nl-BE`.
    pub fn language(&self) -> Option<String> {
        self.part("language")
    }

    /// The extended language: `yue` of `zh-yue`.
    pub fn extlang(&self) -> Option<String> {
        self.part("extlang")
    }

    /// The script: `Hant` of `zh-Hant-TW`.
    pub fn script(&self) -> Option<String> {
        self.part("script")
    }

    /// The region: `BE` of `nl-BE`, `419` of `es-419`.
    pub fn region(&self) -> Option<String> {
        self.part("region")
    }

    /// The variants: `1996` of `de-1996`.
    pub fn variants(&self) -> Vec<String> {
        bridged::read(&self.0.parts())
            .ok()
            .and_then(|parts| serde_json::from_value(parts.get("variants")?.clone()).ok())
            .unwrap_or_default()
    }

    /// The extensions, as they are written.
    pub fn extensions(&self) -> Option<String> {
        self.part("extensions")
    }

    /// What is for private use, with its `x`.
    pub fn private_use(&self) -> Option<String> {
        self.part("private_use")
    }

    /// The one form of the tags that mean the same (RFC 5646, 4.5).
    pub fn canonical(&self) -> Self {
        Self(self.0.canonical())
    }

    /// Asks the IANA registry whether each subtag exists.
    ///
    /// # Errors
    ///
    /// A `TagError` of `Fault::Unregistered`, with the first
    /// subtag that does not exist.
    pub fn validate(&self) -> Result<(), PhpException> {
        self.0.validate().map_err(refusal)
    }

    /// The tag with the script and region it leaves out, as CLDR finds them
    /// likely.
    ///
    /// # Errors
    ///
    /// A `TagError` where CLDR knows no likely script or region for the
    /// language.
    pub fn maximize(&self) -> Result<Self, PhpException> {
        self.0.maximize().map(Self).map_err(refusal)
    }

    /// The shortest tag that `maximize` gives the same tag for.
    ///
    /// # Errors
    ///
    /// As `maximize`.
    pub fn minimize(&self) -> Result<Self, PhpException> {
        self.0.minimize().map(Self).map_err(refusal)
    }

    /// What CLDR calls the language in English.
    pub fn english_name(&self) -> Option<String> {
        self.0.english_name()
    }

    /// What CLDR calls the language in that language.
    pub fn own_name(&self) -> Option<String> {
        self.0.own_name()
    }

    /// The language the bytes of `name` are the English or the own name
    /// of, matched without case or accents; bytes that are not UTF-8 name
    /// none.
    #[php(sensitive(name))]
    pub fn named(name: BinarySlice<u8>) -> Option<Self> {
        bridge::Tag::named(name.into()).map(Self)
    }

    /// Which way the language is written.
    ///
    /// # Errors
    ///
    /// An `Error` that names the direction where no case is, which no
    /// direction of the engine's own is. It is made before it is known to be
    /// needed, as a closure for it would be code no tag runs.
    pub fn direction(&self) -> Result<Direction, PhpException> {
        let written = self.0.direction();
        let unknown = failure::failed("a direction", format_args!("no case is {written:?}"));
        Direction::try_from(written).or(Err(unknown))
    }

    /// What is known of how the language addresses its reader:
    /// `addressing`, which is `words`, `one_way` or `unknown`, and with
    /// `words` the lists `formal` and `informal` of its words. `unknown`
    /// says no list is held, and nothing of the language.
    ///
    /// # Errors
    ///
    /// None in practice: the bridge answers JSON an array is made of.
    pub fn addressing(&self) -> Result<Zval, PhpException> {
        bridged::answer(&self.0.addressing())
    }

    /// The words of `text` that address its reader: `addressing`, and with
    /// `words` the list `marks`, each with its `start` and `end` in the
    /// text's bytes, which is how PHP counts a string. The text is UTF-8,
    /// and may say who someone is, so no trace shows it.
    ///
    /// # Errors
    ///
    /// None in practice: the bridge answers JSON an array is made of.
    #[php(sensitive(text))]
    pub fn address_marks(&self, text: &str) -> Result<Zval, PhpException> {
        bridged::answer(&self.0.address_marks(text))
    }
}

/// What someone asks for: a language tag, or a pattern of one.
#[php_class]
#[php(name = "Lunarlight\\Locale\\Range")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Range(bridge::Range);

/// Why a range the bridge answered is not read.
const UNREAD_RANGE: &str = "the bridge's range cannot be read";

impl Range {
    /// The ranges of a JSON list of texts the bridge answered, which it
    /// reads again as it wrote them.
    fn written(answer: &str) -> Result<Vec<Self>, PhpException> {
        texts(answer)?
            .iter()
            .map(|text| {
                // The bridge wrote the range, so it reads it again, and the
                // `Error` for one it does not is made before it is known to
                // be needed, as a closure for it would be code no range runs.
                let unread = failure::failed(UNREAD_RANGE, text);
                bridge::Range::parse(text.as_bytes())
                    .map(Self)
                    .or(Err(unread))
            })
            .collect()
    }
}

#[php_impl]
impl Range {
    /// The range `text` writes.
    ///
    /// # Errors
    ///
    /// A `TagError` where `text` is no range.
    #[php(sensitive(text))]
    pub fn parse(text: BinarySlice<u8>) -> Result<Self, PhpException> {
        bridge::Range::parse(text.into()).map(Self).map_err(refusal)
    }

    /// The range that asks for `tag` and what is more specific than it.
    pub fn of(tag: &Tag) -> Self {
        Self(bridge::Range::of(&tag.0))
    }

    /// The range, as it is written.
    pub fn __to_string(&self) -> String {
        self.0.text()
    }

    /// Whether the range matches a tag, by extended filtering (RFC 4647,
    /// 3.3.2).
    pub fn matches(&self, tag: &Tag) -> bool {
        self.0.matches(&tag.0)
    }
}

/// The tags of `given`, as the JSON list of their texts the bridge reads,
/// and the values they came as, so that a choice answers with the object
/// it was handed.
fn tags(given: &ZendHashTable) -> Result<(String, Vec<Zval>), PhpException> {
    let mut texts = Vec::with_capacity(given.len());
    let mut values = Vec::with_capacity(given.len());
    for value in given.values() {
        let tag = value
            .extract::<ClassRef<Tag>>()
            .ok_or_else(|| failure::type_error("a Tag was expected"))?;
        texts.push(tag.0.text());
        values.push(value.shallow_clone());
    }
    Ok((serde_json::Value::from(texts).to_string(), values))
}

/// The ranges of `given`, as the JSON list of their texts the bridge reads.
fn ranges(given: &ZendHashTable) -> Result<String, PhpException> {
    let texts = given
        .values()
        .map(|value| {
            value
                .extract::<ClassRef<Range>>()
                .map(|range| range.0.text())
                .ok_or_else(|| failure::type_error("a Range was expected"))
        })
        .collect::<Result<Vec<_>, PhpException>>()?;
    Ok(serde_json::Value::from(texts).to_string())
}

/// The value at `position` of `given`, which the bridge chose.
fn handed(position: usize, given: &[Zval]) -> Option<Zval> {
    given.get(position).map(Zval::shallow_clone)
}

/// The tags that match the languages someone asked for (RFC 4647), and
/// where to look for a text.
#[php_class]
#[php(name = "Lunarlight\\Locale\\Languages")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Languages;

#[php_impl]
impl Languages {
    /// Whether the bytes of `code` are a code of ISO 639-1, in any case.
    #[php(name = "isIso6391")]
    #[php(sensitive(code))]
    pub fn is_iso_639_1(code: BinarySlice<u8>) -> bool {
        bridge::is_iso_639_1(code.into())
    }

    /// `text`, and what is left of it each time a subtag is dropped from its
    /// end, longest first, as the engine gives them. The text is taken as it
    /// is given, and is UTF-8.
    ///
    /// # Errors
    ///
    /// None in practice: the bridge answers a list of texts.
    #[php(sensitive(text))]
    pub fn shortened(text: &str) -> Result<Vec<String>, PhpException> {
        texts(&bridge::shortened(text))
    }

    /// The available tags that any of the ranges matches, in the order of
    /// the ranges.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a range or a tag is not one.
    #[php(sensitive(ranges, available))]
    pub fn filter(
        ranges: &ZendHashTable,
        available: &ZendHashTable,
    ) -> Result<Vec<Zval>, PhpException> {
        let ranges = self::ranges(ranges)?;
        let (available, given) = tags(available)?;
        let chosen = bridge::filter(&ranges, &available).map_err(refusal)?;
        let chosen: Vec<usize> = bridged::typed(chosen)?;
        Ok(chosen
            .into_iter()
            .filter_map(|chosen| handed(chosen, &given))
            .collect())
    }

    /// The one available tag that is best for someone who asks for
    /// `ranges`, their first choice first (RFC 4647, 3.4).
    ///
    /// # Errors
    ///
    /// A `TypeError` where a range or a tag is not one.
    #[php(sensitive(ranges, available))]
    pub fn lookup(
        ranges: &ZendHashTable,
        available: &ZendHashTable,
    ) -> Result<Option<Zval>, PhpException> {
        let ranges = self::ranges(ranges)?;
        let (available, given) = tags(available)?;
        let chosen = position(&bridge::lookup(&ranges, &available).map_err(refusal)?)?;
        Ok(chosen.and_then(|chosen| handed(chosen, &given)))
    }

    /// The tags to look for, most specific first.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a tag is not one.
    #[php(sensitive(tags))]
    pub fn fallbacks(tags: &ZendHashTable) -> Result<Vec<Tag>, PhpException> {
        let (tags, _) = self::tags(tags)?;
        let fallbacks = bridge::fallbacks(&tags).map_err(refusal)?;
        texts(&fallbacks)?
            .iter()
            .map(|text| Tag::written(text))
            .collect()
    }
}

/// What an `Accept-Language` header asks for (RFC 9110, 12.5.4).
#[php_class]
#[php(name = "Lunarlight\\Locale\\AcceptLanguage")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct AcceptLanguage(bridge::AcceptLanguage);

#[php_impl]
impl AcceptLanguage {
    /// How many entries of a header are read.
    const MOST_ENTRIES: i64 = 32;

    /// Reads the value of the header from its bytes: an entry that is not
    /// UTF-8 is passed over as any other that cannot be read. A header may
    /// say who someone is, so no trace shows it.
    #[php(sensitive(header))]
    pub fn read(header: BinarySlice<u8>) -> Self {
        Self(bridge::AcceptLanguage::read(header.into()))
    }

    /// The ranges that are asked for, the most wanted first.
    ///
    /// # Errors
    ///
    /// None in practice: the bridge answers the texts of ranges.
    pub fn ranges(&self) -> Result<Vec<Range>, PhpException> {
        Range::written(&self.0.ranges())
    }

    /// The ranges that are not acceptable, which have a weight of zero.
    ///
    /// # Errors
    ///
    /// None in practice: the bridge answers the texts of ranges.
    pub fn refused(&self) -> Result<Vec<Range>, PhpException> {
        Range::written(&self.0.refused())
    }

    /// The one available tag that is best, among those that are not refused.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a tag is not one.
    #[php(sensitive(available))]
    pub fn lookup(&self, available: &ZendHashTable) -> Result<Option<Zval>, PhpException> {
        let (available, given) = tags(available)?;
        let chosen = self.0.lookup(&available).map_err(refusal)?;
        let chosen = position(&chosen)?;
        Ok(chosen.and_then(|chosen| handed(chosen, &given)))
    }
}
