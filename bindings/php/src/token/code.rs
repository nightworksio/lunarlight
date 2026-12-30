//! `Lunarlight\Token\Codes`: a few digits a person types from a mail, `Code`,
//! and what the application keeps of them, `KeptCode`.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;

use super::{TokenError, of_digits};
use crate::crypto::{SharedKey, drawing_or};
use crate::number::whole;
use crate::secret::Secret;
use crate::thrown::never_made;

/// A code, which lets whoever types it in. It leaves through `expose()`
/// alone, into the mail it is sent in.
#[php_class]
#[php(name = "Lunarlight\\Token\\Code")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Code(pub(super) lunarlight_token::Code);

#[php_impl]
impl Code {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The code's digits, to write into the mail it is sent in.
    pub fn expose(&self) -> String {
        self.0.expose().to_owned()
    }
}

/// What an application keeps of a code: an HMAC of it, its purpose and its
/// subject, `hmac-sha256:` and 64 lowercase hex digits. It opens nothing
/// without the key, so it is written as it is.
#[php_class]
#[php(name = "Lunarlight\\Token\\KeptCode")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct KeptCode(lunarlight_token::KeptCode);

#[php_impl]
impl KeptCode {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The kept code `written` names, as it is written when it is a string.
    ///
    /// # Errors
    ///
    /// A `TokenError` where it is not `hmac-sha256:` and 64 lowercase hex
    /// digits.
    pub fn read(written: &str) -> Result<Self, PhpException> {
        let kept = lunarlight_token::KeptCode::read(written);
        kept.map(Self).map_err(TokenError::thrown)
    }

    /// Whether `other` keeps the same code.
    pub fn equals(&self, other: &KeptCode) -> bool {
        self.0 == other.0
    }

    /// `hmac-sha256:` and its hex digits.
    pub fn __to_string(&self) -> String {
        self.0.to_string()
    }
}

/// A code that was minted, with what the application keeps of it.
#[php_class]
#[php(name = "Lunarlight\\Token\\MintedCode")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct MintedCode(lunarlight_token::MintedCode);

#[php_impl]
impl MintedCode {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The code, which goes to its holder and is kept by no one else.
    pub fn code(&self) -> Code {
        Code(self.0.code().clone())
    }

    /// What the application keeps in its place.
    #[php(getter)]
    pub fn get_kept(&self) -> KeptCode {
        KeptCode(*self.0.kept())
    }
}

/// The codes an application mints and checks under one key, which signs no
/// tokens too. The caller keeps a code for minutes, takes it out as it is
/// held, and counts the tries per purpose and subject, as nothing here keeps
/// a store.
#[php_class]
#[php(name = "Lunarlight\\Token\\Codes")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Codes(lunarlight_token::Codes);

#[php_impl]
impl Codes {
    /// The digits of a code unless the caller asks for more, and the fewest it
    /// has.
    const DIGITS: i64 = 6;

    /// The most digits a code has.
    const MOST_DIGITS: i64 = 10;

    /// Codes of `Codes::DIGITS` digits, kept under `key`.
    ///
    /// # Errors
    ///
    /// A `TokenError` where `key` is shorter than `Keys::FEWEST_KEY_BYTES`.
    #[php(sensitive(key))]
    pub fn __construct(key: &SharedKey) -> Result<Self, PhpException> {
        let codes = lunarlight_token::Codes::new(key.0.clone());
        codes.map(Self).map_err(TokenError::thrown)
    }

    /// The same codes, of `digits` digits.
    ///
    /// # Errors
    ///
    /// A `TokenError` where `digits` is fewer than `Codes::DIGITS` or more than
    /// `Codes::MOST_DIGITS`.
    pub fn digits(&self, digits: i64) -> Result<Self, PhpException> {
        of_digits(&self.0, digits).map(Self)
    }

    /// How many digits a code has.
    #[php(getter)]
    pub fn get_length(&self) -> i64 {
        whole(self.0.length())
    }

    /// A code for `purpose` and `subject`, its digits drawn from `random`, a
    /// `Random\Randomizer`, or from `random_bytes()` where it is left out.
    ///
    /// # Errors
    ///
    /// A `TokenError` where the purpose or the subject is outside its bounds or
    /// there were no bytes to draw, and a `TypeError` for a randomizer of
    /// another type.
    pub fn mint(
        &self,
        purpose: &str,
        subject: &str,
        random: Option<&Zval>,
    ) -> Result<MintedCode, PhpException> {
        let minted = drawing_or(
            random,
            |drawn| self.0.mint(drawn, purpose, subject),
            TokenError::after,
        );
        minted.map(MintedCode)
    }

    /// What is kept of `code`, for `purpose` and `subject`.
    ///
    /// # Errors
    ///
    /// A `TokenError` where the purpose or the subject is outside its bounds,
    /// or `code` is not as many ASCII digits as these codes have, and a
    /// `ValueError` where it is not UTF-8.
    #[php(sensitive(code))]
    pub fn kept(
        &self,
        purpose: &str,
        subject: &str,
        code: &Secret,
    ) -> Result<KeptCode, PhpException> {
        let code = code.text()?;
        let kept = self.0.kept(purpose, subject, code.expose());
        kept.map(KeptCode).map_err(TokenError::thrown)
    }

    /// Whether `presented` is the code `kept` keeps for `purpose` and
    /// `subject`. What is no code holds nothing, and is no error: it is what a
    /// person typed.
    ///
    /// # Errors
    ///
    /// A `TokenError` where the purpose or the subject is outside its bounds,
    /// and a `ValueError` where `presented` is not UTF-8.
    #[php(sensitive(presented))]
    pub fn holds(
        &self,
        kept: &KeptCode,
        purpose: &str,
        subject: &str,
        presented: &Secret,
    ) -> Result<bool, PhpException> {
        let presented = presented.text()?;
        let holds = self.0.holds(&kept.0, purpose, subject, presented.expose());
        holds.map_err(TokenError::thrown)
    }
}
