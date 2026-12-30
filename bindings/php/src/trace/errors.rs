//! Why a header of Trace Context is not read, and what a collector did not
//! take: `TraceparentError`, `TraceStateError` and `ExportError`, each made
//! by the extension alone, in the engine's words, which never name the
//! collector's address.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::zend::ce;
use lunarlight_bridge::Failure;
use serde_json::Value;

use crate::explanation::{Explanation, kinded};
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem};
use crate::thrown::{Made, thrown_by_factories};

/// A `traceparent` that cannot be read.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Native\\Trace\\TraceparentError")]
#[php(extends(ce = ce::exception, stub = "\\Exception"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct TraceparentError {
    kind: &'static str,
    explanation: Explanation,
}

#[php_impl]
impl TraceparentError {
    /// The name of the refusal in every language: `malformed`,
    /// `forbidden_version`, `trailing`, `zero_trace_id` or
    /// `zero_parent_id`.
    #[php(getter)]
    pub fn get_reason(&self) -> &'static str {
        self.kind
    }

    /// The same name, which every refusal answers as its kind.
    pub fn kind(&self) -> &'static str {
        self.kind
    }
}

impl TraceparentError {
    /// The refusal the bridge answered, to be thrown.
    pub(super) fn thrown(failure: &Failure) -> PhpException {
        kinded(failure, |kind, explanation| Self { kind, explanation })
    }
}

/// The refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the engine explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for TraceparentError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        self.explanation.under(code)
    }
}

/// A `tracestate` that cannot be read.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Native\\Trace\\TraceStateError")]
#[php(extends(ce = ce::exception, stub = "\\Exception"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct TraceStateError {
    kind: &'static str,
    explanation: Explanation,
}

#[php_impl]
impl TraceStateError {
    /// The name of the refusal in every language: `member`, `key`, `value`,
    /// `repeated` or `too_many`.
    #[php(getter)]
    pub fn get_reason(&self) -> &'static str {
        self.kind
    }

    /// The same name, which every refusal answers as its kind.
    pub fn kind(&self) -> &'static str {
        self.kind
    }
}

impl TraceStateError {
    /// The refusal the bridge answered, to be thrown.
    pub(super) fn thrown(failure: &Failure) -> PhpException {
        kinded(failure, |kind, explanation| Self { kind, explanation })
    }
}

/// The refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the engine explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for TraceStateError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        self.explanation.under(code)
    }
}

/// Records a collector did not take. It never names the collector's
/// address.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Native\\Trace\\ExportError")]
#[php(extends(ce = ce::exception, stub = "\\Exception"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct ExportError {
    kind: &'static str,
    records: i64,
    may_pass: bool,
    status: Option<i64>,
    explanation: Explanation,
}

#[php_impl]
impl ExportError {
    /// The name of the refusal in every language: `unanswered`, `refused`
    /// or `failed`.
    #[php(getter)]
    pub fn get_reason(&self) -> &'static str {
        self.kind
    }

    /// The same name, which every refusal answers as its kind.
    pub fn kind(&self) -> &'static str {
        self.kind
    }

    /// How many records were lost.
    #[php(getter)]
    pub fn get_records(&self) -> i64 {
        self.records
    }

    /// Whether the next request may fare better.
    #[php(getter)]
    pub fn get_may_pass(&self) -> bool {
        self.may_pass
    }

    /// The status the collector answered with, or nothing where it did not
    /// answer.
    #[php(getter)]
    pub fn get_status(&self) -> Option<i64> {
        self.status
    }
}

impl ExportError {
    /// The refusal the bridge answered, to be thrown.
    pub(super) fn thrown(failure: &Failure) -> PhpException {
        let number = |name: &str| failure.detail.get(name).and_then(Value::as_i64);
        let passes = failure.detail.get("may_pass").and_then(Value::as_bool);
        let fields = Self {
            kind: failure.kind,
            records: number("records").unwrap_or_default(),
            may_pass: passes.unwrap_or_default(),
            status: number("status"),
            explanation: Explanation::of(failure),
        };
        Made {
            said: failure.said.as_deref().cloned(),
            ..Made::new(fields, failure.message.clone())
        }
        .thrown()
    }
}

/// The refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the engine explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for ExportError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        self.explanation.under(code)
    }
}
