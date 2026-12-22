//! One-time codes: a few digits a person types from a mail, kept as a
//! keyed hash of what they are for, whose they are and the digits.
//!
//! A code is short, so anyone who reads the store could try every code
//! there is against a plain hash of it in a moment. It is kept as an
//! HMAC under the application's key instead, of the purpose, the subject
//! and the digits, so a copy of the store without the key opens nothing,
//! and a code kept for one person or one purpose holds for no other.
//!
//! A code of six digits is guessed once in a million tries. It carries no
//! time and no count, as nothing here keeps a store: the caller keeps the
//! kept code minutes, takes it out at its first hold, and counts the tries
//! per purpose and subject across every code it mints for them, as the
//! crate's documentation says.

use std::fmt;

use lunarlight_crypto::{DIGEST_LENGTH, Hash as Digested, SharedKey, hmac, hmac_holds};
use lunarlight_encoding::{decode_hex_lower_into, encode_hex};
use lunarlight_rand::Random;
use lunarlight_secret::Secret;

use crate::error::{Error, Kind};
use crate::format::{MOST_SUBJECT_BYTES, name};
use crate::keys::strong;

/// What a code's HMAC is made over before its purpose: a tag made with the
/// same key for a token, or for another protocol, does not pass for a
/// code's.
pub const CODE_LABEL: &[u8] = b"lunarlight-token-code\n";

/// The digits of a code unless the caller asks for more: one in a million
/// is guessed, which a caller that ends a code after a few tries holds far
/// below what anyone can try.
pub const DIGITS: usize = 6;

/// The fewest digits a code has.
pub const FEWEST_DIGITS: usize = 6;

/// The most digits a code has: ten digits are read off a mail and typed,
/// and every one of them is drawn from eight random bytes.
pub const MOST_DIGITS: usize = 10;

/// How a kept code is written before its hex digits.
pub const KEPT_PREFIX: &str = "hmac-sha256:";

/// The random bytes drawn for each try at a code: a 64-bit number, of
/// which the codes are the remainders.
pub const DRAWN_BYTES: usize = 8;

/// How many draws a code is tried from before none is made. A draw is put
/// back only where it falls in the last, partial run of the remainders:
/// 3 709 551 616 of the 2^64 draws for ten digits, about one in 2^32.2,
/// and fewer for fewer digits (one in 2^34.6 for nine, 2^40.8 for seven or
/// eight, 2^44.9 for six). Four such in a row come by chance about once in
/// 2^128, so a source that gives them repeats itself.
pub const MOST_DRAWS: usize = 4;

/// The codes an application mints and checks under one key.
///
/// The key is the one secret of a code: whoever holds it can work out the
/// kept form of every code, so it is a shared key of
/// [`FEWEST_KEY_BYTES`](crate::FEWEST_KEY_BYTES) or more, as a token's is,
/// and not one that signs tokens too.
#[derive(Clone)]
pub struct Codes {
    key: SharedKey,
    digits: usize,
}

impl Codes {
    /// Codes of [`DIGITS`] digits, kept under `key`.
    ///
    /// # Errors
    ///
    /// [`Kind::WeakKey`] where `key` is shorter than
    /// [`FEWEST_KEY_BYTES`](crate::FEWEST_KEY_BYTES).
    pub fn new(key: SharedKey) -> Result<Self, Error> {
        Ok(Self {
            key: strong(key)?,
            digits: DIGITS,
        })
    }

    /// The same codes, of `digits` digits.
    ///
    /// # Errors
    ///
    /// [`Kind::BadDigits`] where `digits` is fewer than [`FEWEST_DIGITS`] or
    /// more than [`MOST_DIGITS`].
    pub fn digits(self, digits: usize) -> Result<Self, Error> {
        if !(FEWEST_DIGITS..=MOST_DIGITS).contains(&digits) {
            return Err(Error::new(Kind::BadDigits));
        }
        Ok(Self { digits, ..self })
    }

    /// How many digits a code has.
    #[must_use]
    pub const fn length(&self) -> usize {
        self.digits
    }

    /// A code for `purpose` and `subject`, its digits drawn from `random`,
    /// and what the application keeps of it.
    ///
    /// Each draw is [`DRAWN_BYTES`] bytes, read as a big-endian number, and
    /// the code is its remainder by ten to the power of the digits, written
    /// with its leading zeros. A draw that falls in the last run of the
    /// remainders, which is shorter than the others, is put back and drawn
    /// again, so every code is as likely as every other.
    ///
    /// # Errors
    ///
    /// [`Kind::BadPurpose`], [`Kind::BadSubject`] and [`Kind::Crypto`] as
    /// [`kept`](Codes::kept) says, and [`Kind::Unrandom`] where `random` had
    /// no bytes to give, or gave [`MOST_DRAWS`] that were put back.
    pub fn mint<R: Random + ?Sized>(
        &self,
        random: &R,
        purpose: &str,
        subject: &str,
    ) -> Result<MintedCode, Error> {
        asked(purpose, subject)?;
        let code = Code(Secret::new(self.drawn(random)?));
        let kept = self.kept(purpose, subject, code.expose())?;
        Ok(MintedCode { code, kept })
    }

    /// What is kept of `code`, for `purpose` and `subject`: the HMAC-SHA-256
    /// under the key of [`CODE_LABEL`], the purpose, a line feed, the code,
    /// a line feed and the subject's UTF-8. The purpose holds no line feed
    /// and the code is digits, so no two of them are written alike.
    ///
    /// # Errors
    ///
    /// [`Kind::BadPurpose`] where `purpose` is not 1 to
    /// [`MOST_NAME_BYTES`](crate::MOST_NAME_BYTES) of the ASCII letters,
    /// digits, `-` and `_`, [`Kind::BadSubject`] where `subject` is empty or
    /// longer than [`MOST_SUBJECT_BYTES`], [`Kind::BadCode`] where
    /// `code` is not as many ASCII digits as these codes have, and
    /// [`Kind::Crypto`] where the HMAC came back of another length than a
    /// SHA-256 digest: no tag is made up in its place.
    pub fn kept(&self, purpose: &str, subject: &str, code: &str) -> Result<KeptCode, Error> {
        asked(purpose, subject)?;
        if !self.fits(code) {
            return Err(Error::new(Kind::BadCode));
        }
        let tag = hmac(
            &self.key,
            Digested::Sha256,
            &message(purpose, subject, code),
        );
        <[u8; DIGEST_LENGTH]>::try_from(tag.as_slice())
            .map(KeptCode)
            .map_err(|_| Error::new(Kind::Crypto))
    }

    /// Whether `presented` is the code `kept` keeps for `purpose` and
    /// `subject`.
    ///
    /// The tag is checked by the HMAC itself, whatever its first
    /// difference, so the time taken says nothing of how close a guess
    /// came, and a fault in working it out holds nothing. A presented code
    /// that is not as many ASCII digits as these codes have holds nothing,
    /// and is not an error: it is what a person typed. Each try counts
    /// against the purpose and subject, whichever code it was made at, and
    /// the caller ends the code after a few; a code that holds is taken out
    /// of the store as it is held, so it holds once.
    ///
    /// # Errors
    ///
    /// [`Kind::BadPurpose`] and [`Kind::BadSubject`] as
    /// [`kept`](Codes::kept) says: the caller's own mistakes.
    pub fn holds(
        &self,
        kept: &KeptCode,
        purpose: &str,
        subject: &str,
        presented: &str,
    ) -> Result<bool, Error> {
        asked(purpose, subject)?;
        if !self.fits(presented) {
            return Ok(false);
        }
        let message = message(purpose, subject, presented);
        Ok(hmac_holds(&self.key, Digested::Sha256, &message, &kept.0))
    }

    /// Whether `code` is as many ASCII digits as these codes have.
    fn fits(&self, code: &str) -> bool {
        code.len() == self.digits && code.bytes().all(|byte| byte.is_ascii_digit())
    }

    /// The digits of a code, drawn from `random` as [`mint`](Codes::mint)
    /// says.
    fn drawn<R: Random + ?Sized>(&self, random: &R) -> Result<String, Error> {
        // Ten to the power of at most ten digits is within a `u64`.
        let codes = u32::try_from(self.digits)
            .ok()
            .and_then(|digits| 10_u64.checked_pow(digits))
            .ok_or(Error::new(Kind::BadDigits))?;
        // Every whole run of the remainders is below this, and none past
        // it: a draw at or past it is put back.
        let whole = u64::MAX.saturating_sub(u64::MAX.checked_rem(codes).unwrap_or_default());
        for _ in 0..MOST_DRAWS {
            let mut bytes = [0; DRAWN_BYTES];
            random.fill(&mut bytes).map_err(Error::random)?;
            let drawn = u64::from_be_bytes(bytes);
            bytes.fill(0);
            if let Some(code) = drawn.checked_rem(codes).filter(|_| drawn < whole) {
                return Ok(format!("{code:0width$}", width = self.digits));
            }
        }
        Err(Error::new(Kind::Unrandom))
    }
}

/// How many digits, never the key.
impl fmt::Debug for Codes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Codes")
            .field("digits", &self.digits)
            .finish_non_exhaustive()
    }
}

/// What the tag of `code` for `purpose` and `subject` is made over.
fn message(purpose: &str, subject: &str, code: &str) -> Vec<u8> {
    [
        CODE_LABEL,
        purpose.as_bytes(),
        b"\n",
        code.as_bytes(),
        b"\n",
        subject.as_bytes(),
    ]
    .concat()
}

/// `purpose` and `subject`, where a code is kept for them.
fn asked(purpose: &str, subject: &str) -> Result<(), Error> {
    if !name(purpose) {
        return Err(Error::new(Kind::BadPurpose));
    }
    if subject.is_empty() || subject.len() > MOST_SUBJECT_BYTES {
        return Err(Error::new(Kind::BadSubject));
    }
    Ok(())
}

/// A code, which lets whoever types it in for as long as the caller keeps
/// it.
///
/// It never prints, and leaves only through [`expose`](Code::expose), where
/// the caller writes it into the mail it is sent in.
#[derive(Clone, PartialEq, Eq)]
pub struct Code(Secret<String>);

impl Code {
    /// The code of `digits`, worked out here.
    pub(crate) fn of(digits: String) -> Self {
        Self(Secret::new(digits))
    }

    /// The code's digits, to write into the mail it is sent in.
    #[must_use]
    pub fn expose(&self) -> &str {
        self.0.expose()
    }
}

/// The redaction, never the code.
impl fmt::Debug for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Code").field(&self.0).finish()
    }
}

/// The redaction, never the code.
impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

/// What an application keeps of a code: the HMAC-SHA-256 of it, its
/// purpose and its subject, written [`KEPT_PREFIX`] and 64 lowercase hex
/// digits.
///
/// It prints as it is written: without the key it opens nothing. Two are
/// equal where their tags are, compared whatever their first difference.
#[derive(Clone, Copy, Eq)]
pub struct KeptCode([u8; DIGEST_LENGTH]);

impl KeptCode {
    /// The kept code `written` names, as [`Display`](fmt::Display) writes
    /// one.
    ///
    /// # Errors
    ///
    /// [`Kind::BadKept`] where it is not [`KEPT_PREFIX`] and 64 lowercase
    /// hex digits: one in capitals is refused, so a kept code has one
    /// spelling.
    pub fn read(written: &str) -> Result<Self, Error> {
        let mut tag = [0; DIGEST_LENGTH];
        written
            .strip_prefix(KEPT_PREFIX)
            .filter(|hex| hex.len() == 2 * DIGEST_LENGTH)
            .and_then(|hex| decode_hex_lower_into(hex, &mut tag))
            .ok_or(Error::new(Kind::BadKept))?;
        Ok(Self(tag))
    }
}

impl PartialEq for KeptCode {
    fn eq(&self, other: &Self) -> bool {
        lunarlight_secret::same(&self.0, &other.0)
    }
}

/// [`KEPT_PREFIX`] and its 64 lowercase hex digits, as it is kept.
impl fmt::Display for KeptCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(KEPT_PREFIX)?;
        f.write_str(&encode_hex(&self.0))
    }
}

/// As it is kept, in a tuple of its type's name.
impl fmt::Debug for KeptCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "KeptCode({self})")
    }
}

/// A code that was minted, with what the application keeps of it.
#[derive(Clone, PartialEq, Eq)]
pub struct MintedCode {
    code: Code,
    kept: KeptCode,
}

impl MintedCode {
    /// The code, which goes to its holder and is kept by no one else.
    #[must_use]
    pub const fn code(&self) -> &Code {
        &self.code
    }

    /// What the application keeps in its place.
    #[must_use]
    pub const fn kept(&self) -> &KeptCode {
        &self.kept
    }
}

/// What is kept, and the code's redaction.
impl fmt::Debug for MintedCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MintedCode")
            .field("code", &self.code)
            .field("kept", &self.kept)
            .finish()
    }
}

#[cfg(test)]
mod tests;
