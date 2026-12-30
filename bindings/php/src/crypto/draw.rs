//! `Lunarlight\Crypto\DrawError` and its `DrawReason`, why no private key
//! was drawn. It holds nothing of a key, as none was made, so it may be
//! printed.

use ext_php_rs::exception::PhpException;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use lunarlight_crypto_rustcrypto::DrawError as Undrawn;

use crate::entries::runtime_exception;
use crate::failure;
use crate::thrown::{Made, thrown_by_factories};

/// Why no key was drawn, by the name each has in every language. An object
/// PHP makes with no constructor holds the first, which PHP never makes of
/// a final class of an extension.
#[php_enum]
#[php(name = "Lunarlight\\Crypto\\DrawReason")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DrawReason {
    /// No key of the kind is drawn: a shared secret, an ML-DSA key, or an
    /// RSA key, which is drawn by its size alone.
    #[default]
    #[php(value = "unsupported")]
    Unsupported,
    /// The source gave no random bytes.
    #[php(value = "unavailable")]
    Unavailable,
    /// None of the four draws was a scalar of the curve: each was zero or
    /// not below its order, which a source of random bytes gives once in
    /// four billion draws at most.
    #[php(value = "out_of_range")]
    OutOfRange,
    /// An RSA key of a size that is not drawn: 2048, 3072, 4096 and 8192
    /// bits are.
    #[php(value = "unsupported_bits")]
    UnsupportedBits,
}

/// Why no key was drawn. Where the source of random bytes threw, what it
/// threw is the throwable before it.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Crypto\\DrawError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct DrawError {
    reason: DrawReason,
}

#[php_impl]
impl DrawError {
    /// Why no key was drawn.
    #[php(getter)]
    pub fn get_reason(&self) -> DrawReason {
        self.reason
    }

    /// Why no key was drawn.
    pub fn reason(&self) -> DrawReason {
        self.reason
    }

    /// Why, in `snake_case`: the name of the reason, the same in every
    /// language.
    pub fn kind(&self) -> &'static str {
        self.reason.into()
    }
}

impl DrawError {
    /// The crate's refusal, to be thrown, with `previous` before it: what the
    /// source of random bytes threw. One of a kind PHP has no case for yet is
    /// an `Error` that names it, which nothing PHP reaches makes.
    pub(crate) fn thrown(error: &Undrawn, previous: Option<Zval>) -> PhpException {
        let unknown = error.kind();
        let made = DrawReason::try_from(error.kind()).ok().map(|reason| Made {
            fields: Self { reason },
            message: error.to_string(),
            said: None,
            previous,
        });
        made.map(Made::thrown)
            .ok_or(unknown)
            .unwrap_or_else(failure::uncased)
    }
}
