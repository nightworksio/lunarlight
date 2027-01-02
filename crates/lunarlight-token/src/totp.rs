//! TOTP (RFC 6238): the six digits an authenticator app shows, worked out
//! from a secret the app and the application share and the time.
//!
//! The application draws the secret once, shows it to the person as
//! base32 text or a QR code of it, and keeps it. From then on the app and
//! the application each work out the code of the current 30-second step
//! as the HMAC-SHA-1 of the step's number under the secret, truncated to
//! a few decimal digits (RFC 4226), and a code typed in holds where it is
//! the one of a step near now.
//!
//! A code carries no count and no record of its use, as nothing here keeps
//! a store: [`Totp::check`] answers the step a code holds at, and the
//! caller keeps the last step it accepted for the person and hands it back
//! as `after`, so a code is taken once, and counts the wrong tries.

use std::fmt;

use jiff::Timestamp;
use lunarlight_clock::Clock;
use lunarlight_crypto::{Hash as Digested, SharedKey, hmac};
use lunarlight_encoding::percent::{Kept, encode};
use lunarlight_rand::Random;
use lunarlight_secret::Secret;

use crate::code::Code;
use crate::error::{Error, Kind};
use crate::format::MOST_SUBJECT_BYTES;

/// The seconds of a step: a code changes every half minute, which is what
/// every authenticator app counts in.
pub const TOTP_STEP: u64 = 30;

/// The steps either side of now whose code also holds: a clock a little
/// off, or a code typed as it changed, still holds, and a code holds for
/// at most a minute and a half.
pub const TOTP_WINDOW: u64 = 1;

/// The digits of a code unless the caller asks for more: what every
/// authenticator app shows.
pub const TOTP_DIGITS: usize = 6;

/// The most digits a TOTP code has: RFC 6238 prints its codes in eight.
pub const MOST_TOTP_DIGITS: usize = 8;

/// The bytes of a drawn secret: 160 bits, as RFC 4226 recommends, the
/// length of an HMAC-SHA-1 key's digest.
pub const TOTP_SECRET_BYTES: usize = 20;

/// The fewest bytes of a secret: RFC 4226 asks for 128 bits at least.
pub const TOTP_FEWEST_SECRET_BYTES: usize = 16;

/// The most bytes of a secret: an HMAC-SHA-1 key's block, past which a key
/// is only hashed first.
pub const MOST_TOTP_SECRET_BYTES: usize = 64;

/// The last step a code is worked out at or taken after: 2^53 − 1, the
/// largest whole number every language holds exactly, so a step one twin
/// writes is the step another reads. It is some 8.6 billion years past
/// 1970.
pub const MOST_TOTP_STEP: u64 = (1 << 53) - 1;

/// The base32 alphabet of RFC 4648.
const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/// A secret shared with an authenticator app, and the digits of its codes.
///
/// The secret never prints, and leaves only through
/// [`base32`](Totp::base32) and [`uri`](Totp::uri), where the application
/// shows it once.
#[derive(Clone)]
pub struct Totp {
    secret: SharedKey,
    digits: usize,
}

impl Totp {
    /// The codes of `secret`, of [`TOTP_DIGITS`] digits.
    ///
    /// # Errors
    ///
    /// [`Kind::BadSecret`] where `secret` is fewer than
    /// [`TOTP_FEWEST_SECRET_BYTES`] or more than [`MOST_TOTP_SECRET_BYTES`]
    /// bytes.
    pub fn new(secret: Secret<Vec<u8>>) -> Result<Self, Error> {
        let length = secret.expose().len();
        if !(TOTP_FEWEST_SECRET_BYTES..=MOST_TOTP_SECRET_BYTES).contains(&length) {
            return Err(Error::new(Kind::BadSecret));
        }
        let secret = SharedKey::new(secret).map_err(|_| Error::new(Kind::BadSecret))?;
        Ok(Self {
            secret,
            digits: TOTP_DIGITS,
        })
    }

    /// A new secret of [`TOTP_SECRET_BYTES`] bytes drawn from `random`.
    ///
    /// # Errors
    ///
    /// [`Kind::Unrandom`] where `random` had no bytes to give.
    pub fn draw<R: Random + ?Sized>(random: &R) -> Result<Self, Error> {
        let mut bytes = vec![0; TOTP_SECRET_BYTES];
        random.fill(&mut bytes).map_err(Error::random)?;
        Self::new(Secret::new(bytes))
    }

    /// The secret `text` writes in base32 (RFC 4648), as an app's setup
    /// shows it or a person types it: letters in either case, spaces
    /// anywhere, and `=` only at its end.
    ///
    /// # Errors
    ///
    /// [`Kind::BadSecret`] where it is not base32, its last character
    /// carries bits past the last byte, or it is not a secret of
    /// [`TOTP_FEWEST_SECRET_BYTES`] to [`MOST_TOTP_SECRET_BYTES`] bytes.
    pub fn from_base32(text: &str) -> Result<Self, Error> {
        let bytes = unbase32(text).ok_or(Error::new(Kind::BadSecret))?;
        Self::new(Secret::new(bytes))
    }

    /// The same secret, its codes of `digits` digits.
    ///
    /// # Errors
    ///
    /// [`Kind::BadDigits`] where `digits` is fewer than [`TOTP_DIGITS`] or
    /// more than [`MOST_TOTP_DIGITS`].
    pub fn digits(self, digits: usize) -> Result<Self, Error> {
        if !(TOTP_DIGITS..=MOST_TOTP_DIGITS).contains(&digits) {
            return Err(Error::new(Kind::BadDigits));
        }
        Ok(Self { digits, ..self })
    }

    /// How many digits a code has.
    #[must_use]
    pub const fn length(&self) -> usize {
        self.digits
    }

    /// The secret in base32, upper case and without padding: what the
    /// application shows once, for a person to type where their app reads
    /// no [`uri`](Self::uri).
    #[must_use]
    pub fn base32(&self) -> Secret<String> {
        Secret::new(base32(self.secret.secret().expose()))
    }

    /// The address an authenticator app reads the secret from, most often as
    /// a QR code of it: `otpauth://totp/`, the `issuer` and the `account`
    /// with a `:` between them, and the secret, the issuer again, the
    /// algorithm, the digits and the seconds of a step as its query.
    ///
    /// The issuer is the application's name and the account what its holder
    /// knows it by, such as an address: an app lists the code under both,
    /// so a person with two accounts tells them apart. Each is written with
    /// every byte but the unreserved ones of RFC 3986 escaped, a space as
    /// `%20`, since many an app reads a `+` as itself.
    ///
    /// No standard defines the address: it is the form the first apps read,
    /// which every other reads. The issuer stands in it twice, since older
    /// apps read it before the account alone, and the parameters that have a
    /// default are written, so no app has to know one. It holds the secret,
    /// so it is a [`Secret`], shown once and never sent to another service
    /// to be drawn.
    ///
    /// # Errors
    ///
    /// [`Kind::BadLabel`] where the issuer or the account is empty, is
    /// longer than [`MOST_SUBJECT_BYTES`], or holds a `:`, which would end
    /// the issuer for the app that reads it.
    pub fn uri(&self, issuer: &str, account: &str) -> Result<Secret<String>, Error> {
        let [issuer, account] = [labelled(issuer)?, labelled(account)?];
        let (secret, digits) = (self.base32(), self.digits);
        let secret = secret.expose();
        Ok(Secret::new(format!(
            "otpauth://totp/{issuer}:{account}?secret={secret}&issuer={issuer}\
             &algorithm=SHA1&digits={digits}&period={TOTP_STEP}"
        )))
    }

    /// The step `at` falls in: its whole seconds since 1970 divided by
    /// [`TOTP_STEP`], or none before 1970.
    #[must_use]
    pub fn step_of(at: Timestamp) -> Option<u64> {
        u64::try_from(at.as_second())
            .ok()
            .and_then(|seconds| seconds.checked_div(TOTP_STEP))
    }

    /// The code of `step`: the HMAC-SHA-1 of the step's eight big-endian
    /// bytes under the secret, truncated as RFC 4226 says, written in
    /// decimal with its leading zeros.
    ///
    /// # Errors
    ///
    /// [`Kind::BadStep`] where `step` is past [`MOST_TOTP_STEP`].
    pub fn code(&self, step: u64) -> Result<Code, Error> {
        Ok(Code::of(self.worked_out(stepped(step)?)))
    }

    /// The step a presented code holds at, against the clock: the latest of
    /// the step now and the [`TOTP_WINDOW`] either side whose code it is,
    /// past `after`.
    ///
    /// `after` is the last step the caller accepted for this secret, so a
    /// code is taken once: one at or before it holds nothing, though it is
    /// the code shown. Each code of the window is compared whatever its
    /// first difference, so the time taken says nothing of how close a
    /// guess came. A presented code that is not as many ASCII digits as
    /// the codes have holds nothing, and is no error: it is what a person
    /// typed. The caller counts the wrong tries and stops taking codes
    /// after a few.
    ///
    /// # Errors
    ///
    /// [`Kind::BadStep`] where `after` is past [`MOST_TOTP_STEP`]: a step
    /// taken that no twin writes is the caller's mistake, refused rather
    /// than read as a step, so no code is taken twice by a step written
    /// two ways.
    pub fn check<C: Clock + ?Sized>(
        &self,
        clock: &C,
        presented: &str,
        after: Option<u64>,
    ) -> Result<Option<u64>, Error> {
        if let Some(after) = after {
            stepped(after)?;
        }
        Ok(self.held(clock, presented, after))
    }

    /// The step a presented code holds at, as [`check`](Totp::check) says.
    fn held<C: Clock + ?Sized>(
        &self,
        clock: &C,
        presented: &str,
        after: Option<u64>,
    ) -> Option<u64> {
        let now = Self::step_of(clock.now())?;
        let first = now.saturating_sub(TOTP_WINDOW);
        let last = now.saturating_add(TOTP_WINDOW);
        let mut held = None;
        for step in first..=last {
            let code = self.worked_out(step);
            // A code is as many ASCII digits as the codes have, and `same`
            // compares the lengths too, so what is not one is never the same.
            let same = lunarlight_secret::same(code.as_bytes(), presented.as_bytes());
            if same && after.is_none_or(|after| step > after) {
                held = Some(step);
            }
        }
        held
    }

    /// The digits of `step`'s code.
    fn worked_out(&self, step: u64) -> String {
        let tag = hmac(&self.secret, Digested::Sha1, &step.to_be_bytes());
        // The low four bits of the last byte say where the four bytes read
        // start, so they are at most 15 and the four at most the 19th.
        let offset = tag.last().map_or(0, |last| usize::from(last & 0x0f));
        let mut four = [0; 4];
        if let Some(read) = tag.get(offset..offset.saturating_add(4)) {
            four.copy_from_slice(read);
        }
        let number = u32::from_be_bytes(four) & 0x7fff_ffff;
        let codes = u32::try_from(self.digits)
            .ok()
            .and_then(|digits| 10_u32.checked_pow(digits))
            .unwrap_or(1_000_000);
        let code = number.checked_rem(codes).unwrap_or_default();
        format!("{code:0width$}", width = self.digits)
    }
}

/// `step`, where it is at most [`MOST_TOTP_STEP`].
fn stepped(step: u64) -> Result<u64, Error> {
    if step > MOST_TOTP_STEP {
        return Err(Error::new(Kind::BadStep));
    }
    Ok(step)
}

/// `name`, an issuer or an account, as an `otpauth://` address holds it.
fn labelled(name: &str) -> Result<String, Error> {
    if name.is_empty() || name.len() > MOST_SUBJECT_BYTES || name.contains(':') {
        return Err(Error::new(Kind::BadLabel));
    }
    Ok(encode(name.as_bytes(), Kept::UNRESERVED))
}

/// How many digits, never the secret.
impl fmt::Debug for Totp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Totp")
            .field("digits", &self.digits)
            .finish_non_exhaustive()
    }
}

/// `bytes` in base32, upper case and without padding.
fn base32(bytes: &[u8]) -> String {
    let mut written = String::new();
    let mut buffer: u16 = 0;
    let mut bits: u32 = 0;
    for byte in bytes {
        // The shift leaves the low bits zero, so the byte is added into them.
        buffer = buffer.wrapping_shl(8).saturating_add(u16::from(*byte));
        bits = bits.saturating_add(8);
        while bits >= 5 {
            bits = bits.saturating_sub(5);
            written.push(letter(buffer.wrapping_shr(bits)));
        }
        // Only the bits not yet written are kept.
        buffer &= mask(bits);
    }
    if bits > 0 {
        written.push(letter(buffer.wrapping_shl(5_u32.saturating_sub(bits))));
    }
    written
}

/// The low `bits` bits of a `u16`, set: at most seven are ever kept.
const fn mask(bits: u32) -> u16 {
    1_u16.wrapping_shl(bits).wrapping_sub(1)
}

/// The letter of the low five bits of `value`.
fn letter(value: u16) -> char {
    ALPHABET
        .get(usize::from(value & 0x1f))
        .map_or('A', |letter| char::from(*letter))
}

/// The bytes `text` writes in base32, or none where it is no base32 of
/// whole bytes.
fn unbase32(text: &str) -> Option<Vec<u8>> {
    let letters: Vec<u8> = text.bytes().filter(|byte| *byte != b' ').collect();
    let end = letters
        .iter()
        .rposition(|byte| *byte != b'=')
        .map_or(0, |last| last.saturating_add(1));
    let (letters, _) = letters.split_at(end);
    let mut bytes = Vec::new();
    let mut buffer: u16 = 0;
    let mut bits: u32 = 0;
    for byte in letters {
        let upper = byte.to_ascii_uppercase();
        let value = ALPHABET.iter().position(|letter| *letter == upper)?;
        // The shift leaves the low bits zero, so the letter is added into them.
        buffer = buffer
            .wrapping_shl(5)
            .saturating_add(u16::try_from(value).ok()?);
        bits = bits.saturating_add(5);
        if bits >= 8 {
            bits = bits.saturating_sub(8);
            bytes.push(u8::try_from(buffer.wrapping_shr(bits) & 0xff).ok()?);
            buffer &= mask(bits);
        }
    }
    // A last letter of whole bytes carries at most four bits past them,
    // and each of them zero: any other text has more than one spelling.
    (bits < 5 && buffer == 0).then_some(bytes)
}

#[cfg(test)]
mod tests;
