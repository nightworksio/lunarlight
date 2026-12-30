//! Why a header of Trace Context is not read, and what a collector did not
//! take: `TraceparentError`, `TraceStateError` and `ExportError`, each made
//! by the extension alone, in the engine's words, which never name the
//! collector's address.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::zend::ce;
use lunarlight_said::Says as _;

use crate::number;
#[cfg(feature = "problem")]
use crate::problem::made::explained_if_made;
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
    /// The crate's refusal, which none is where PHP made the exception with
    /// no constructor, which PHP never does of a final class of an
    /// extension.
    refusal: Option<lunarlight_trace::TraceparentError>,
}

#[php_impl]
impl TraceparentError {
    /// The name of the refusal in every language: `malformed`,
    /// `forbidden_version`, `trailing`, `zero_trace_id` or
    /// `zero_parent_id`.
    #[php(getter)]
    pub fn get_reason(&self) -> &'static str {
        self.refusal
            .map_or_else(Default::default, lunarlight_trace::TraceparentError::kind)
    }

    /// The same name, which every refusal answers as its kind.
    pub fn kind(&self) -> &'static str {
        self.get_reason()
    }
}

impl TraceparentError {
    /// The crate's `refusal`, in its words, to be thrown.
    pub(super) fn thrown(refusal: lunarlight_trace::TraceparentError) -> PhpException {
        let refused = Self {
            refusal: Some(refusal),
        };
        Made::of(refused, &refusal).thrown()
    }
}

/// The refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the engine explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for TraceparentError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        explained_if_made(self.refusal.as_ref(), code)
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
    /// The crate's refusal, which none is where PHP made the exception with
    /// no constructor.
    refusal: Option<lunarlight_trace::TraceStateError>,
}

#[php_impl]
impl TraceStateError {
    /// The name of the refusal in every language: `member`, `key`, `value`,
    /// `repeated` or `too_many`.
    #[php(getter)]
    pub fn get_reason(&self) -> &'static str {
        self.refusal
            .map_or_else(Default::default, lunarlight_trace::TraceStateError::kind)
    }

    /// The same name, which every refusal answers as its kind.
    pub fn kind(&self) -> &'static str {
        self.get_reason()
    }
}

impl TraceStateError {
    /// The crate's `refusal`, in its words, to be thrown.
    pub(super) fn thrown(refusal: lunarlight_trace::TraceStateError) -> PhpException {
        let refused = Self {
            refusal: Some(refusal),
        };
        Made::of(refused, &refusal).thrown()
    }
}

/// The refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the engine explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for TraceStateError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        explained_if_made(self.refusal.as_ref(), code)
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
    /// The crate's refusal, which none is where PHP made the exception with
    /// no constructor.
    refusal: Option<lunarlight_trace::ExportError>,
}

#[php_impl]
impl ExportError {
    /// The name of the refusal in every language: `unanswered`, `refused`
    /// or `failed`.
    #[php(getter)]
    pub fn get_reason(&self) -> &'static str {
        self.refusal
            .as_ref()
            .map_or_else(Default::default, lunarlight_trace::ExportError::kind)
    }

    /// The same name, which every refusal answers as its kind.
    pub fn kind(&self) -> &'static str {
        self.get_reason()
    }

    /// How many records were lost.
    #[php(getter)]
    pub fn get_records(&self) -> i64 {
        let records = self
            .refusal
            .as_ref()
            .map(lunarlight_trace::ExportError::records);
        number::whole(records.unwrap_or_default())
    }

    /// Whether the next request may fare better.
    #[php(getter)]
    pub fn get_may_pass(&self) -> bool {
        self.refusal
            .as_ref()
            .is_some_and(lunarlight_trace::ExportError::may_pass)
    }

    /// The status the collector answered with, or nothing where it did not
    /// answer: HTTP's, or gRPC's where it was sent over gRPC.
    #[php(getter)]
    pub fn get_status(&self) -> Option<i64> {
        match self.refusal.as_ref()? {
            lunarlight_trace::ExportError::Refused { status, .. } => Some(i64::from(*status)),
            lunarlight_trace::ExportError::Failed { status, .. } => Some(i64::from(*status)),
            _ => None,
        }
    }
}

impl ExportError {
    /// The crate's `refusal`, in its words, to be thrown.
    pub(super) fn thrown(refusal: lunarlight_trace::ExportError) -> PhpException {
        let message = refusal.to_string();
        let said = refusal.said().into_owned();
        let refused = Self {
            refusal: Some(refusal),
        };
        Made {
            said: Some(said),
            ..Made::new(refused, message)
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
        explained_if_made(self.refusal.as_ref(), code)
    }
}
