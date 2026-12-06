//! gettext's `Plural-Forms`: the C expression of a PO file's header, read,
//! evaluated and held against CLDR's categories.
//!
//! A count and the value of an expression are 64-bit unsigned numbers, which
//! a PHP integer does not hold, so both cross as decimal text.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use lunarlight_messageformat::{EvaluationError, FormFinding, PluralFormsError};
use serde_json::{Value as Json, json};

use super::{UNREADABLE, locale, value_error};
use crate::{failure, json};

/// An expression that has no value for a count. Its message says why, and
/// its `kind` is the name that has in every language: `division_by_zero` or
/// `too_deep`.
pub(crate) const UNEVALUABLE: failure::Exception = failure::Exception {
    name: "Lunarlight\\Native\\MessageFormat\\Unevaluable",
    fields: &["kind"],
};

/// The `Unreadable` of a header, with its one error: reading stops at the
/// first.
fn unreadable(error: &PluralFormsError) -> PhpException {
    let errors = json!([{
        "kind": error.kind.name(),
        "start": error.span.start,
        "end": error.span.end,
    }]);
    match json::php(&errors) {
        Ok(errors) => UNREADABLE.thrown(&error.to_string(), vec![errors]),
        Err(failed) => failed,
    }
}

fn unevaluable(error: EvaluationError) -> PhpException {
    let mut kind = Zval::new();
    match kind.set_string(error.name(), false) {
        Ok(()) => UNEVALUABLE.thrown(&error.to_string(), vec![kind]),
        Err(failed) => failed.into(),
    }
}

/// The count `text` writes: a whole number from zero, in decimal, of 64
/// bits at the most.
fn count(text: &str) -> PhpResult<u64> {
    text.parse()
        .ok()
        .filter(|_| text.bytes().all(|digit| digit.is_ascii_digit()))
        .ok_or_else(|| {
            value_error(format!(
                "{text:?} is no count: a count is a whole number from 0 to 18446744073709551615, in decimal"
            ))
        })
}

/// What a `Plural-Forms` field says: how many forms a language has, and
/// which of them a count takes.
#[php_class]
#[php(name = "Lunarlight\\Native\\MessageFormat\\PluralForms")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct PluralForms(lunarlight_messageformat::PluralForms);

#[php_impl]
impl PluralForms {
    /// The value of a `Plural-Forms` field, `nplurals=N; plural=EXPR;`.
    ///
    /// # Errors
    ///
    /// An `Unreadable`, with the error and its place, where it cannot be
    /// read.
    pub fn parse(value: &str) -> PhpResult<Self> {
        lunarlight_messageformat::PluralForms::parse(value)
            .map(Self)
            .map_err(|error| unreadable(&error))
    }

    /// The `Plural-Forms` of a PO header, the `msgstr` of the entry with an
    /// empty `msgid`, and nothing where it has none.
    ///
    /// # Errors
    ///
    /// An `Unreadable`, with the error and its place in the header, where
    /// the field cannot be read or is there twice.
    pub fn from_header(header: &str) -> PhpResult<Option<Self>> {
        lunarlight_messageformat::PluralForms::from_header(header)
            .map(|found| found.map(Self))
            .map_err(|error| unreadable(&error))
    }

    /// How many forms the language has.
    pub fn nplurals(&self) -> usize {
        self.0.nplurals()
    }

    /// The value of the expression for `count`, both in decimal.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `count` is no count, and an `Unevaluable` where
    /// the expression has no value for it.
    pub fn evaluate(&self, count: &str) -> PhpResult<String> {
        self.0
            .evaluate(self::count(count)?)
            .map(|value| value.to_string())
            .map_err(unevaluable)
    }

    /// The form gettext takes for `count`, in decimal: the value of the
    /// expression, or the first form where it has none or the value is not
    /// below `nplurals`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `count` is no count.
    pub fn form(&self, count: &str) -> PhpResult<usize> {
        Ok(self.0.form(self::count(count)?))
    }

    /// How the forms go with the cardinal categories CLDR gives `locale`:
    /// `forms`, the categories of each form; `names`, the category that
    /// names each form, or `null`; `findings`, where the header and CLDR
    /// disagree, each with its `kind` and what it is about; and `agrees`,
    /// whether there is none.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `locale` is no language tag.
    pub fn categories(&self, locale: &str) -> PhpResult<Zval> {
        let mapping = self.0.categories(&self::locale(locale)?);
        let written = |categories: &[lunarlight_messageformat::Category]| -> Vec<&'static str> {
            categories.iter().map(|category| category.name()).collect()
        };
        let forms: Vec<Json> = mapping
            .forms()
            .iter()
            .map(|categories| json!(written(categories)))
            .collect();
        let named: Vec<Json> = (0..mapping.forms().len())
            .map(|form| {
                json!(
                    mapping
                        .category(form)
                        .map(lunarlight_messageformat::Category::name)
                )
            })
            .collect();
        let findings: Vec<Json> = mapping
            .findings()
            .iter()
            .map(|finding| {
                let kind = finding.name();
                match finding {
                    FormFinding::Unevaluable { count, error } => {
                        json!({ "kind": kind, "count": count.to_string(), "error": error.name() })
                    }
                    FormFinding::OutOfRange { count, value } => {
                        json!({ "kind": kind, "count": count.to_string(), "value": value.to_string() })
                    }
                    FormFinding::UnusedForm { form } => json!({ "kind": kind, "form": form }),
                    FormFinding::SharedForm { form, categories } => {
                        json!({ "kind": kind, "form": form, "categories": written(categories) })
                    }
                    FormFinding::SplitCategory { category, forms } => {
                        json!({ "kind": kind, "category": category.name(), "forms": forms })
                    }
                    // A finding this build does not know says its kind.
                    _ => json!({ "kind": kind }),
                }
            })
            .collect();
        json::php(&json!({
            "forms": forms,
            "names": named,
            "findings": findings,
            "agrees": mapping.agrees(),
        }))
    }

    /// The field as it is written back: `nplurals=N; plural=EXPR;`, with
    /// the parentheses C needs and no others.
    pub fn __to_string(&self) -> String {
        self.0.to_string()
    }
}
