//! `Lunarlight\JsonLd\Stop`, where reading a page stopped before its end.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use super::page::Repaired;
use crate::number::whole;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem, explained};
use crate::thrown::made_by_factories;

/// Where reading a page stopped before its end, and why: a page of more
/// bytes than the limits read, elements nested deeper than they read, or a
/// tag the page ends in. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\JsonLd\\Stop")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Clone)]
pub struct Stop {
    stop: lunarlight_jsonld::Stop,
    at: usize,
}

/// A stop at the start of an empty page, which PHP never makes of a final
/// class of an extension with no constructor.
impl Default for Stop {
    fn default() -> Self {
        Self {
            stop: lunarlight_jsonld::Stop::new(lunarlight_jsonld::StopKind::Syntax, "", 0),
            at: 0,
        }
    }
}

#[php_impl]
impl Stop {
    /// Where it stopped, in bytes of the page: the start of the tag too
    /// deep, or of the tag the page ends in, or, for a page too large, the
    /// first byte past the limit.
    #[php(getter)]
    pub fn get_at(&self) -> i64 {
        whole(self.at)
    }

    /// The line of the page `$at` is on, counted from 1.
    #[php(getter)]
    pub fn get_page_line(&self) -> i64 {
        whole(self.stop.line())
    }

    /// The limit the page passed, in bytes for `too_large` and in elements
    /// within one another for `too_deep`.
    #[php(getter)]
    pub fn get_limit(&self) -> Option<i64> {
        self.stop.reason().limit().map(whole)
    }

    /// Why, in `snake_case`, the same in every language: `too_large`,
    /// `too_deep` or `syntax`.
    pub fn kind(&self) -> &'static str {
        self.stop.kind()
    }
}

impl Stop {
    /// The crate's `stop`, its place told in the bytes of the page
    /// `repaired` reads.
    pub(super) fn of(stop: lunarlight_jsonld::Stop, repaired: &Repaired) -> Self {
        Self {
            stop,
            at: repaired.fetched(stop.at()),
        }
    }

    /// The stop of `html`, the bytes a page was fetched as, for having more
    /// than `most` of them: at the first byte past the limit, on the line
    /// of the bytes before it.
    pub(super) fn too_large(html: &[u8], most: usize) -> Self {
        let kind = lunarlight_jsonld::StopKind::TooLarge { limit: most };
        let stop = lunarlight_jsonld::Stop::in_bytes(kind, html, most);
        Self {
            stop,
            at: stop.at(),
        }
    }
}

/// A stop turns into the problem its reader sees, under the code the
/// caller gives it, as the crate explains it, with its line as the detail.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for Stop {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        Ok(explained(&self.stop, code))
    }
}
