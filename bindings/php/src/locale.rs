//! `Lunarlight\Native\Locale\…`: the classes of
//! `nightworksio/lunarlight-locale`, over `lunarlight-locale`.
//!
//! `Tag`, `Range`, `Languages` and `AcceptLanguage` take and give what the
//! package's classes of the same names do, and a choice among tags answers
//! with the very objects it was handed. The package's `Spelling` is an enum
//! with methods, which an extension cannot add to, so its native class has
//! static methods that take the case, or its value, first. An error is the
//! package's `TagError`, of the same `Fault`.

use std::ptr;

use ext_php_rs::binary::Binary;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use ext_php_rs::zend::ce;
use lunarlight_locale::TagError;

use crate::{failure, php};

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .class::<Tag>()
        .class::<Range>()
        .class::<Languages>()
        .class::<AcceptLanguage>()
        .class::<Spelling>()
}

/// The package's `TagError` for `error`.
fn refusal(error: &TagError) -> PhpException {
    refused(error, b"", "")
}

/// The package's `TagError` for `error`, met in `given`, which the engine
/// read as `read`: the subtag it names is the part of `given` it was, byte
/// for byte, as the package names it.
fn refused(error: &TagError, given: &[u8], read: &str) -> PhpException {
    // Asked of each fault that names a part of the tag, and of no other: one
    // that names none, as a tag that is too long, has no subtag to give.
    let subtag = if let TagError::Malformed { subtag }
    | TagError::Repeated { subtag }
    | TagError::Unregistered { subtag } = error
    {
        Some(subtag.as_str())
    } else if let TagError::Unspellable { part } = error {
        Some(part.as_str())
    } else if let TagError::NoLikelySubtags { language } = error {
        Some(language.as_str())
    } else {
        None
    };
    let subtag = subtag.map_or_else(
        || Ok(Zval::new()),
        |subtag| Binary::from(spelled(subtag, given, read).to_vec()).into_zval(false),
    );
    let made = subtag.map_err(PhpException::from).and_then(|subtag| {
        let fault = failure::case("Lunarlight\\Locale\\Fault", error.kind())?;
        failure::new("Lunarlight\\Locale\\TagError", vec![&fault, &subtag])
    });
    match made {
        Ok(exception) => failure::throw(exception),
        Err(failed) => failed,
    }
}

/// What separates the parts of a tag, a range and a system's spelling.
fn separates(byte: u8) -> bool {
    matches!(byte, b'-' | b'_' | b'+' | b'@' | b'.')
}

/// `subtag`, which the engine named in `read`, as `given` spells it. They
/// differ only where `given` is not UTF-8, and then part for part.
fn spelled<'a>(subtag: &'a str, given: &'a [u8], read: &str) -> &'a [u8] {
    if given == read.as_bytes() {
        return subtag.as_bytes();
    }
    given
        .split(|byte| separates(*byte))
        .zip(read.as_bytes().split(|byte| separates(*byte)))
        .find(|(_, part)| *part == subtag.as_bytes())
        .map_or(subtag.as_bytes(), |(part, _)| part)
}

/// `text` as the engine reads it. A tag is ASCII, so a byte that is not
/// UTF-8 is no part of one, and stands as a NUL, which is no part of one
/// either: it is refused where the package refuses that byte, and a text
/// keeps its length in bytes, by which a long one is refused.
fn text(text: &[u8]) -> String {
    let mut read = String::with_capacity(text.len());
    for chunk in text.utf8_chunks() {
        read.push_str(chunk.valid());
        read.extend(chunk.invalid().iter().map(|_| '\0'));
    }
    read
}

/// A well-formed language tag (RFC 5646), such as `nl-BE` or `zh-Hant-TW`.
#[php_class]
#[php(name = "Lunarlight\\Native\\Locale\\Tag")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Tag(lunarlight_locale::Tag);

#[php_impl]
impl Tag {
    /// The longest tag that is read, in bytes.
    const LONGEST: i64 = 128;

    /// The tag `text` writes.
    ///
    /// # Errors
    ///
    /// The package's `TagError` where `text` is not a language tag.
    #[php(sensitive(text))]
    pub fn parse(text: BinarySlice<u8>) -> PhpResult<Self> {
        let given: &[u8] = text.into();
        let read = self::text(given);
        read.parse()
            .map(Self)
            .map_err(|error| refused(&error, given, &read))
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
    /// The package's `TagError` of `Fault::Unregistered`, with the first
    /// subtag that does not exist.
    pub fn validate(&self) -> PhpResult<()> {
        self.0.validate().map_err(|error| refusal(&error))
    }

    /// The tag with the script and region it leaves out, as CLDR finds them
    /// likely.
    ///
    /// # Errors
    ///
    /// The package's `TagError`, as the package's `Tag::maximize` throws it.
    pub fn maximize(&self) -> PhpResult<Self> {
        self.0.maximize().map(Self).map_err(|error| refusal(&error))
    }

    /// The shortest tag that `maximize` gives the same tag for.
    ///
    /// # Errors
    ///
    /// As `maximize`.
    pub fn minimize(&self) -> PhpResult<Self> {
        self.0.minimize().map(Self).map_err(|error| refusal(&error))
    }
}

/// What someone asks for: a language tag, or a pattern of one.
#[php_class]
#[php(name = "Lunarlight\\Native\\Locale\\Range")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Range(lunarlight_locale::Range);

#[php_impl]
impl Range {
    /// The range `text` writes.
    ///
    /// # Errors
    ///
    /// The package's `TagError` where `text` is no range.
    #[php(sensitive(text))]
    pub fn parse(text: BinarySlice<u8>) -> PhpResult<Self> {
        let given: &[u8] = text.into();
        let read = self::text(given);
        read.parse()
            .map(Self)
            .map_err(|error| refused(&error, given, &read))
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

/// The tags of `given`, each with the value it came as, so that a choice
/// answers with the object it was handed.
fn tags(given: &ZendHashTable) -> PhpResult<Vec<(lunarlight_locale::Tag, Zval)>> {
    given
        .values()
        .map(|value| {
            let tag = value
                .extract::<ClassRef<Tag>>()
                .ok_or_else(|| failure::type_error("a Tag was expected"))?;
            Ok((tag.0.clone(), value.shallow_clone()))
        })
        .collect()
}

fn ranges(given: &ZendHashTable) -> PhpResult<Vec<lunarlight_locale::Range>> {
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

/// The value `chosen` came as, which is one of `available`.
fn handed(
    chosen: &lunarlight_locale::Tag,
    engine: &[lunarlight_locale::Tag],
    given: &[(lunarlight_locale::Tag, Zval)],
) -> Option<Zval> {
    engine
        .iter()
        .position(|tag| ptr::eq(tag, chosen))
        .and_then(|at| given.get(at))
        .map(|(_, value)| value.shallow_clone())
}

/// The tags that match the languages someone asked for (RFC 4647), and
/// where to look for a text.
#[php_class]
#[php(name = "Lunarlight\\Native\\Locale\\Languages")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Languages;

#[php_impl]
impl Languages {
    /// `text`, and what is left of it each time a subtag is dropped from its
    /// end, longest first, as the package's `Languages::shortened` gives
    /// them. The text is taken as it is given, and is UTF-8: the package
    /// shortens any other itself.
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
    pub fn filter(ranges: &ZendHashTable, available: &ZendHashTable) -> PhpResult<Vec<Zval>> {
        let ranges = self::ranges(ranges)?;
        let given = tags(available)?;
        let engine: Vec<_> = given.iter().map(|(tag, _)| tag.clone()).collect();
        Ok(lunarlight_locale::filter(&ranges, &engine)
            .into_iter()
            .filter_map(|chosen| handed(chosen, &engine, &given))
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
        let given = tags(available)?;
        let engine: Vec<_> = given.iter().map(|(tag, _)| tag.clone()).collect();
        Ok(lunarlight_locale::lookup(&ranges, &engine)
            .and_then(|chosen| handed(chosen, &engine, &given)))
    }

    /// The tags to look for, most specific first.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a tag is not one.
    #[php(sensitive(tags))]
    pub fn fallbacks(tags: &ZendHashTable) -> PhpResult<Vec<Tag>> {
        let tags: Vec<_> = self::tags(tags)?.into_iter().map(|(tag, _)| tag).collect();
        Ok(lunarlight_locale::fallbacks(&tags)
            .into_iter()
            .map(Tag)
            .collect())
    }
}

/// What an `Accept-Language` header asks for (RFC 9110, 12.5.4).
#[php_class]
#[php(name = "Lunarlight\\Native\\Locale\\AcceptLanguage")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct AcceptLanguage(lunarlight_locale::AcceptLanguage);

#[php_impl]
impl AcceptLanguage {
    /// How many entries of a header are read.
    const MOST: i64 = 32;

    /// Reads the value of the header.
    pub fn read(header: BinarySlice<u8>) -> Self {
        Self(lunarlight_locale::AcceptLanguage::read(&text(
            header.into(),
        )))
    }

    /// The ranges that are asked for, the most wanted first.
    pub fn ranges(&self) -> Vec<Range> {
        self.0.ranges().iter().cloned().map(Range).collect()
    }

    /// The ranges that are not acceptable, which have a weight of zero.
    pub fn refused(&self) -> Vec<Range> {
        self.0.refused().iter().cloned().map(Range).collect()
    }

    /// The one available tag that is best, among those that are not refused.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a tag is not one.
    #[php(sensitive(available))]
    pub fn lookup(&self, available: &ZendHashTable) -> PhpResult<Option<Zval>> {
        let given = tags(available)?;
        let engine: Vec<_> = given.iter().map(|(tag, _)| tag.clone()).collect();
        Ok(self
            .0
            .lookup(&engine)
            .and_then(|chosen| handed(chosen, &engine, &given)))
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
        let given: &[u8] = text.into();
        let read = self::text(given);
        system(spelling)?
            .read(&read)
            .map(Tag)
            .map_err(|error| refused(&error, given, &read))
    }

    /// `tag` as the system `spelling` spells it.
    ///
    /// # Errors
    ///
    /// The package's `TagError` of `Fault::Unspellable`, and a `ValueError`
    /// for a spelling there is not.
    pub fn write(spelling: &Zval, tag: &Tag) -> PhpResult<String> {
        system(spelling)?
            .write(&tag.0)
            .map_err(|error| refusal(&error))
    }
}

fn system(spelling: &Zval) -> PhpResult<lunarlight_locale::Spelling> {
    match php::backed(spelling, "Lunarlight\\Locale\\Spelling")?.as_str() {
        "posix" => Ok(lunarlight_locale::Spelling::Posix),
        "android" => Ok(lunarlight_locale::Spelling::Android),
        "underscored" => Ok(lunarlight_locale::Spelling::Underscored),
        other => Err(PhpException::new(
            format!("{other:?} is no spelling"),
            0,
            ce::value_error(),
        )),
    }
}
