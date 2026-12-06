//! The DER that keys travel in, read and written.
//!
//! Only what the key structures need is read: one-byte tags, definite
//! lengths in their shortest form, and unsigned integers. A key reader asks
//! for each element in the order its structure has them, so nothing here
//! recurses, and a length is checked against the bytes that are left before
//! anything is taken: no input reads past its end, however it is written.

use zeroize::Zeroizing;

/// The DER tag of an `INTEGER`.
pub(crate) const INTEGER: u8 = 0x02;
/// The DER tag of a `BIT STRING`.
pub(crate) const BIT_STRING: u8 = 0x03;
/// The DER tag of an `OCTET STRING`.
pub(crate) const OCTET_STRING: u8 = 0x04;
/// The DER tag of a `NULL`.
pub(crate) const NULL: u8 = 0x05;
/// The DER tag of an `OBJECT IDENTIFIER`.
pub(crate) const OID: u8 = 0x06;
/// The DER tag of a `SEQUENCE`.
pub(crate) const SEQUENCE: u8 = 0x30;
/// The tag of `[0]` around a structure: the attributes of a PKCS#8 key, and
/// the parameters of an EC private key.
pub(crate) const CONTEXT_0: u8 = 0xa0;
/// The tag of `[1]` around a structure: the public key of an EC private key,
/// and the one some writers give a PKCS#8 key's.
pub(crate) const CONTEXT_1: u8 = 0xa1;
/// The tag of `[1]` in place of a `BIT STRING`: the public key of a PKCS#8
/// key as RFC 5958 writes it.
pub(crate) const IMPLICIT_1: u8 = 0x81;

/// The content of the object identifier `rsaEncryption`.
pub(crate) const RSA_ENCRYPTION: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01];
/// The content of the object identifier `id-ecPublicKey`.
pub(crate) const EC_PUBLIC_KEY: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01];
/// The content of the object identifier of the curve P-256, `prime256v1`.
pub(crate) const P256: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07];
/// The content of the object identifier of the curve P-384, `secp384r1`.
pub(crate) const P384: &[u8] = &[0x2b, 0x81, 0x04, 0x00, 0x22];
/// The content of the object identifier `id-Ed25519`.
pub(crate) const ED25519: &[u8] = &[0x2b, 0x65, 0x70];

/// The most bytes a long-form length is written in. Four say up to 4 GiB,
/// far beyond any key, and a longer one is refused before it is read.
const LENGTH_BYTES: usize = 4;

/// A cursor over DER, which hands out one element at a time.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Reader<'a> {
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    /// A reader at the start of `der`.
    pub(crate) const fn new(der: &'a [u8]) -> Self {
        Self { rest: der }
    }

    /// The tag of the next element, without reading it.
    pub(crate) fn peek(&self) -> Option<u8> {
        self.rest.first().copied()
    }

    /// The tag and the content of the next element.
    ///
    /// A tag whose number takes more than one byte, an indefinite length, and
    /// a length that is not in its shortest form are refused, as DER refuses
    /// them: each is a second spelling of the same key.
    pub(crate) fn any(&mut self) -> Option<(u8, &'a [u8])> {
        let (&tag, rest) = self.rest.split_first()?;
        if tag & 0x1f == 0x1f {
            return None;
        }
        let (&first, rest) = rest.split_first()?;
        let (length, rest) = if first < 0x80 {
            (usize::from(first), rest)
        } else {
            let count = usize::from(first & 0x7f);
            if count == 0 || count > LENGTH_BYTES {
                return None;
            }
            let (bytes, rest) = rest.split_at_checked(count)?;
            if bytes.first() == Some(&0) {
                return None;
            }
            let length = bytes
                .iter()
                .fold(0_usize, |length, byte| (length << 8) | usize::from(*byte));
            if length < 0x80 {
                return None;
            }
            (length, rest)
        };
        let (content, rest) = rest.split_at_checked(length)?;
        self.rest = rest;
        Some((tag, content))
    }

    /// The content of the next element, which must have the tag `tag`.
    pub(crate) fn element(&mut self, tag: u8) -> Option<&'a [u8]> {
        let mut ahead = *self;
        let (found, content) = ahead.any()?;
        (found == tag).then(|| {
            *self = ahead;
            content
        })
    }

    /// The content of the next element where it has the tag `tag`, and
    /// nothing where another element or none follows.
    ///
    /// An element of that tag that cannot be read is left where it is, so
    /// the structure it is in does not end where it must, and is refused
    /// there rather than taken for one without it.
    pub(crate) fn optional(&mut self, tag: u8) -> Option<&'a [u8]> {
        if self.peek() == Some(tag) {
            self.element(tag)
        } else {
            None
        }
    }

    /// The unsigned big-endian value of the next `INTEGER`, without the zero
    /// byte that keeps it positive. A negative integer, and one with more
    /// leading bytes than it needs, are refused.
    pub(crate) fn unsigned(&mut self) -> Option<&'a [u8]> {
        unsigned(self.element(INTEGER)?)
    }

    /// The small integer the next `INTEGER` holds: the version of a key's
    /// structure.
    pub(crate) fn version(&mut self) -> Option<u8> {
        match self.element(INTEGER)? {
            [version @ 0..=0x7f] => Some(*version),
            _ => None,
        }
    }

    /// Whether every byte has been read.
    pub(crate) const fn is_empty(&self) -> bool {
        self.rest.is_empty()
    }

    /// Nothing, where every byte has been read: the end of a structure that
    /// must not be followed by anything.
    pub(crate) const fn end(&self) -> Option<()> {
        if self.is_empty() { Some(()) } else { None }
    }
}

/// The content of the one element of tag `tag` that is the whole of `der`.
pub(crate) fn whole(der: &[u8], tag: u8) -> Option<&[u8]> {
    let mut reader = Reader::new(der);
    let content = reader.element(tag)?;
    reader.end()?;
    Some(content)
}

/// The unsigned big-endian value of an `INTEGER`'s content, without the zero
/// byte that keeps it positive.
fn unsigned(content: &[u8]) -> Option<&[u8]> {
    match content {
        [] => None,
        [first, ..] if *first >= 0x80 => None,
        [0, second, ..] if *second < 0x80 => None,
        [0, rest @ ..] => Some(rest),
        _ => Some(content),
    }
}

/// The content of a `BIT STRING` that has no unused bits, which is how a
/// key is written into one.
pub(crate) fn bits(content: &[u8]) -> Option<&[u8]> {
    match content {
        [0, rest @ ..] => Some(rest),
        _ => None,
    }
}

/// The bytes the header of an element of `length` bytes takes.
const fn header_length(length: usize) -> usize {
    let mut bytes = 0_usize;
    let mut left = length;
    while left > 0 {
        bytes = bytes.saturating_add(1);
        left >>= 8;
    }
    if length < 0x80 {
        2
    } else {
        2_usize.saturating_add(bytes)
    }
}

/// The tag and the length that open a DER element of `length` bytes of
/// content, in their shortest form.
pub(crate) fn header(tag: u8, length: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(header_length(length));
    out.push(tag);
    if length < 0x80 {
        out.extend(length.to_be_bytes().last());
    } else {
        let bytes = length.to_be_bytes();
        let start = bytes.iter().take_while(|byte| **byte == 0).count();
        let significant = bytes.get(start..).unwrap_or_default();
        out.extend(
            u8::try_from(significant.len())
                .ok()
                .map(|count| 0x80 | count),
        );
        out.extend_from_slice(significant);
    }
    out
}

/// One DER element of tag `tag` whose content is `parts` one after the
/// other, in a buffer of exactly its size.
///
/// The buffer never grows, so no copy of what it holds is left behind in
/// memory that was given back: a private key is written through here into a
/// buffer that is zeroed when it is dropped, and no other copy of it exists.
pub(crate) fn write(tag: u8, parts: &[&[u8]]) -> Zeroizing<Vec<u8>> {
    let length: usize = parts.iter().map(|part| part.len()).sum();
    let header = header(tag, length);
    let mut out = Zeroizing::new(Vec::with_capacity(header.len().saturating_add(length)));
    out.extend_from_slice(&header);
    for part in parts {
        out.extend_from_slice(part);
    }
    out
}

/// The unsigned big-endian `value` as one DER `INTEGER`: its leading zeros
/// taken off, and one put back where the first bit would make it negative.
pub(crate) fn integer(value: &[u8]) -> Zeroizing<Vec<u8>> {
    let start = value.iter().take_while(|byte| **byte == 0).count();
    let trimmed = value.get(start..).unwrap_or_default();
    match trimmed.first() {
        Some(first) if *first < 0x80 => write(INTEGER, &[trimmed]),
        _ => write(INTEGER, &[&[0], trimmed]),
    }
}

#[cfg(test)]
mod tests;
