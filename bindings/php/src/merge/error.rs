//! `Lunarlight\Merge\MergeError` and its `Reason`.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_merge::{Error, Kind};

use super::Version;
use crate::entries::runtime_exception;
use crate::number::whole;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem, explained};
use crate::refused::refused;
use crate::thrown::thrown_by_factories;

/// Why three texts were not merged, by the name each has in every
/// language. An object PHP makes with no constructor holds the first,
/// which PHP never makes of a final class of an extension.
#[php_enum]
#[php(name = "Lunarlight\\Merge\\Reason")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reason {
    /// A text has more lines than are merged.
    #[default]
    #[php(value = "too_many_lines")]
    TooManyLines,
    /// A side differs from the base by more lines than are merged.
    #[php(value = "too_many_edits")]
    TooManyEdits,
}

/// Why three texts were not merged: the reason, the text it is about, and
/// the limit passed. It holds nothing of a text. Where the build carries
/// `problem`, it explains itself as the problem its reader sees.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Merge\\MergeError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
pub struct MergeError {
    reason: Reason,
    refusal: Error,
}

/// A base of too many lines, which PHP never makes of a final class of an
/// extension with no constructor.
impl Default for MergeError {
    fn default() -> Self {
        Self {
            reason: Reason::default(),
            refusal: Error::new(
                Kind::TooManyLines { most: 0 },
                lunarlight_merge::Version::Base,
            ),
        }
    }
}

#[php_impl]
impl MergeError {
    /// What is wrong.
    #[php(getter)]
    pub fn get_reason(&self) -> Reason {
        self.reason
    }

    /// The text it is about: the one with too many lines, or the side that
    /// differs from the base by too many.
    #[php(getter)]
    pub fn get_version(&self) -> Version {
        Version::of(self.refusal.version())
    }

    /// The limit passed, in lines.
    #[php(getter)]
    pub fn get_most(&self) -> i64 {
        whole(self.refusal.reason().most())
    }

    /// What is wrong, in `snake_case`: the name of the reason, the same in
    /// every language.
    pub fn kind(&self) -> &'static str {
        self.reason.into()
    }
}

impl MergeError {
    /// The crate's refusal, to be thrown, as `refused` makes it.
    pub(crate) fn thrown(error: &Error) -> PhpException {
        refused(error, |reason| Self {
            reason,
            refusal: *error,
        })
    }
}

/// A refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the crate explains it, with what it says as the
/// detail.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for MergeError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        Ok(explained(&self.refusal, code))
    }
}
