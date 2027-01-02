//! gettext's `Plural-Forms`: the C expression of a PO file's header, read,
//! evaluated and held against CLDR's categories.
//!
//! A count and the value of an expression are 64-bit unsigned numbers, which
//! a PHP integer does not hold, so both cross as decimal text.

use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_messageformat::{Category, EvaluationError, FormFinding};

use super::Unreadable;
use crate::entries::runtime_exception;
use crate::failure::value_error;
#[cfg(feature = "problem")]
use crate::problem::made::explained_if_made;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem};
use crate::thrown::{Made, thrown_by_factories};

/// An expression that has no value for a count. Its message says why.
/// Only the extension makes one.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\MessageFormat\\Unevaluable")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct Unevaluable {
    /// The crate's error, which none is where PHP made the exception with no
    /// constructor, which PHP never does of a final class of an extension.
    error: Option<EvaluationError>,
}

#[php_impl]
impl Unevaluable {
    /// The name the refusal has in every language: `division_by_zero` or
    /// `too_deep`.
    #[php(getter)]
    pub fn get_reason(&self) -> &'static str {
        self.error
            .map_or_else(Default::default, EvaluationError::kind)
    }

    /// The same name, which every refusal answers as its kind.
    pub fn kind(&self) -> &'static str {
        self.get_reason()
    }
}

/// The refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for Unevaluable {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        explained_if_made(self.error.as_ref(), code)
    }
}

/// The `Unevaluable` of an expression that has no value for a count, to be
/// thrown.
fn unevaluable(error: EvaluationError) -> PhpException {
    let fields = Unevaluable { error: Some(error) };
    Made::of(fields, &error).thrown()
}

/// The count `text` writes, in decimal.
///
/// # Errors
///
/// A `ValueError` where it is none, in the words every language refuses it
/// in.
fn count(text: &str) -> Result<u64, PhpException> {
    lunarlight_messageformat::PluralForms::count(text)
        .map_err(|refused| value_error(refused.to_string()))
}

/// A finding as PHP is told it: its kind, and the fields of each kind this
/// build knows. A finding of another kind says its kind alone.
fn finding(finding: &FormFinding) -> Result<Zval, PhpException> {
    let mut written = ZendHashTable::new();
    written.insert("kind", finding.name())?;
    if let FormFinding::Unevaluable { count, error } = finding {
        written.insert("count", count.to_string())?;
        written.insert("error", error.kind())?;
    }
    if let FormFinding::OutOfRange { count, value } = finding {
        written.insert("count", count.to_string())?;
        written.insert("value", value.to_string())?;
    }
    if let FormFinding::UnusedForm { form } | FormFinding::SharedForm { form, .. } = finding {
        written.insert("form", crate::number::whole(*form))?;
    }
    if let FormFinding::SharedForm { categories, .. } = finding {
        written.insert("categories", Category::names(categories))?;
    }
    if let FormFinding::SplitCategory { category, forms } = finding {
        written.insert("category", category.name())?;
        let forms: Vec<i64> = forms.iter().copied().map(crate::number::whole).collect();
        written.insert("forms", forms)?;
    }
    written.into_zval(false).map_err(PhpException::from)
}

/// What a `Plural-Forms` field says: how many forms a language has, and
/// which of them a count takes.
#[php_class]
#[php(name = "Lunarlight\\MessageFormat\\PluralForms")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct PluralForms(lunarlight_messageformat::PluralForms);

#[php_impl]
impl PluralForms {
    /// The longest value that is read, in bytes: the room the largest
    /// expression takes as it is written.
    const MOST_BYTES: i64 = 5140;

    /// The most nodes an expression has.
    const MOST_NODES: i64 = 256;

    /// How deep an expression is nested, at most.
    const MOST_DEPTH: i64 = 32;

    /// The most forms a header names.
    const MOST_FORMS: i64 = 6;

    /// How deep an evaluation goes before it stops.
    const EVALUATED_DEPTH: i64 = 100;

    /// The value of a `Plural-Forms` field, `nplurals=N; plural=EXPR;`.
    ///
    /// # Errors
    ///
    /// An `Unreadable`, with the error and its place, where it cannot be
    /// read.
    #[php(sensitive(value))]
    pub fn parse(value: &str) -> Result<Self, PhpException> {
        lunarlight_messageformat::PluralForms::parse(value)
            .map(Self)
            .map_err(Unreadable::forms)
    }

    /// The `Plural-Forms` of a PO header, the `msgstr` of the entry with an
    /// empty `msgid`, and nothing where it has none.
    ///
    /// # Errors
    ///
    /// An `Unreadable`, with the error and its place in the header, where
    /// the field cannot be read or is there twice.
    #[php(sensitive(header))]
    pub fn from_header(header: &str) -> Result<Option<Self>, PhpException> {
        lunarlight_messageformat::PluralForms::from_header(header)
            .map(|found| found.map(Self))
            .map_err(Unreadable::forms)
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
    pub fn evaluate(&self, count: &str) -> Result<String, PhpException> {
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
    pub fn form(&self, count: &str) -> Result<usize, PhpException> {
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
    pub fn categories(&self, locale: &str) -> Result<Zval, PhpException> {
        let mapping = self.0.categories(&super::locale(locale)?);
        let forms: Vec<Vec<&str>> = mapping
            .forms()
            .iter()
            .map(|form| Category::names(form))
            .collect();
        let named: Vec<Option<&str>> = (0..forms.len())
            .map(|form| mapping.category(form).map(Category::name))
            .collect();
        let mut findings = ZendHashTable::new();
        for found in mapping.findings() {
            findings.push(finding(found)?)?;
        }
        let mut answer = ZendHashTable::new();
        answer.insert("forms", forms)?;
        answer.insert("names", named)?;
        answer.insert("findings", findings)?;
        answer.insert("agrees", mapping.agrees())?;
        answer.into_zval(false).map_err(PhpException::from)
    }

    /// The field as it is written back: `nplurals=N; plural=EXPR;`, with
    /// the parentheses C needs and no others.
    pub fn __to_string(&self) -> String {
        self.0.to_string()
    }
}
