//! gettext's `Plural-Forms`: the C expression of a PO file's header, read,
//! evaluated and held against CLDR's categories.
//!
//! A count and the value of an expression are 64-bit unsigned numbers, which
//! a PHP integer does not hold, so both cross as decimal text.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use lunarlight_bridge::Failure;
use lunarlight_bridge::messageformat as bridge;

use super::unreadable;
use crate::bridged;
use crate::entries::runtime_exception;
use crate::explanation::Explanation;
use crate::failure::refused;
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
    kind: &'static str,
    explanation: Explanation,
}

#[php_impl]
impl Unevaluable {
    /// The name the refusal has in every language: `division_by_zero` or
    /// `too_deep`.
    #[php(getter)]
    pub fn get_reason(&self) -> &'static str {
        self.kind
    }

    /// The same name, which every refusal answers as its kind.
    pub fn kind(&self) -> &'static str {
        self.kind
    }
}

/// The refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the engine explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for Unevaluable {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        self.explanation.under(code)
    }
}

/// The kind of a count that is none, which is refused as a `ValueError` in
/// the words every language refuses it in.
const NOT_A_COUNT: &str = "not_a_count";

/// The `ValueError` of a count that is none, and the `Unevaluable` of an
/// expression that has no value for one.
fn unevaluable(failure: &Failure) -> PhpException {
    if failure.kind == NOT_A_COUNT {
        return refused(failure);
    }
    let fields = Unevaluable {
        kind: failure.kind,
        explanation: Explanation::of(failure),
    };
    Made {
        said: failure.said.as_deref().cloned(),
        ..Made::new(fields, failure.message.clone())
    }
    .thrown()
}

/// What a `Plural-Forms` field says: how many forms a language has, and
/// which of them a count takes.
#[php_class]
#[php(name = "Lunarlight\\MessageFormat\\PluralForms")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct PluralForms(bridge::PluralForms);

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
        bridge::PluralForms::parse(value)
            .map(Self)
            .map_err(|failure| unreadable(&failure))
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
        bridge::PluralForms::from_header(header)
            .map(|found| found.map(Self))
            .map_err(|failure| unreadable(&failure))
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
            .evaluate(count)
            .map_err(|failure| unevaluable(&failure))
    }

    /// The form gettext takes for `count`, in decimal: the value of the
    /// expression, or the first form where it has none or the value is not
    /// below `nplurals`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `count` is no count.
    pub fn form(&self, count: &str) -> Result<usize, PhpException> {
        self.0.form(count).map_err(|failure| refused(&failure))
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
        bridged::answer(
            &self
                .0
                .categories(locale)
                .map_err(|failure| refused(&failure))?,
        )
    }

    /// The field as it is written back: `nplurals=N; plural=EXPR;`, with
    /// the parentheses C needs and no others.
    pub fn __to_string(&self) -> String {
        self.0.written()
    }
}
