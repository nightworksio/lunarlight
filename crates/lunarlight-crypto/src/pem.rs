//! The PEM armour keys and certificates travel in (RFC 7468): DER in
//! base64, between a `BEGIN` and an `END` line that name what it is.
//!
//! [`armour`] and [`unarmour`] write and read a block of anything public: a
//! certificate, a public key, a request for a certificate. A block whose
//! label names a private key is refused by both, as [`PemError::Private`]:
//! its DER would sit in a plain `String` or `Vec`, which prints what it
//! holds and is not zeroed when it is dropped. A private key is read and
//! written by [`PrivateKey`](crate::PrivateKey), which keeps it in a
//! [`Secret`] and its PEM in one too, and [`armour_private`] writes the
//! block of a PKCS#8 key of any kind from a `Secret` into another.
//!
//! A label is what RFC 7468 allows (section 3): printable ASCII, with a
//! single space or hyphen between two other characters, and nothing else.
//! The block is written in lines of 64 characters, and read as the one
//! block that is the whole of the text, with nothing around it but
//! whitespace. Reading takes time in proportion to the text, and what it
//! answers is shorter than the text.

use std::fmt;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use lunarlight_secret::Secret;
use zeroize::Zeroizing;

/// The label of a PKCS#8 private key's block.
pub(crate) const PRIVATE_KEY: &str = "PRIVATE KEY";
/// The label of a PKCS#1 RSA private key's block, which is how some
/// services hand out a key they made.
pub(crate) const RSA_PRIVATE_KEY: &str = "RSA PRIVATE KEY";
/// The label of a SEC1 elliptic curve private key's block (RFC 5915), which
/// is how `openssl ecparam -genkey` writes the key it makes.
pub(crate) const EC_PRIVATE_KEY: &str = "EC PRIVATE KEY";
/// The label of a `SubjectPublicKeyInfo`'s block.
pub(crate) const PUBLIC_KEY: &str = "PUBLIC KEY";
/// The label of a PKCS#1 RSA public key's block.
pub(crate) const RSA_PUBLIC_KEY: &str = "RSA PUBLIC KEY";

/// The DER bytes one line of a block holds: 64 characters of base64.
const LINE: usize = 48;

/// What opens and closes the line that begins a block.
const BEGIN: (&str, &str) = ("-----BEGIN ", "-----");
/// What opens and closes the line that ends a block.
const END: (&str, &str) = ("-----END ", "-----");

/// What every label that names a private key ends with: PKCS#8's, PKCS#1's
/// and SEC1's and an encrypted PKCS#8 key's, and the
/// `PGP PRIVATE KEY BLOCK` a secret key of PGP is armoured in (RFC 9580,
/// section 6.2).
const PRIVATE: [&str; 2] = ["PRIVATE KEY", "PRIVATE KEY BLOCK"];

/// Why a block is not written or not read.
///
/// It names what is wrong and never a part of the block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PemError {
    /// The text is not one PEM block with nothing but whitespace around it,
    /// or its body is not base64.
    Armour,
    /// The label is not one RFC 7468 allows.
    Label,
    /// The label names a private key, which `PrivateKey` reads and writes.
    Private,
}

impl PemError {
    /// The refusal's name, in `snake_case`: the same in every language,
    /// whatever the message is worded as.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Armour => "armour",
            Self::Label => "label",
            Self::Private => "private",
        }
    }
}

impl fmt::Display for PemError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Armour => "the text is not one PEM block with nothing around it",
            Self::Label => {
                "the label is not printable ASCII with single spaces or hyphens between words"
            }
            Self::Private => {
                "the block holds a private key, which is read and written as a PrivateKey"
            }
        })
    }
}

impl std::error::Error for PemError {}

/// One PEM block that was read: its label and the DER it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pem {
    label: String,
    der: Vec<u8>,
}

impl Pem {
    /// The label, as the `BEGIN` and `END` lines write it, such as
    /// `CERTIFICATE`.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// The DER the block holds.
    #[must_use]
    pub fn der(&self) -> &[u8] {
        &self.der
    }

    /// The DER, kept.
    #[must_use]
    pub fn into_der(self) -> Vec<u8> {
        self.der
    }
}

/// The PEM block of `der` labelled `label`, such as `CERTIFICATE` or
/// `PUBLIC KEY`, in lines of 64 characters, each line ending with `\n`.
///
/// # Errors
///
/// [`PemError::Label`] where the label is not one RFC 7468 allows, and
/// [`PemError::Private`] where it names a private key.
pub fn armour(label: &str, der: &[u8]) -> Result<String, PemError> {
    public(label)?;
    Ok(std::mem::take(&mut *armour_held(der, label)))
}

/// The `PRIVATE KEY` block of the PKCS#8 private key `der` (RFC 5958), in
/// lines of 64 characters, each line ending with `\n`: a secret named as
/// `der` is, which the caller exposes to write it out.
///
/// The DER is written as it is handed over, unread, so a key of any
/// algorithm has its block, one [`PrivateKey`](crate::PrivateKey) does not
/// read among them; a key it reads is written by
/// [`PrivateKey::to_pem`](crate::PrivateKey::to_pem) alike. The block is
/// built in a buffer of exactly its size, so it leaves no copy of the key
/// behind in memory that was given back as it grew.
#[must_use]
pub fn armour_private(der: &Secret<Vec<u8>>) -> Secret<String> {
    let mut block = armour_held(der.expose(), PRIVATE_KEY);
    let block = std::mem::take(&mut *block);
    match der.name() {
        Some(name) => Secret::named(name, block),
        None => Secret::new(block),
    }
}

/// The one PEM block that is the whole of `text`, with only whitespace
/// around it: its label and its DER.
///
/// Text before or after the block is refused, and so is a second block:
/// either would let a file hold another value than the one that is read.
/// A block with headers, which is how an encrypted key is written, is
/// refused for its colon. A private key's block is refused before its body
/// is decoded.
///
/// # Errors
///
/// [`PemError::Armour`] where `text` is not one block or its body is not
/// base64, [`PemError::Label`] where its label is not one RFC 7468 allows,
/// and [`PemError::Private`] where it names a private key.
pub fn unarmour(text: &str) -> Result<Pem, PemError> {
    let (label, inner) = split(text).ok_or(PemError::Armour)?;
    public(label)?;
    let der = decoded(inner).ok_or(PemError::Armour)?;
    Ok(Pem {
        label: label.to_owned(),
        der: der.to_vec(),
    })
}

/// Whether `label` is one RFC 7468 allows and names no private key.
fn public(label: &str) -> Result<(), PemError> {
    if !allowed(label) {
        return Err(PemError::Label);
    }
    if PRIVATE.iter().any(|end| label.ends_with(end)) {
        return Err(PemError::Private);
    }
    Ok(())
}

/// Whether `label` is what RFC 7468 allows (section 3): characters from
/// `!` to `~` other than `-`, with a single space or hyphen between two of
/// them. It may be empty.
fn allowed(label: &str) -> bool {
    let character = |byte: u8| (0x21..=0x7e).contains(&byte) && byte != b'-';
    let bytes = label.as_bytes();
    let mut joined = false;
    for (at, byte) in bytes.iter().enumerate() {
        if character(*byte) {
            joined = false;
            continue;
        }
        let between = matches!(byte, b' ' | b'-') && !joined && at > 0;
        if !between {
            return false;
        }
        joined = true;
    }
    !joined
}

/// The PEM block of `der` labelled `label`, in a buffer of exactly its
/// size, so a private key's block leaves no copy of itself behind in memory
/// that was given back as it grew.
pub(crate) fn armour_held(der: &[u8], label: &str) -> Zeroizing<String> {
    let line = |(open, close): (&str, &str)| {
        open.len()
            .saturating_add(label.len())
            .saturating_add(close.len())
            .saturating_add(1)
    };
    let body = der
        .len()
        .div_ceil(3)
        .saturating_mul(4)
        .saturating_add(der.len().div_ceil(LINE));
    let mut out = Zeroizing::new(String::with_capacity(
        line(BEGIN).saturating_add(body).saturating_add(line(END)),
    ));
    for (at, (open, close)) in [BEGIN, END].into_iter().enumerate() {
        out.push_str(open);
        out.push_str(label);
        out.push_str(close);
        out.push('\n');
        if at == 0 {
            for chunk in der.chunks(LINE) {
                STANDARD.encode_string(chunk, &mut out);
                out.push('\n');
            }
        }
    }
    out
}

/// The label and the DER of the one PEM block that is the whole of `text`,
/// with only whitespace around it.
///
/// The body is decoded four characters at a time into a buffer allocated
/// once, at its largest size, so no other copy of a private key is left on
/// the heap. Text before or after the block is refused, and so is a second
/// block: either would let a file hold another key than the one that is
/// read. A block with headers, which is how an encrypted key is written,
/// is refused for its colon.
pub(crate) fn unarmour_held(text: &str) -> Option<(&str, Zeroizing<Vec<u8>>)> {
    let (label, inner) = split(text)?;
    Some((label, decoded(inner)?))
}

/// The label and the body of the one block that is the whole of `text`,
/// with only whitespace around it, before the body is decoded.
fn split(text: &str) -> Option<(&str, &str)> {
    let text = text.trim();
    let rest = text.strip_prefix(BEGIN.0)?;
    let (label, rest) = rest.split_once(BEGIN.1)?;
    let rest = rest.strip_suffix(END.1)?;
    let (inner, ending) = rest.rsplit_once(END.0)?;
    if ending != label || inner.contains("-----") {
        return None;
    }
    Some((label, inner))
}

/// The bytes `inner` holds in base64, read across any whitespace and ending
/// at its padding.
fn decoded(inner: &str) -> Option<Zeroizing<Vec<u8>>> {
    let mut der = Zeroizing::new(Vec::with_capacity((inner.len() / 4).saturating_mul(3)));
    let mut quad = Zeroizing::new([0; 4]);
    let mut bytes = Zeroizing::new([0; 3]);
    let mut held = 0;
    let mut padded = false;
    for byte in inner.bytes().filter(|byte| !byte.is_ascii_whitespace()) {
        if padded {
            return None;
        }
        *quad.get_mut(held)? = byte;
        held = held.saturating_add(1);
        if held == quad.len() {
            let decoded = STANDARD
                .decode_slice(quad.as_slice(), bytes.as_mut_slice())
                .ok()?;
            der.extend_from_slice(bytes.get(..decoded)?);
            padded = decoded < bytes.len();
            held = 0;
        }
    }
    (held == 0).then_some(der)
}

#[cfg(test)]
mod tests;
