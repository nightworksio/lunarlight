//! A moment and a language's name in the reader's words, by the browser's
//! own `Intl`.
//!
//! A browser carries what CLDR says of every language it is set to, so a
//! page asks it rather than carrying the same again in its own module.

use js_sys::{Array, Function, Object, Reflect};
use wasm_bindgen::{JsCast as _, JsValue};
use web_sys::Navigator;

use crate::keys::member;

/// How much of a date or of a time is written, as `Intl.DateTimeFormat`
/// names its `dateStyle` and `timeStyle`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Length {
    /// `1/1/70`, `12:00 PM`.
    Short,
    /// `Jan 1, 1970`, `12:00:00 PM`.
    Medium,
    /// `January 1, 1970`, with the zone's offset beside a time.
    Long,
    /// `Thursday, January 1, 1970`, with the zone's name beside a time.
    Full,
}

impl Length {
    /// Every length.
    pub const ALL: [Self; 4] = [Self::Short, Self::Medium, Self::Long, Self::Full];

    /// The length's name, as `Intl` takes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Short => "short",
            Self::Medium => "medium",
            Self::Long => "long",
            Self::Full => "full",
        }
    }
}

/// The languages the person reads, in the order they set them in the
/// browser: what the words are asked in.
#[must_use]
pub fn languages(navigator: &Navigator) -> Vec<String> {
    let set = navigator.languages();
    set.iter()
        .filter_map(|language| JsValue::as_string(&language))
        .collect()
}

/// Those of `languages` the browser reads as a language's tag. One it does
/// not would have it refuse them all.
fn readable(intl: &JsValue, languages: &[impl AsRef<str>]) -> Array {
    let read = Array::new();
    let Ok(canonical) = member(intl, "getCanonicalLocales").dyn_into::<Function>() else {
        return read;
    };
    for language in languages {
        let asked = JsValue::from_str(language.as_ref());
        if canonical.call1(intl, &asked).is_ok() {
            read.push(&asked);
        }
    }
    read
}

/// What the constructor `name` of `Intl` makes for `languages`, with
/// `options`. None where the browser has no such constructor, or refuses
/// what it is given.
fn made(name: &str, languages: &[impl AsRef<str>], options: &[(&str, &str)]) -> Option<JsValue> {
    let intl = member(&js_sys::global(), "Intl");
    let make = member(&intl, name).dyn_into::<Function>().ok()?;
    let given = Object::new();
    for (option, value) in options {
        Reflect::set(&given, &(*option).into(), &(*value).into()).ok()?;
    }
    let arguments = Array::new();
    arguments.push(&readable(&intl, languages).into());
    arguments.push(&given.into());
    Reflect::construct(&make, &arguments).ok()
}

/// What the method `name` of `made` answers for `given`, where it is a text.
fn asked(made: &JsValue, name: &str, given: &JsValue) -> Option<String> {
    let method = member(made, name).dyn_into::<Function>().ok()?;
    method.call1(made, given).ok()?.as_string()
}

/// The moment `at_ms`, in milliseconds since 1970 as `Date.now()` answers
/// one, written in the first of `languages` the browser has the words of,
/// and in the person's own time zone.
///
/// `date` and `time` say how much of each is written, and where neither is
/// given the browser writes the date in figures. With no languages, or none
/// it reads, it writes in its own. None where the moment is past what a
/// date holds, or the browser has no `Intl`.
#[must_use]
pub fn moment_in(
    languages: &[impl AsRef<str>],
    at_ms: f64,
    date: Option<Length>,
    time: Option<Length>,
) -> Option<String> {
    let styles = [("dateStyle", date), ("timeStyle", time)];
    let options: Vec<(&str, &str)> = styles
        .into_iter()
        .filter_map(|(option, length)| Some((option, length?.name())))
        .collect();
    let writer = made("DateTimeFormat", languages, &options)?;
    asked(&writer, "format", &at_ms.into())
}

/// What the language `tag` is called in the first of `languages` the
/// browser has the words of: `Engels` for `en` to a reader of Dutch, and
/// `British English` for `en-GB` to one of English.
///
/// None where `tag` is no language's tag, the browser knows no name for it,
/// or has no `Intl`. It is never the tag itself, so the caller says what is
/// shown instead.
#[must_use]
pub fn language_in(languages: &[impl AsRef<str>], tag: &str) -> Option<String> {
    let options = [("type", "language"), ("fallback", "none")];
    let names = made("DisplayNames", languages, &options)?;
    asked(&names, "of", &tag.into())
}
