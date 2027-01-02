//! `Lunarlight\Locale\…`: the component, over its crate.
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

use std::ptr;

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_locale::{Address, AddressWords};

pub(crate) use fault::{Direction, Fault};
pub(crate) use spelling::startup;
pub(crate) use tag_error::TagError;

use crate::identity::Classes;
use crate::{failure, number};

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

/// The `TagError` the crate refused with, with the part of the tag it
/// names where it names one, in the crate's words.
///
/// The extension's `Fault` is declared from the crate's kinds, so an error
/// of a kind it has no case for is an `Error` that names it, which no build
/// of the extension's own crate makes.
fn refusal(error: lunarlight_locale::TagError) -> PhpException {
    use lunarlight_locale::TagError as Refused;
    let kind = error.kind();
    let fault = Fault::try_from(kind).ok();
    // A fault that names no part of the tag, as a tag that is too long, has
    // no subtag to give.
    let subtag = match &error {
        Refused::Malformed { subtag }
        | Refused::Repeated { subtag }
        | Refused::Unregistered { subtag }
        | Refused::Unspellable { part: subtag }
        | Refused::NoLikelySubtags { language: subtag } => Some(subtag.clone()),
        _ => None,
    };
    fault
        .map(|fault| TagError::thrown(fault, subtag, error))
        .ok_or(kind)
        .unwrap_or_else(failure::uncased)
}

/// A well-formed language tag (RFC 5646), such as `nl-BE` or `zh-Hant-TW`.
#[php_class]
#[php(name = "Lunarlight\\Locale\\Tag")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Tag(lunarlight_locale::Tag);

impl Tag {
    /// What is known of how the language addresses its reader, as the
    /// array every question of it starts with, and its words where it has
    /// them.
    fn known(&self) -> Result<(ZBox<ZendHashTable>, Option<AddressWords>), PhpException> {
        let addressing = self.0.addressing();
        let mut answer = ZendHashTable::new();
        answer.insert("addressing", addressing.name())?;
        Ok((answer, addressing.words()))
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
        lunarlight_locale::Tag::from_bytes(text.into())
            .map(Self)
            .map_err(refusal)
    }

    /// The tag, as it is written.
    pub fn __to_string(&self) -> String {
        self.0.as_str().to_owned()
    }

    /// The primary language: `nl` of `nl-BE`.
    pub fn language(&self) -> Option<String> {
        self.0.language().map(str::to_owned)
    }

    /// The extended language: `yue` of `zh-yue`.
    pub fn extlang(&self) -> Option<String> {
        self.0.extlang().map(str::to_owned)
    }

    /// The script: `Hant` of `zh-Hant-TW`.
    pub fn script(&self) -> Option<String> {
        self.0.script().map(str::to_owned)
    }

    /// The region: `BE` of `nl-BE`, `419` of `es-419`.
    pub fn region(&self) -> Option<String> {
        self.0.region().map(str::to_owned)
    }

    /// The variants: `1996` of `de-1996`.
    pub fn variants(&self) -> Vec<String> {
        self.0.variants().map(str::to_owned).collect()
    }

    /// The extensions, as they are written.
    pub fn extensions(&self) -> Option<String> {
        self.0.extensions().map(str::to_owned)
    }

    /// What is for private use, with its `x`.
    pub fn private_use(&self) -> Option<String> {
        self.0.private_use().map(str::to_owned)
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
        self.0.english_name().map(str::to_owned)
    }

    /// What CLDR calls the language in that language.
    pub fn own_name(&self) -> Option<String> {
        self.0.own_name().map(str::to_owned)
    }

    /// The language the bytes of `name` are the English or the own name
    /// of, matched without case or accents; bytes that are not UTF-8 name
    /// none.
    #[php(sensitive(name))]
    pub fn named(name: BinarySlice<u8>) -> Option<Self> {
        let name = std::str::from_utf8(name.into()).ok()?;
        lunarlight_locale::Tag::named(name).map(Self)
    }

    /// Which way the language is written.
    ///
    /// # Errors
    ///
    /// An `Error` that names the direction where no case is, which no
    /// direction of the engine's own is.
    pub fn direction(&self) -> Result<Direction, PhpException> {
        let written = self.0.direction().name();
        let direction = Direction::try_from(written).ok();
        direction
            .ok_or(("a direction", written))
            .map_err(failure::no_case)
    }

    /// What is known of how the language addresses its reader:
    /// `addressing`, which is `words`, `one_way` or `unknown`, and with
    /// `words` the lists `formal` and `informal` of its words. `unknown`
    /// says no list is held, and nothing of the language.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the arrays.
    pub fn addressing(&self) -> Result<Zval, PhpException> {
        let (mut answer, words) = self.known()?;
        if let Some(words) = words {
            for address in [Address::Formal, Address::Informal] {
                let mut listed = ZendHashTable::new();
                for word in words.words().filter(|word| word.address() == address) {
                    let mut described = ZendHashTable::new();
                    described.insert("word", word.as_str())?;
                    described.insert("exact", word.is_exact())?;
                    described.insert("ambiguous", word.is_ambiguous())?;
                    described.insert("ambiguous_at_start", word.is_ambiguous_at_start())?;
                    listed.push(described)?;
                }
                answer.insert(address.name(), listed)?;
            }
        }
        answer.into_zval(false).map_err(PhpException::from)
    }

    /// The words of `text` that address its reader: `addressing`, and with
    /// `words` the list `marks`, each with its `start` and `end` in the
    /// text's bytes, which is how PHP counts a string. The text is UTF-8,
    /// and may say who someone is, so no trace shows it.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the arrays.
    #[php(sensitive(text))]
    pub fn address_marks(&self, text: &str) -> Result<Zval, PhpException> {
        let (mut answer, words) = self.known()?;
        if let Some(words) = words {
            let mut marks = ZendHashTable::new();
            for mark in words.marks(text) {
                let range = mark.range();
                let mut described = ZendHashTable::new();
                described.insert("address", mark.address().name())?;
                described.insert("word", mark.word().as_str())?;
                described.insert("ambiguous", mark.is_ambiguous())?;
                described.insert("start", number::whole(range.start))?;
                described.insert("end", number::whole(range.end))?;
                marks.push(described)?;
            }
            answer.insert("marks", marks)?;
        }
        answer.into_zval(false).map_err(PhpException::from)
    }
}

/// What someone asks for: a language tag, or a pattern of one.
#[php_class]
#[php(name = "Lunarlight\\Locale\\Range")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Range(lunarlight_locale::Range);

impl Range {
    /// `ranges`, each as a `Range` of its own.
    fn each(ranges: &[lunarlight_locale::Range]) -> Vec<Self> {
        ranges.iter().cloned().map(Self).collect()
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
        lunarlight_locale::Range::from_bytes(text.into())
            .map(Self)
            .map_err(refusal)
    }

    /// The range that asks for `tag` and what is more specific than it.
    pub fn of(tag: &Tag) -> Self {
        Self(lunarlight_locale::Range::from(&tag.0))
    }

    /// The range, as it is written.
    pub fn __to_string(&self) -> String {
        self.0.as_str().to_owned()
    }

    /// Whether the range matches a tag, by extended filtering (RFC 4647,
    /// 3.3.2).
    pub fn matches(&self, tag: &Tag) -> bool {
        self.0.matches(&tag.0)
    }
}

/// The tags of `given`, and the values they came as, so that a choice
/// answers with the object it was handed.
fn tags(given: &ZendHashTable) -> Result<(Vec<lunarlight_locale::Tag>, Vec<Zval>), PhpException> {
    let mut tags = Vec::with_capacity(given.len());
    let mut values = Vec::with_capacity(given.len());
    for value in given.values() {
        let tag = value
            .extract::<ClassRef<Tag>>()
            .ok_or_else(|| failure::type_error("a Tag was expected"))?;
        tags.push(tag.0.clone());
        values.push(value.shallow_clone());
    }
    Ok((tags, values))
}

/// The ranges of `given`.
fn ranges(given: &ZendHashTable) -> Result<Vec<lunarlight_locale::Range>, PhpException> {
    given
        .values()
        .map(|value| {
            value
                .extract::<ClassRef<Range>>()
                .map(|range| range.0.clone())
                .ok_or_else(|| failure::type_error("a Range was expected"))
        })
        .collect()
}

/// The value `given` holds for `chosen`, which is one of `available`, the
/// tags made of it in its order.
fn handed(
    chosen: &lunarlight_locale::Tag,
    available: &[lunarlight_locale::Tag],
    given: &[Zval],
) -> Option<Zval> {
    let position = available.iter().position(|tag| ptr::eq(tag, chosen))?;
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
        std::str::from_utf8(code.into()).is_ok_and(lunarlight_locale::is_iso_639_1)
    }

    /// `text`, and what is left of it each time a subtag is dropped from its
    /// end, longest first, as the engine gives them. The text is taken as it
    /// is given, and is UTF-8.
    ///
    #[php(sensitive(text))]
    pub fn shortened(text: &str) -> Vec<String> {
        lunarlight_locale::shortened(text)
            .map(str::to_owned)
            .collect()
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
        let chosen = lunarlight_locale::filter(&ranges, &available);
        Ok(chosen
            .into_iter()
            .filter_map(|chosen| handed(chosen, &available, &given))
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
        let chosen = lunarlight_locale::lookup(&ranges, &available);
        Ok(chosen.and_then(|chosen| handed(chosen, &available, &given)))
    }

    /// The tags to look for, most specific first.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a tag is not one.
    #[php(sensitive(tags))]
    pub fn fallbacks(tags: &ZendHashTable) -> Result<Vec<Tag>, PhpException> {
        let (tags, _) = self::tags(tags)?;
        let fallbacks = lunarlight_locale::fallbacks(&tags);
        Ok(fallbacks.into_iter().map(Tag).collect())
    }
}

/// What an `Accept-Language` header asks for (RFC 9110, 12.5.4).
#[php_class]
#[php(name = "Lunarlight\\Locale\\AcceptLanguage")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct AcceptLanguage(lunarlight_locale::AcceptLanguage);

#[php_impl]
impl AcceptLanguage {
    /// How many entries of a header are read.
    const MOST_ENTRIES: i64 = 32;

    /// Reads the value of the header from its bytes: an entry that is not
    /// UTF-8 is passed over as any other that cannot be read. A header may
    /// say who someone is, so no trace shows it.
    #[php(sensitive(header))]
    pub fn read(header: BinarySlice<u8>) -> Self {
        Self(lunarlight_locale::AcceptLanguage::read_bytes(header.into()))
    }

    /// The ranges that are asked for, the most wanted first.
    pub fn ranges(&self) -> Vec<Range> {
        Range::each(self.0.ranges())
    }

    /// The ranges that are not acceptable, which have a weight of zero.
    pub fn refused(&self) -> Vec<Range> {
        Range::each(self.0.refused())
    }

    /// The one available tag that is best, among those that are not refused.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a tag is not one.
    #[php(sensitive(available))]
    pub fn lookup(&self, available: &ZendHashTable) -> Result<Option<Zval>, PhpException> {
        let (available, given) = tags(available)?;
        let chosen = self.0.lookup(&available);
        Ok(chosen.and_then(|chosen| handed(chosen, &available, &given)))
    }
}
