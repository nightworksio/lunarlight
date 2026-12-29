//! `Lunarlight\Token\…`: short signed tokens for a purpose, with an expiry,
//! tokens kept only as their hash, one-time codes, and the codes of an
//! authenticator app, over the crate.
//!
//! A token and a code let whoever holds them in, so each leaves through
//! `expose()` alone, a dump shows nothing of it, and every parameter that
//! takes one is a `SensitiveParameter`. A key is `Lunarlight\Crypto\`'s own
//! class, which holds it as a secret. What the application keeps, a `Hash`
//! or a `KeptCode`, opens nothing and is written as it is.
//!
//! A token is signed and checked with aws-lc, which answers at once. Its
//! random bytes are drawn from the `Random\Randomizer` the caller hands
//! over, or from PHP's own `random_bytes()`, and the time is told by the
//! clock it hands over, or by PHP's own.

mod code;
mod error;
mod hash;
mod keys;
mod mint;
mod read;
mod totp;

use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::exception::PhpException;
use jiff::Timestamp;

pub(crate) use code::{Code, Codes, KeptCode, MintedCode};
pub(crate) use error::{Reason, TokenError};
pub(crate) use hash::Hash;
pub(crate) use keys::{Keys, Signing};
pub(crate) use mint::{Mint, Minted, Token};
pub(crate) use read::{Claims, Expect, Spend};
pub(crate) use totp::Totp;

/// The clock the crate reads: the moment the caller's clock, or PHP's, told
/// just before the call. A PHP value is not `Sync`, so the crate cannot hold
/// the caller's clock, and it is asked once, here.
#[derive(Debug, Clone, Copy)]
struct At(Timestamp);

impl lunarlight_clock::Clock for At {
    fn now(&self) -> Timestamp {
        self.0
    }
}

/// The codes of the crate that have a number of digits: those an
/// application sends, and those of an authenticator app.
trait Digits: Clone {
    /// The same codes, of `digits` digits, or the crate's refusal of them.
    fn with_digits(self, digits: usize) -> Result<Self, lunarlight_token::Error>;
}

impl Digits for lunarlight_token::Codes {
    fn with_digits(self, digits: usize) -> Result<Self, lunarlight_token::Error> {
        self.digits(digits)
    }
}

impl Digits for lunarlight_token::Totp {
    fn with_digits(self, digits: usize) -> Result<Self, lunarlight_token::Error> {
        self.digits(digits)
    }
}

/// A copy of `codes`, of the `digits` digits PHP asked for.
///
/// # Errors
///
/// A `TokenError` where the crate refuses that many.
fn of_digits<T: Digits>(codes: &T, digits: i64) -> Result<T, PhpException> {
    // Fewer than none is none, which the crate refuses.
    let digits = usize::try_from(digits).unwrap_or_default();
    let codes = codes.clone().with_digits(digits);
    codes.map_err(TokenError::thrown)
}

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .enumeration::<Reason>()
        .class::<TokenError>()
        .class::<Hash>()
        .class::<Token>()
        .class::<Mint>()
        .class::<Minted>()
        .class::<Signing>()
        .class::<Expect>()
        .class::<Spend>()
        .class::<Claims>()
        .class::<Keys>()
        .class::<Code>()
        .class::<KeptCode>()
        .class::<MintedCode>()
        .class::<Codes>()
        .class::<Totp>()
}
