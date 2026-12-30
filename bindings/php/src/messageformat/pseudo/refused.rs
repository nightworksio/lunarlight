//! `PseudoRefused`, what a message written as a pseudo-localised one is
//! refused with where its options, its length or a range to keep are out
//! of their place, and what every other failure of the writing throws.

use ext_php_rs::exception::PhpException;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_messageformat::PseudoError;
use lunarlight_said::Says as _;

use super::super::Unreadable;
use crate::entries::invalid_argument_exception;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem, explained};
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
pub struct PseudoRefused {
    error: PseudoError,
}

/// A share out of its bounds, which PHP never makes of a final class of an
/// extension with no constructor.
impl Default for PseudoRefused {
    fn default() -> Self {
        Self {
            error: PseudoError::ShareOutOfBounds,
        }
    }
}

#[php_impl]
impl PseudoRefused {
    /// The name the refusal has in every language: `share_out_of_bounds`,
    /// `bracket_too_long`, `bracket_character`, `pseudo_too_long` or
    /// `keep_out_of_place`.
    #[php(getter)]
    pub fn get_reason(&self) -> &'static str {
        self.error.kind()
    }

    /// The same name, which every refusal answers as its kind.
    pub fn kind(&self) -> &'static str {
        self.error.kind()
    }
}

/// The refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for PseudoRefused {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        Ok(explained(&self.error, code))
    }
}

/// The `PseudoRefused` of `error`, or the `Unreadable` of a message that
/// cannot be read, to be thrown.
pub(super) fn thrown(error: PseudoError) -> PhpException {
    if let PseudoError::Unreadable(_) = error {
        return Unreadable::pseudo(error);
    }
    let message = error.to_string();
    let said = error.said().into_owned();
    Made {
        said: Some(said),
        ..Made::new(PseudoRefused { error }, message)
    }
    .thrown()
}
