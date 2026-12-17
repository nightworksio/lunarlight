//! `Lunarlight\Json\Pointer`: a JSON Pointer (RFC 6901).

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use super::{Limits, PointerError};
use crate::thrown::made_by_factories;

/// A JSON Pointer (RFC 6901): the tokens on the way to a value, each a key
/// of an object or an index of an array, held as they read once their
/// escapes are undone. The empty pointer names the whole document. A key
/// may be a credential, so the tokens are read through methods.
#[php_class]
#[php(name = "Lunarlight\\Json\\Pointer")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Clone)]
pub struct Pointer(pub(super) lunarlight_json::Pointer);

/// The pointer to the whole document: what `root()` answers, and what the
/// object holds that PHP makes before it refuses `new`.
impl Default for Pointer {
    fn default() -> Self {
        Self::root()
    }
}

#[php_impl]
impl Pointer {
    /// The pointer to the whole document.
    pub fn root() -> Self {
        Self(lunarlight_json::Pointer::root())
    }

    /// `text` read as a pointer within `limits`, or the reader's own:
    /// empty, or each token after a `/`, a `~` written `~0` and a `/` within
    /// a token `~1`.
    ///
    /// # Errors
    ///
    /// A `PointerError` where it is longer or deeper than the limits take,
    /// does not start with `/`, or holds a `~` followed by neither `0` nor
    /// `1`.
    #[php(sensitive(text))]
    pub fn parse(text: &str, limits: Option<&Limits>) -> Result<Self, PhpException> {
        lunarlight_json::Pointer::parse_within(text, &Limits::or_own(limits))
            .map(Self)
            .map_err(PointerError::thrown)
    }

    /// The pointer one token deeper: `token` is a key or an index, as it
    /// reads.
    #[php(sensitive(token))]
    pub fn child(&self, token: &str) -> Self {
        Self(self.0.clone().child(token))
    }

    /// The tokens, from the outermost, as they read.
    pub fn tokens(&self) -> Vec<String> {
        self.0.tokens().map(str::to_owned).collect()
    }

    /// Whether it names the whole document.
    pub fn is_root(&self) -> bool {
        self.0.is_root()
    }

    /// The pointer as RFC 6901 writes it, each token escaped.
    pub fn __to_string(&self) -> String {
        self.0.to_string()
    }
}

impl Pointer {
    /// The crate's `pointer`, as PHP holds it.
    pub(super) const fn of(pointer: lunarlight_json::Pointer) -> Self {
        Self(pointer)
    }
}
