//! `Lunarlight\Merge\MergeError` and its `Reason`.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_merge::{Error, Kind};

use super::Version;
use crate::entries::runtime_exception;
use crate::failure;
use crate::number::whole;
use crate::thrown::{Made, made_by_factories};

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
/// the limit passed. It holds nothing of a text.
#[php_class]
#[php(name = "Lunarlight\\Merge\\MergeError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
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
    /// The crate's refusal, to be thrown. One of a kind PHP has no case for
    /// yet is an `Error` that names it, which no build of the extension's
    /// own crate makes: it is made before it is known to be needed, as a
    /// closure for it would be code no refusal runs.
    pub(crate) fn thrown(error: &Error) -> PhpException {
        let unknown = failure::uncased(error.kind());
        let made = Reason::try_from(error.kind()).ok().map(|reason| {
            let fields = Self {
                reason,
                refusal: *error,
            };
            Made::new(fields, error.to_string())
        });
        made.map_or(unknown, Made::thrown)
    }
}
