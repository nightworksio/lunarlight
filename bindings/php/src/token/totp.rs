//! `Lunarlight\Token\Totp`: the codes an authenticator app shows (RFC 6238).

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;

use super::{At, Code, TokenError, of_digits};
use crate::crypto::drawing_or;
use crate::number::whole;
use crate::secret::Secret;
use crate::time::{given, told};

/// A secret shared with an authenticator app, and the digits of its codes.
/// The secret leaves through `base32()` and `uri()` alone, where the
/// application shows it once.
#[php_class]
#[php(name = "Lunarlight\\Token\\Totp")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Totp(lunarlight_token::Totp);

#[php_impl]
impl Totp {
    /// The seconds of a step, after which the code changes.
    const STEP: i64 = 30;

    /// The steps either side of the one it is whose code also holds.
    const WINDOW: i64 = 1;

    /// The digits of a code unless the caller asks for more.
    const DIGITS: i64 = 6;

    /// The most digits a code has.
    const MOST_DIGITS: i64 = 8;

    /// The bytes of a secret `draw()` makes.
    const SECRET_BYTES: i64 = 20;

    /// The last step a code is worked out at or taken after.
    const MOST_STEP: i64 = 9_007_199_254_740_991;

    /// The codes of `secret`, of `Totp::DIGITS` digits.
    ///
    /// # Errors
    ///
    /// A `TokenError` where `secret` is fewer than 16 or more than 64 bytes.
    #[php(sensitive(secret))]
    pub fn __construct(secret: &Secret) -> Result<Self, PhpException> {
        let totp = lunarlight_token::Totp::new(secret.0.clone());
        totp.map(Self).map_err(TokenError::thrown)
    }

    /// A new secret of `Totp::SECRET_BYTES` bytes, drawn from `random`, a
    /// `Random\Randomizer`, or from `random_bytes()` where it is left out.
    ///
    /// # Errors
    ///
    /// A `TokenError` where there were no bytes to draw, and a `TypeError` for
    /// a randomizer of another type.
    pub fn draw(random: Option<&Zval>) -> Result<Self, PhpException> {
        let totp = drawing_or(random, lunarlight_token::Totp::draw, TokenError::after);
        totp.map(Self)
    }

    /// The secret `text` writes in base32, in either case and with spaces, as
    /// an app's setup shows it or a person types it.
    ///
    /// # Errors
    ///
    /// A `TokenError` where it is no base32 of 16 to 64 bytes.
    #[php(sensitive(text))]
    pub fn from_base32(text: &str) -> Result<Self, PhpException> {
        let totp = lunarlight_token::Totp::from_base32(text);
        totp.map(Self).map_err(TokenError::thrown)
    }

    /// The step `at`, a `DateTimeInterface`, falls in, or nothing before 1970.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `at` is no date.
    pub fn step_of(at: &Zval) -> Result<Option<i64>, PhpException> {
        let step = lunarlight_token::Totp::step_of(given(at)?);
        Ok(step.map(whole))
    }

    /// The same secret, its codes of `digits` digits.
    ///
    /// # Errors
    ///
    /// A `TokenError` where `digits` is fewer than `Totp::DIGITS` or more than
    /// `Totp::MOST_DIGITS`.
    pub fn digits(&self, digits: i64) -> Result<Self, PhpException> {
        of_digits(&self.0, digits).map(Self)
    }

    /// How many digits a code has.
    #[php(getter)]
    pub fn get_length(&self) -> i64 {
        whole(self.0.length())
    }

    /// The secret in base32, for a person to type where their app reads no
    /// `uri()`.
    pub fn base32(&self) -> Secret {
        Secret::of_text(&self.0.base32())
    }

    /// The `otpauth://` address an authenticator app reads the secret from,
    /// most often as a QR code: the application's name `issuer`, and `account`,
    /// what its holder knows it by. It holds the secret, so it is never sent
    /// to another service to be drawn.
    ///
    /// # Errors
    ///
    /// A `TokenError` where either is empty, longer than
    /// `Mint::MOST_SUBJECT_BYTES`, or holds a `:`.
    pub fn uri(&self, issuer: &str, account: &str) -> Result<Secret, PhpException> {
        let uri = self.0.uri(issuer, account).map_err(TokenError::thrown)?;
        Ok(Secret::of_text(&uri))
    }

    /// The code of `step`.
    ///
    /// # Errors
    ///
    /// A `TokenError` where `step` is below zero or past `Totp::MOST_STEP`.
    pub fn code(&self, step: i64) -> Result<Code, PhpException> {
        let code = self.0.code(stepped(step));
        code.map(Code).map_err(TokenError::thrown)
    }

    /// The step `presented` holds at, at the time `clock` tells, or nothing
    /// where it holds at none. `after` is the last step the application took
    /// for this secret, so a code is taken once.
    ///
    /// # Errors
    ///
    /// A `TokenError` where `after` is below zero or past `Totp::MOST_STEP`,
    /// a `TypeError` for a clock of another type, and a `ValueError` where
    /// `presented` is not UTF-8.
    #[php(sensitive(presented))]
    pub fn check(
        &self,
        presented: &Secret,
        after: Option<i64>,
        clock: Option<&Zval>,
    ) -> Result<Option<i64>, PhpException> {
        let (presented, clock) = (presented.text()?, At(told(clock)?));
        let step = self.0.check(&clock, presented.expose(), after.map(stepped));
        step.map(|step| step.map(whole)).map_err(TokenError::thrown)
    }
}

/// A step PHP handed over as the crate counts one. One below zero is past the
/// last there is, which the crate refuses as it refuses any it does not
/// count.
fn stepped(step: i64) -> u64 {
    step.try_into().unwrap_or(u64::MAX)
}
