//! `messageformat`: a message read once and asked about, written with the
//! application's own functions through the question loop, the plural rules
//! of a locale, and gettext's `Plural-Forms`. A request and an answer are
//! JSON, as the bridge's module writes them, and a count crosses as decimal
//! text.

use lunarlight_bridge::messageformat as bridge;
use pyo3::prelude::*;

use crate::failure::{answered, guarded, guarded_over};
use crate::task::written;

/// Adds the classes and functions of `messageformat` to `module`.
pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<Message>()?;
    module.add_class::<PluralRules>()?;
    module.add_class::<PluralForms>()?;
    module.add_function(wrap_pyfunction!(messageformat_number, module)?)?;
    module.add_function(wrap_pyfunction!(messageformat_is_function_error, module)?)?;
    module.add_function(wrap_pyfunction!(messageformat_pseudo, module)?)?;
    module.add_function(wrap_pyfunction!(messageformat_pseudo_laravel, module)?)?;
    module.add_function(wrap_pyfunction!(messageformat_pseudo_keeping, module)?)?;
    let write_keeping = wrap_pyfunction!(messageformat_pseudo_write_keeping, module)?;
    module.add_function(write_keeping)?;
    let laravel_keeping = wrap_pyfunction!(messageformat_pseudo_laravel_keeping, module)?;
    module.add_function(laravel_keeping)?;
    Ok(())
}

/// A message that was read, and has nothing wrong with it.
#[pyclass(frozen, module = "lunarlight_native._native")]
pub(crate) struct Message(bridge::Message);

#[pymethods]
impl Message {
    /// The message `text` writes, in `syntax`: `mf1` or `mf2`.
    #[staticmethod]
    fn parse(text: &str, syntax: &str) -> PyResult<Self> {
        guarded_over(text.len(), || {
            bridge::Message::parse(text, syntax).map(Self)
        })
    }

    /// Its arguments, by name, as JSON.
    fn arguments(&self) -> PyResult<String> {
        answered(|| self.0.arguments())
    }

    /// What someone should look at in it, written for `locale`, as JSON.
    fn check(&self, locale: &str) -> PyResult<String> {
        guarded(|| self.0.check(locale))
    }

    /// What someone should look at in it, as a translation of `source`, as
    /// JSON.
    fn compare(&self, source: &Self) -> PyResult<String> {
        answered(|| self.0.compare(&source.0))
    }

    /// The message written as the JSON `request` asks: the answer as JSON,
    /// or a `Task` where it asks the host for a function's call.
    fn format(&self, py: Python<'_>, request: &str) -> PyResult<Py<PyAny>> {
        written(py, answered(|| self.0.format(request))?)
    }
}

/// The plural rules of a locale, cardinal or ordinal.
#[pyclass(frozen, module = "lunarlight_native._native")]
pub(crate) struct PluralRules(bridge::PluralRules);

#[pymethods]
impl PluralRules {
    /// The rules by which `locale` counts.
    #[staticmethod]
    fn cardinal(locale: &str) -> PyResult<Self> {
        guarded(|| bridge::PluralRules::cardinal(locale).map(Self))
    }

    /// The rules by which `locale` orders.
    #[staticmethod]
    fn ordinal(locale: &str) -> PyResult<Self> {
        guarded(|| bridge::PluralRules::ordinal(locale).map(Self))
    }

    /// The category of the number `number` writes as MF2 writes one.
    fn category(&self, number: &str) -> PyResult<&'static str> {
        guarded(|| self.0.category(number))
    }

    /// Its categories, each with the rule that chooses it, as JSON.
    fn categories(&self) -> PyResult<String> {
        answered(|| self.0.categories())
    }

    /// CLDR's samples of the numbers each category is for, as JSON.
    fn samples(&self) -> PyResult<String> {
        answered(|| self.0.samples())
    }
}

/// What a `Plural-Forms` field says.
#[pyclass(frozen, module = "lunarlight_native._native")]
pub(crate) struct PluralForms(bridge::PluralForms);

#[pymethods]
impl PluralForms {
    /// The value of a `Plural-Forms` field.
    #[staticmethod]
    fn parse(value: &str) -> PyResult<Self> {
        guarded(|| bridge::PluralForms::parse(value).map(Self))
    }

    /// The `Plural-Forms` of a PO header, or `None` where it has none.
    #[staticmethod]
    fn from_header(header: &str) -> PyResult<Option<Self>> {
        guarded(|| bridge::PluralForms::from_header(header).map(|found| found.map(Self)))
    }

    /// How many forms the language has.
    fn nplurals(&self) -> PyResult<usize> {
        answered(|| self.0.nplurals())
    }

    /// The value of the expression for `count`, both in decimal.
    fn evaluate(&self, count: &str) -> PyResult<String> {
        guarded(|| self.0.evaluate(count))
    }

    /// The form gettext takes for `count`.
    fn form(&self, count: &str) -> PyResult<usize> {
        guarded(|| self.0.form(count))
    }

    /// How the forms go with the cardinal categories CLDR gives `locale`,
    /// as JSON.
    fn categories(&self, locale: &str) -> PyResult<String> {
        guarded(|| self.0.categories(locale))
    }

    /// The field as it is written back.
    fn written(&self) -> PyResult<String> {
        answered(|| self.0.written())
    }
}

/// The number `text` writes, as MF2 writes one, written as the engine
/// writes it.
#[pyfunction]
fn messageformat_number(text: &str) -> PyResult<String> {
    guarded(|| bridge::number(text))
}

/// Whether `kind` names an error an application's function may answer
/// with.
#[pyfunction]
fn messageformat_is_function_error(kind: &str) -> PyResult<bool> {
    answered(|| bridge::is_function_error(kind))
}

/// The message `text` writes, in `syntax`, written as a pseudo-localised
/// message in the same syntax, as the JSON `options` ask.
#[pyfunction]
fn messageformat_pseudo(text: &str, syntax: &str, options: &str) -> PyResult<String> {
    guarded_over(text.len(), || bridge::pseudo(text, syntax, options))
}

/// The plain message of Laravel `text` writes, written as a
/// pseudo-localised one, as the JSON `options` ask.
#[pyfunction]
fn messageformat_pseudo_laravel(text: &str, options: &str) -> PyResult<String> {
    guarded_over(text.len(), || bridge::pseudo_laravel(text, options))
}

/// `text`, in a syntax of the caller's own, written as a pseudo-localised
/// one around the ranges the JSON `keep` writes, as the JSON `options` ask.
#[pyfunction]
fn messageformat_pseudo_keeping(text: &str, keep: &str, options: &str) -> PyResult<String> {
    guarded_over(text.len(), || bridge::pseudo_keeping(text, keep, options))
}

/// The message `text` writes, in `syntax`, written as a pseudo-localised
/// one but for what of its texts is in the ranges the JSON `keep` writes,
/// as the JSON `options` ask.
#[pyfunction]
fn messageformat_pseudo_write_keeping(
    text: &str,
    syntax: &str,
    keep: &str,
    options: &str,
) -> PyResult<String> {
    guarded_over(text.len(), || {
        bridge::pseudo_write_keeping(text, syntax, keep, options)
    })
}

/// The plain message of Laravel `text` writes, written as a
/// pseudo-localised one but for what is in the ranges the JSON `keep`
/// writes, as the JSON `options` ask.
#[pyfunction]
fn messageformat_pseudo_laravel_keeping(text: &str, keep: &str, options: &str) -> PyResult<String> {
    guarded_over(text.len(), || {
        bridge::pseudo_laravel_keeping(text, keep, options)
    })
}
