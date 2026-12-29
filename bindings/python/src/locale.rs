//! `locale`: language tags, the ranges someone asks for, `Accept-Language`,
//! how systems spell a language and the words a language addresses its
//! reader with, each read from its bytes as the bridge reads them. Several tags or ranges are a JSON list of their
//! texts, and a choice among them is its position in that list.

use lunarlight_bridge::locale as bridge;
use pyo3::prelude::*;

use crate::failure::{answered, guarded};

/// Adds the classes and functions of `locale` to `module`.
pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<Tag>()?;
    module.add_class::<Range>()?;
    module.add_class::<AcceptLanguage>()?;
    module.add_function(wrap_pyfunction!(locale_is_iso_639_1, module)?)?;
    module.add_function(wrap_pyfunction!(locale_shortened, module)?)?;
    module.add_function(wrap_pyfunction!(locale_filter, module)?)?;
    module.add_function(wrap_pyfunction!(locale_lookup, module)?)?;
    module.add_function(wrap_pyfunction!(locale_fallbacks, module)?)?;
    module.add_function(wrap_pyfunction!(locale_read_spelled, module)?)?;
    module.add_function(wrap_pyfunction!(locale_read_any_spelled, module)?)?;
    module.add_function(wrap_pyfunction!(locale_write_spelled, module)?)?;
    Ok(())
}

/// A well-formed language tag (RFC 5646), such as `nl-BE`.
#[pyclass(frozen, module = "lunarlight_native._native")]
pub(crate) struct Tag(bridge::Tag);

#[pymethods]
impl Tag {
    /// The tag `text` writes.
    #[staticmethod]
    fn parse(text: &[u8]) -> PyResult<Self> {
        guarded(|| bridge::Tag::parse(text).map(Self))
    }

    /// The tag, as it is written.
    fn text(&self) -> PyResult<String> {
        answered(|| self.0.text())
    }

    /// Its parts, as JSON.
    fn parts(&self) -> PyResult<String> {
        answered(|| self.0.parts())
    }

    /// The one form of the tags that mean the same.
    fn canonical(&self) -> PyResult<Self> {
        answered(|| Self(self.0.canonical()))
    }

    /// Asks the IANA registry whether each subtag exists.
    fn validate(&self) -> PyResult<()> {
        guarded(|| self.0.validate())
    }

    /// The tag with the script and region it leaves out, as CLDR finds
    /// them likely.
    fn maximize(&self) -> PyResult<Self> {
        guarded(|| self.0.maximize().map(Self))
    }

    /// The shortest tag that `maximize` gives the same tag for.
    fn minimize(&self) -> PyResult<Self> {
        guarded(|| self.0.minimize().map(Self))
    }

    /// What CLDR calls the language in English.
    fn english_name(&self) -> PyResult<Option<String>> {
        answered(|| self.0.english_name())
    }

    /// What CLDR calls the language in that language.
    fn own_name(&self) -> PyResult<Option<String>> {
        answered(|| self.0.own_name())
    }

    /// The language `name` is the English or the own name of.
    #[staticmethod]
    fn named(name: &[u8]) -> PyResult<Option<Self>> {
        answered(|| bridge::Tag::named(name).map(Self))
    }

    /// Which way the language is written: `ltr` or `rtl`.
    fn direction(&self) -> PyResult<&'static str> {
        answered(|| self.0.direction())
    }

    /// What is known of how the language addresses its reader, and its
    /// words where it has them, as JSON.
    fn addressing(&self) -> PyResult<String> {
        answered(|| self.0.addressing())
    }

    /// The words of `text` that address its reader, each with where it is
    /// in the bytes of the text's UTF-8, as JSON.
    fn address_marks(&self, text: &str) -> PyResult<String> {
        answered(|| self.0.address_marks(text))
    }
}

/// What someone asks for: a language tag, or a pattern of one.
#[pyclass(frozen, module = "lunarlight_native._native")]
pub(crate) struct Range(bridge::Range);

#[pymethods]
impl Range {
    /// The range `text` writes.
    #[staticmethod]
    fn parse(text: &[u8]) -> PyResult<Self> {
        guarded(|| bridge::Range::parse(text).map(Self))
    }

    /// The range that asks for `tag` and what is more specific than it.
    #[staticmethod]
    fn of(tag: &Tag) -> PyResult<Self> {
        answered(|| Self(bridge::Range::of(&tag.0)))
    }

    /// The range, as it is written.
    fn text(&self) -> PyResult<String> {
        answered(|| self.0.text())
    }

    /// Whether the range matches `tag`.
    fn matches(&self, tag: &Tag) -> PyResult<bool> {
        answered(|| self.0.matches(&tag.0))
    }
}

/// What an `Accept-Language` header asks for.
#[pyclass(frozen, module = "lunarlight_native._native")]
pub(crate) struct AcceptLanguage(bridge::AcceptLanguage);

#[pymethods]
impl AcceptLanguage {
    /// The value of the header, read from its bytes. It is never refused.
    #[staticmethod]
    fn read(header: &[u8]) -> PyResult<Self> {
        answered(|| Self(bridge::AcceptLanguage::read(header)))
    }

    /// The ranges that are asked for, the most wanted first, as JSON.
    fn ranges(&self) -> PyResult<String> {
        answered(|| self.0.ranges())
    }

    /// The ranges that are not acceptable, as JSON.
    fn refused(&self) -> PyResult<String> {
        answered(|| self.0.refused())
    }

    /// The position in the JSON list `available` of the one tag that is
    /// best, or `null`, as JSON.
    fn lookup(&self, available: &str) -> PyResult<String> {
        guarded(|| self.0.lookup(available))
    }
}

/// Whether `code` is a code of ISO 639-1, in any case.
#[pyfunction]
fn locale_is_iso_639_1(code: &[u8]) -> PyResult<bool> {
    answered(|| bridge::is_iso_639_1(code))
}

/// `text`, and what is left of it each time a subtag is dropped from its
/// end, as a JSON list.
#[pyfunction]
fn locale_shortened(text: &str) -> PyResult<String> {
    answered(|| bridge::shortened(text))
}

/// The positions of the `available` tags that any of the `ranges` matches,
/// as a JSON list.
#[pyfunction]
fn locale_filter(ranges: &str, available: &str) -> PyResult<String> {
    guarded(|| bridge::filter(ranges, available))
}

/// The position of the one available tag that is best for `ranges`, or
/// `null`, as JSON.
#[pyfunction]
fn locale_lookup(ranges: &str, available: &str) -> PyResult<String> {
    guarded(|| bridge::lookup(ranges, available))
}

/// The tags to look for, most specific first, for someone who asks for
/// `tags`, as a JSON list.
#[pyfunction]
fn locale_fallbacks(tags: &str) -> PyResult<String> {
    guarded(|| bridge::fallbacks(tags))
}

/// The language `text` spells in the system `spelling`.
#[pyfunction]
fn locale_read_spelled(spelling: &str, text: &[u8]) -> PyResult<Tag> {
    guarded(|| bridge::read_spelled(spelling, text).map(Tag))
}

/// The language `text` spells in whichever system wrote it, and the name
/// of that system.
#[pyfunction]
fn locale_read_any_spelled(text: &[u8]) -> PyResult<(Tag, &'static str)> {
    guarded(|| bridge::read_any_spelled(text).map(|(tag, spelling)| (Tag(tag), spelling)))
}

/// `tag` as the system `spelling` spells it.
#[pyfunction]
fn locale_write_spelled(spelling: &str, tag: &Tag) -> PyResult<String> {
    guarded(|| bridge::write_spelled(spelling, &tag.0))
}
