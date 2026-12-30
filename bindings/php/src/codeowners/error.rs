//! `Lunarlight\Codeowners\CodeownersError` and its `Reason`.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_codeowners::Error;

use crate::entries::runtime_exception;
use crate::number::whole;
#[cfg(feature = "problem")]
use crate::problem::made::explained_if_made;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem};
use crate::refused::refused;
use crate::thrown::thrown_by_factories;

/// Why a file is refused whole, or a path's owners are not looked for, by
/// the name each has in every language. An object PHP makes with no
/// constructor holds the first, which PHP never makes of a final class of
/// an extension.
#[php_enum]
#[php(name = "Lunarlight\\Codeowners\\Reason")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reason {
    /// The file is longer than is read.
    #[default]
    #[php(value = "too_long")]
    TooLong,
    /// The file has more lines than are read.
    #[php(value = "too_many_lines")]
    TooManyLines,
    /// A Forgejo file's expressions compile to more than is held together.
    #[php(value = "compiled")]
    Compiled,
    /// The path is longer than is matched.
    #[php(value = "path_too_long")]
    PathTooLong,
}

/// Why a file is refused whole, or a path's owners are not looked for: the
/// reason, how much there was and the limit it passed. It holds nothing of
/// the file or of the path.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Codeowners\\CodeownersError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct CodeownersError {
    reason: Reason,
    /// None where PHP made it with no constructor, which it never does of a
    /// final class of an extension.
    refusal: Option<Error>,
}

#[php_impl]
impl CodeownersError {
    /// What is wrong.
    #[php(getter)]
    pub fn get_reason(&self) -> Reason {
        self.reason
    }

    /// How much there was, in bytes or lines: for each reason but
    /// `Reason::Compiled`, whose expressions are not counted past their
    /// limit.
    #[php(getter)]
    pub fn get_found(&self) -> Option<i64> {
        match self.refusal? {
            Error::TooLong { bytes: found, .. }
            | Error::TooManyLines { lines: found, .. }
            | Error::PathTooLong { bytes: found, .. } => Some(whole(found)),
            _ => None,
        }
    }

    /// The limit passed, in bytes or lines.
    #[php(getter)]
    pub fn get_most(&self) -> Option<i64> {
        Some(whole(self.refusal?.most()))
    }

    /// What is wrong.
    pub fn reason(&self) -> Reason {
        self.reason
    }

    /// What is wrong, in `snake_case`: the name of the reason, the same in
    /// every language.
    pub fn kind(&self) -> &'static str {
        self.reason.into()
    }
}

impl CodeownersError {
    /// The crate's refusal, to be thrown, as `refused` makes it.
    pub(super) fn thrown(error: &Error) -> PhpException {
        refused(error, |reason| Self {
            reason,
            refusal: Some(*error),
        })
    }
}

/// A refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for CodeownersError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        explained_if_made(self.refusal.as_ref(), code)
    }
}
