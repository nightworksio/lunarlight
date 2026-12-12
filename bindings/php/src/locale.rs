//! `Lunarlight\Native\Locale\…`: the classes of
//! `nightworksio/lunarlight-locale`, over the bridge's `locale`.
//!
//! `Tag`, `Range`, `Languages` and `AcceptLanguage` take and give what the
//! package's classes of the same names do, and a choice among tags answers
//! with the very objects it was handed. The package's `Spelling` is an enum
//! with methods, which an extension cannot add to, so its native class has
//! static methods that take the case, or its value, first. An error is the
//! package's `TagError`, of the same `Fault`.
//!
//! `Fault` is the extension's own, named `Lunarlight\Locale\Fault` as an
//! application names it whichever build it runs.

mod fault;

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::class::RegisteredClass;
use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_bridge::Failure;
use lunarlight_bridge::locale as bridge;
use serde_json::Value as Json;

pub(crate) use fault::Fault;

use crate::failure::refused;
use crate::{failure, json, php};

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .enumeration::<Fault>()
        .class::<Tag>()
        .class::<Range>()
        .class::<Languages>()
        .class::<AcceptLanguage>()
        .class::<Spelling>()
}

/// The package's `TagError` for `failure`, with the part of the tag it
/// names where it names one, and a `ValueError` where what was handed over
/// is not what the bridge takes: a spelling there is not.
fn refusal(failure: &Failure) -> PhpException {
    if failure.kind == Failure::REQUEST {
        return refused(failure);
    }
    // A fault that names no part of the tag, as a tag that is too long, has
    // no subtag to give.
    let subtag = match failure.detail.get("subtag").and_then(Json::as_str) {
        Some(subtag) => subtag.into_zval(false),
        None => Ok(Zval::new()),
    };
    let made = subtag.map_err(PhpException::from).and_then(|subtag| {
        let fault = failure::case(Fault::CLASS_NAME, failure.kind)?;
        failure::new("Lunarlight\\Locale\\TagError", vec![&fault, &subtag])
    });
    failure::thrown_or(made)
}

/// The texts of a JSON list the bridge answered.
fn texts(answer: &str) -> PhpResult<Vec<String>> {
    serde_json::from_str(answer).map_err(json::unreadable)
}

/// The position the bridge answered, or nothing.
fn position(answer: &str) -> PhpResult<Option<usize>> {
    serde_json::from_str(answer).map_err(json::unreadable)
}

/// A well-formed language tag (RFC 5646), such as `nl-BE` or `zh-Hant-TW`.
#[php_class]
#[php(name = "Lunarlight\\Native\\Locale\\Tag")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Tag(bridge::Tag);

impl Tag {
    /// The tag the bridge wrote, which it reads again as it wrote it.
    fn written(text: &str) -> PhpResult<Self> {
        bridge::Tag::parse(text.as_bytes())
            .map(Self)
            .map_err(|failure| failure::failed("the bridge's tag cannot be read", failure))
    }

    /// The part `name` of the tag, where it has one.
    fn part(&self, name: &str) -> Option<String> {
        let parts = json::read(&self.0.parts()).ok()?;
        parts.get(name)?.as_str().map(str::to_owned)
    }
}

#[php_impl]
impl Tag {
    /// The longest tag that is read, in bytes.
    const LONGEST: i64 = 128;

    /// The tag the bytes of `text` write, as the engine reads bytes: their
    /// length first, and then that they are UTF-8.
    ///
    /// # Errors
    ///
    /// The package's `TagError` where `text` is not a language tag.
    #[php(sensitive(text))]
    pub fn parse(text: BinarySlice<u8>) -> PhpResult<Self> {
        bridge::Tag::parse(text.into())
            .map(Self)
            .map_err(|failure| refusal(&failure))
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
        json::read(&self.0.parts())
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
    /// The package's `TagError` of `Fault::Unregistered`, with the first
    /// subtag that does not exist.
    pub fn validate(&self) -> PhpResult<()> {
        self.0.validate().map_err(|failure| refusal(&failure))
    }

    /// The tag with the script and region it leaves out, as CLDR finds them
    /// likely.
    ///
    /// # Errors
    ///
    /// The package's `TagError`, as the package's `Tag::maximize` throws it.
    pub fn maximize(&self) -> PhpResult<Self> {
        self.0
            .maximize()
            .map(Self)
            .map_err(|failure| refusal(&failure))
    }

    /// The shortest tag that `maximize` gives the same tag for.
    ///
    /// # Errors
    ///
    /// As `maximize`.
    pub fn minimize(&self) -> PhpResult<Self> {
        self.0
            .minimize()
            .map(Self)
            .map_err(|failure| refusal(&failure))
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

    /// Which way the language is written: the value of the package's
    /// `Direction`, `ltr` or `rtl`.
    pub fn direction(&self) -> &'static str {
        self.0.direction()
    }
}

/// What someone asks for: a language tag, or a pattern of one.
#[php_class]
#[php(name = "Lunarlight\\Native\\Locale\\Range")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Range(bridge::Range);

impl Range {
    /// The ranges of a JSON list of texts the bridge answered, which it
    /// reads again as it wrote them.
    fn written(answer: &str) -> PhpResult<Vec<Self>> {
        texts(answer)?
            .iter()
            .map(|text| {
                bridge::Range::parse(text.as_bytes())
                    .map(Self)
                    .map_err(|failure| {
                        failure::failed("the bridge's range cannot be read", failure)
                    })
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
    /// The package's `TagError` where `text` is no range.
    #[php(sensitive(text))]
    pub fn parse(text: BinarySlice<u8>) -> PhpResult<Self> {
        bridge::Range::parse(text.into())
            .map(Self)
            .map_err(|failure| refusal(&failure))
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
fn tags(given: &ZendHashTable) -> PhpResult<(String, Vec<Zval>)> {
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
fn ranges(given: &ZendHashTable) -> PhpResult<String> {
    let texts = given
        .values()
        .map(|value| {
            value
                .extract::<ClassRef<Range>>()
                .map(|range| range.0.text())
                .ok_or_else(|| failure::type_error("a Range was expected"))
        })
        .collect::<PhpResult<Vec<_>>>()?;
    Ok(serde_json::Value::from(texts).to_string())
}

/// The value at `position` of `given`, which the bridge chose.
fn handed(position: usize, given: &[Zval]) -> Option<Zval> {
    given.get(position).map(Zval::shallow_clone)
}

/// The tags that match the languages someone asked for (RFC 4647), and
/// where to look for a text.
#[php_class]
#[php(name = "Lunarlight\\Native\\Locale\\Languages")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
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
    /// end, longest first, as the package's `Languages::shortened` gives
    /// them. The text is taken as it is given, and is UTF-8: the package
    /// shortens any other itself.
    ///
    /// # Errors
    ///
    /// None in practice: the bridge answers a list of texts.
    #[php(sensitive(text))]
    pub fn shortened(text: &str) -> PhpResult<Vec<String>> {
        texts(&bridge::shortened(text))
    }

    /// The available tags that any of the ranges matches, in the order of
    /// the ranges.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a range or a tag is not one.
    #[php(sensitive(ranges, available))]
    pub fn filter(ranges: &ZendHashTable, available: &ZendHashTable) -> PhpResult<Vec<Zval>> {
        let ranges = self::ranges(ranges)?;
        let (available, given) = tags(available)?;
        let chosen = bridge::filter(&ranges, &available).map_err(|failure| refusal(&failure))?;
        let chosen: Vec<usize> = serde_json::from_str(&chosen).map_err(json::unreadable)?;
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
    pub fn lookup(ranges: &ZendHashTable, available: &ZendHashTable) -> PhpResult<Option<Zval>> {
        let ranges = self::ranges(ranges)?;
        let (available, given) = tags(available)?;
        let chosen =
            position(&bridge::lookup(&ranges, &available).map_err(|failure| refusal(&failure))?)?;
        Ok(chosen.and_then(|chosen| handed(chosen, &given)))
    }

    /// The tags to look for, most specific first.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a tag is not one.
    #[php(sensitive(tags))]
    pub fn fallbacks(tags: &ZendHashTable) -> PhpResult<Vec<Tag>> {
        let (tags, _) = self::tags(tags)?;
        let fallbacks = bridge::fallbacks(&tags).map_err(|failure| refusal(&failure))?;
        texts(&fallbacks)?
            .iter()
            .map(|text| Tag::written(text))
            .collect()
    }
}

/// What an `Accept-Language` header asks for (RFC 9110, 12.5.4).
#[php_class]
#[php(name = "Lunarlight\\Native\\Locale\\AcceptLanguage")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct AcceptLanguage(bridge::AcceptLanguage);

#[php_impl]
impl AcceptLanguage {
    /// How many entries of a header are read.
    const MOST: i64 = 32;

    /// Reads the value of the header from its bytes: an entry that is not
    /// UTF-8 is passed over as any other that cannot be read.
    pub fn read(header: BinarySlice<u8>) -> Self {
        Self(bridge::AcceptLanguage::read(header.into()))
    }

    /// The ranges that are asked for, the most wanted first.
    ///
    /// # Errors
    ///
    /// None in practice: the bridge answers the texts of ranges.
    pub fn ranges(&self) -> PhpResult<Vec<Range>> {
        Range::written(&self.0.ranges())
    }

    /// The ranges that are not acceptable, which have a weight of zero.
    ///
    /// # Errors
    ///
    /// None in practice: the bridge answers the texts of ranges.
    pub fn refused(&self) -> PhpResult<Vec<Range>> {
        Range::written(&self.0.refused())
    }

    /// The one available tag that is best, among those that are not refused.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a tag is not one.
    #[php(sensitive(available))]
    pub fn lookup(&self, available: &ZendHashTable) -> PhpResult<Option<Zval>> {
        let (available, given) = tags(available)?;
        let chosen = position(
            &self
                .0
                .lookup(&available)
                .map_err(|failure| refusal(&failure))?,
        )?;
        Ok(chosen.and_then(|chosen| handed(chosen, &given)))
    }
}

/// How a system writes a language its own way, by the package's `Spelling`.
#[php_class]
#[php(name = "Lunarlight\\Native\\Locale\\Spelling")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Spelling;

#[php_impl]
impl Spelling {
    /// The language `text` spells in the system `spelling`, a case of the
    /// package's `Spelling` or its value.
    ///
    /// # Errors
    ///
    /// The package's `TagError`, as the package's `Spelling::read` throws
    /// it, and a `ValueError` for a spelling there is not.
    #[php(sensitive(text))]
    pub fn read(spelling: &Zval, text: BinarySlice<u8>) -> PhpResult<Tag> {
        let system = php::backed(spelling, SPELLING)?;
        bridge::read_spelled(&system, text.into())
            .map(Tag)
            .map_err(|failure| refusal(&failure))
    }

    /// `tag` as the system `spelling` spells it.
    ///
    /// # Errors
    ///
    /// The package's `TagError` of `Fault::Unspellable`, and a `ValueError`
    /// for a spelling there is not.
    pub fn write(spelling: &Zval, tag: &Tag) -> PhpResult<String> {
        let system = php::backed(spelling, SPELLING)?;
        bridge::write_spelled(&system, &tag.0).map_err(|failure| refusal(&failure))
    }
}

/// The package's enum of the systems that spell a language their own way.
const SPELLING: &str = "Lunarlight\\Locale\\Spelling";
