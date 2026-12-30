//! `PseudoRefused`, what a message written as a pseudo-localised one is
//! refused with where its options, its length or a range to keep are out
//! of their place, and what every other failure of the writing throws.

use ext_php_rs::exception::PhpException;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_bridge::Failure;

use super::super::unreadable;
use crate::entries::invalid_argument_exception;
use crate::explanation::Explanation;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem};
use crate::thrown::{Made, thrown_by_factories};

/// Options past their bounds, a message that would be written too long, or
/// a range to keep out of its place.
/// Its message says why. Only the extension makes one.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\MessageFormat\\PseudoRefused")]
#[php(extends(ce = invalid_argument_exception, stub = "\\InvalidArgumentException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct PseudoRefused {
    kind: &'static str,
    explanation: Explanation,
}

#[php_impl]
impl PseudoRefused {
    /// The name the refusal has in every language: `share_out_of_bounds`,
    /// `bracket_too_long`, `bracket_character`, `pseudo_too_long` or
    /// `keep_out_of_place`.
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
impl Explain for PseudoRefused {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        self.explanation.under(code)
    }
}

/// The `PseudoRefused` of a failure of one of its kinds, and for every
/// other what a message that is parsed throws: the `Unreadable` of a
/// message that cannot be read, or the `ValueError` of a syntax or a
/// preset there is not.
pub(super) fn thrown(failure: &Failure) -> PhpException {
    let kind = failure.kind;
    if matches!(
        kind,
        "share_out_of_bounds"
            | "bracket_too_long"
            | "bracket_character"
            | "pseudo_too_long"
            | "keep_out_of_place"
    ) {
        let explanation = Explanation::of(failure);
        let fields = PseudoRefused { kind, explanation };
        return Made {
            said: failure.said.as_deref().cloned(),
            ..Made::new(fields, failure.message.clone())
        }
        .thrown();
    }
    unreadable(failure)
}
