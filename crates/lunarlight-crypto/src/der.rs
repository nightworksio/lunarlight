//! DER, the encoding keys and certificates travel in, read one element at a
//! time.
//!
//! A reader asks for each element in the order its structure has them, so
//! nothing here recurses: a structure inside another is read by a reader of
//! its own, over its content. Every length is checked against the bytes
//! that are left before anything is taken, so no input reads past its end,
//! however it is written.
//!
//! DER gives each value one spelling, and only that spelling is read: a tag
//! number in its shortest form, a definite length in its shortest form,
//! and an `INTEGER` with no byte it does not need. A second spelling of the
//! same value is refused rather than read, so that two readers that agree
//! on one encoding never disagree on what it holds. A tag number may take
//! more than one byte, as the fields of an Android key's attestation do,
//! up to [`MOST_TAG_NUMBER`].
//!
//! A reader answers `None` where the next element is not what is asked, and
//! takes nothing then: what an element that cannot be read means is the
//! caller's to say, as the error of the structure it reads.

use std::fmt;

use zeroize::Zeroizing;

/// The class of a tag: whose numbering its number is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Class {
    /// ASN.1's own types: `INTEGER`, `SEQUENCE` and the rest.
    Universal,
    /// A type an application defines.
    Application,
    /// A field of the structure it is in, by its number there: `[0]`.
    Context,
    /// A type an organisation defines.
    Private,
}

impl Class {
    /// The class the two high bits of a tag's first byte say.
    const fn of(first: u8) -> Self {
        match first >> 6 {
            0 => Self::Universal,
            1 => Self::Application,
            2 => Self::Context,
            _ => Self::Private,
        }
    }

    /// The two high bits of a tag's first byte that say the class.
    const fn bits(self) -> u8 {
        match self {
            Self::Universal => 0x00,
            Self::Application => 0x40,
            Self::Context => 0x80,
            Self::Private => 0xc0,
        }
    }

    /// The class's name, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Universal => "universal",
            Self::Application => "application",
            Self::Context => "context",
            Self::Private => "private",
        }
    }
}

/// The largest tag number that is read: 2^28 - 1, the most four bytes of
/// a tag's number hold. No structure numbers its fields past a few
/// thousand, and a longer number is refused before it is read.
pub const MOST_TAG_NUMBER: u32 = (1 << 28) - 1;

/// The most bytes a long-form length is written in. Four say up to 4 GiB,
/// far beyond any key or certificate, and a longer one is refused before it
/// is read.
const LENGTH_BYTES: usize = 4;

/// The tag of an element: its class, whether it is constructed of other
/// elements, and its number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Tag {
    class: Class,
    constructed: bool,
    number: u32,
}

impl Tag {
    /// A `BOOLEAN`.
    pub const BOOLEAN: Self = Self::universal(1, false);
    /// An `INTEGER`.
    pub const INTEGER: Self = Self::universal(2, false);
    /// A `BIT STRING`.
    pub const BIT_STRING: Self = Self::universal(3, false);
    /// An `OCTET STRING`.
    pub const OCTET_STRING: Self = Self::universal(4, false);
    /// A `NULL`.
    pub const NULL: Self = Self::universal(5, false);
    /// An `OBJECT IDENTIFIER`.
    pub const OID: Self = Self::universal(6, false);
    /// An `ENUMERATED`.
    pub const ENUMERATED: Self = Self::universal(10, false);
    /// A `UTF8String`.
    pub const UTF8_STRING: Self = Self::universal(12, false);
    /// A `SEQUENCE` or a `SEQUENCE OF`.
    pub const SEQUENCE: Self = Self::universal(16, true);
    /// A `SET` or a `SET OF`.
    pub const SET: Self = Self::universal(17, true);
    /// A `PrintableString`.
    pub const PRINTABLE_STRING: Self = Self::universal(19, false);
    /// An `IA5String`.
    pub const IA5_STRING: Self = Self::universal(22, false);
    /// A `UTCTime`.
    pub const UTC_TIME: Self = Self::universal(23, false);
    /// A `GeneralizedTime`.
    pub const GENERALIZED_TIME: Self = Self::universal(24, false);

    /// The tag of class `class` and number `number`, constructed of other
    /// elements where `constructed` says so.
    #[must_use]
    pub const fn new(class: Class, constructed: bool, number: u32) -> Self {
        Self {
            class,
            constructed,
            number,
        }
    }

    /// The tag a one-byte identifier is, such as `0x30` for a `SEQUENCE`
    /// or `0xa0` for `[0]` around another element: its class in the two
    /// high bits, whether it is constructed in the next, and its number in
    /// the five low ones, as the reader reads it.
    ///
    /// Nothing where the five low bits are all set: that byte opens a tag
    /// whose number, 31 or more, is written in the bytes after it, so it is
    /// no tag alone.
    #[must_use]
    pub fn from_byte(byte: u8) -> Option<Self> {
        let number = byte & 0x1f;
        (number != 0x1f).then(|| Self::new(Class::of(byte), byte & 0x20 != 0, u32::from(number)))
    }

    /// The universal tag of number `number`.
    const fn universal(number: u32, constructed: bool) -> Self {
        Self::new(Class::Universal, constructed, number)
    }

    /// The context tag `[number]` around another element, as an `EXPLICIT`
    /// field is written: constructed, with the element inside it.
    #[must_use]
    pub const fn explicit(number: u32) -> Self {
        Self::new(Class::Context, true, number)
    }

    /// The context tag `[number]` in place of a primitive element's own, as
    /// an `IMPLICIT` field of a primitive type is written.
    #[must_use]
    pub const fn implicit(number: u32) -> Self {
        Self::new(Class::Context, false, number)
    }

    /// The tag's class.
    #[must_use]
    pub const fn class(self) -> Class {
        self.class
    }

    /// Whether the element is constructed of other elements.
    #[must_use]
    pub const fn constructed(self) -> bool {
        self.constructed
    }

    /// The tag's number in its class.
    #[must_use]
    pub const fn number(self) -> u32 {
        self.number
    }

    /// The bytes the tag is written as, in its shortest form.
    ///
    /// The bits joined here are apart: the class's two high bits, the
    /// constructed bit and a number of five bits, or a group of seven and
    /// the bit that says more follow. Their sum is their union, and it is
    /// written as a sum so that each mutant of it changes the bytes; a `|`
    /// read as `^` would give the same bits, a mutant no test can see.
    fn identifier(self) -> Vec<u8> {
        let constructed = if self.constructed { 0x20 } else { 0 };
        let first = self.class.bits().saturating_add(constructed);
        match u8::try_from(self.number) {
            Ok(number) if number < 0x1f => vec![first.saturating_add(number)],
            _ => {
                let mut out = vec![first.saturating_add(0x1f)];
                let groups = (0..5_u32)
                    .rev()
                    .map(|group| (self.number >> group.saturating_mul(7)) & 0x7f)
                    .skip_while(|group| *group == 0);
                let groups: Vec<u32> = groups.collect();
                let last = groups.len().saturating_sub(1);
                for (at, group) in groups.into_iter().enumerate() {
                    let more = if at < last { 0x80 } else { 0 };
                    let group = u8::try_from(group).ok();
                    out.extend(group.map(|group| group.saturating_add(more)));
                }
                out
            }
        }
    }
}

/// One element that was read: its tag, its content, and the whole of its
/// encoding, tag and length too, which a signature over it covers.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Element<'a> {
    tag: Tag,
    content: &'a [u8],
    encoded: &'a [u8],
}

impl<'a> Element<'a> {
    /// The element's tag.
    #[must_use]
    pub const fn tag(&self) -> Tag {
        self.tag
    }

    /// The element's content, without its tag and its length.
    #[must_use]
    pub const fn content(&self) -> &'a [u8] {
        self.content
    }

    /// The element as it is written, tag and length and content.
    #[must_use]
    pub const fn encoded(&self) -> &'a [u8] {
        self.encoded
    }
}

/// Its tag and its lengths, and never its bytes: a private key in PKCS#8
/// or SEC1 is read through elements, and a `dbg!` in a reader would print
/// it.
impl fmt::Debug for Element<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Element")
            .field("tag", &self.tag)
            .field("content", &Bytes(self.content.len()))
            .field("encoded", &Bytes(self.encoded.len()))
            .finish()
    }
}

/// A cursor over DER, which hands out one element at a time.
#[derive(Clone, Copy)]
pub struct Reader<'a> {
    rest: &'a [u8],
}

/// How much is left to read, and never what: a private key is read through
/// a reader, as through an [`Element`].
impl fmt::Debug for Reader<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Reader")
            .field("rest", &Bytes(self.rest.len()))
            .finish()
    }
}

/// A count of bytes, as a `Debug` shows one in place of the bytes.
struct Bytes(usize);

impl fmt::Debug for Bytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let unit = if self.0 == 1 { "byte" } else { "bytes" };
        write!(f, "{} {unit}", self.0)
    }
}

impl<'a> Reader<'a> {
    /// A reader at the start of `der`.
    #[must_use]
    pub const fn new(der: &'a [u8]) -> Self {
        Self { rest: der }
    }

    /// The tag of the next element, without reading it, where it can be
    /// read.
    #[must_use]
    pub fn peek(&self) -> Option<Tag> {
        tag(self.rest).map(|(tag, _)| tag)
    }

    /// The next element, whatever its tag.
    ///
    /// A tag number in more bytes than it needs or past
    /// [`MOST_TAG_NUMBER`], an indefinite length, a length that is not in
    /// its shortest form or is longer than the bytes that are left, are each
    /// refused, and nothing is taken.
    pub fn any(&mut self) -> Option<Element<'a>> {
        let (tag, rest) = tag(self.rest)?;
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
            // Each byte is shifted past the one before, so the sum is the
            // bits of both, as in `Tag::identifier`.
            let length = bytes.iter().fold(0_usize, |length, byte| {
                (length << 8).saturating_add(usize::from(*byte))
            });
            if length < 0x80 {
                return None;
            }
            (length, rest)
        };
        let (content, after) = rest.split_at_checked(length)?;
        let used = self.rest.len().saturating_sub(after.len());
        let encoded = self.rest.get(..used)?;
        self.rest = after;
        Some(Element {
            tag,
            content,
            encoded,
        })
    }

    /// The content of the next element, which must have the tag `tag`.
    pub fn element(&mut self, tag: Tag) -> Option<&'a [u8]> {
        let mut ahead = *self;
        let found = ahead.any()?;
        (found.tag == tag).then(|| {
            *self = ahead;
            found.content
        })
    }

    /// The content of the next element where it has the tag `tag`, and
    /// nothing where another element or none follows.
    ///
    /// An element of that tag that cannot be read is left where it is, so
    /// the structure it is in does not end where it must, and is refused
    /// there rather than taken for one without it.
    pub fn optional(&mut self, tag: Tag) -> Option<&'a [u8]> {
        if self.peek() == Some(tag) {
            self.element(tag)
        } else {
            None
        }
    }

    /// The unsigned big-endian value of the next `INTEGER`, without the zero
    /// byte that keeps it positive. A negative integer, and one with more
    /// leading bytes than it needs, are refused.
    pub fn unsigned(&mut self) -> Option<&'a [u8]> {
        let mut ahead = *self;
        let value = unsigned(ahead.element(Tag::INTEGER)?)?;
        *self = ahead;
        Some(value)
    }

    /// The small integer the next `INTEGER` holds: the version of a key's
    /// structure.
    pub(crate) fn version(&mut self) -> Option<u8> {
        let mut ahead = *self;
        match ahead.element(Tag::INTEGER)? {
            [version @ 0..=0x7f] => {
                *self = ahead;
                Some(*version)
            }
            _ => None,
        }
    }

    /// The bytes that have not been read.
    #[must_use]
    pub const fn rest(&self) -> &'a [u8] {
        self.rest
    }

    /// Whether every byte has been read.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.rest.is_empty()
    }

    /// Nothing, where every byte has been read: the end of a structure that
    /// must not be followed by anything.
    #[must_use]
    pub const fn end(&self) -> Option<()> {
        if self.is_empty() { Some(()) } else { None }
    }
}

/// The tag `der` starts with, and the bytes after it, where it is written
/// in its shortest form.
fn tag(der: &[u8]) -> Option<(Tag, &[u8])> {
    let (&first, mut rest) = der.split_first()?;
    if let Some(tag) = Tag::from_byte(first) {
        return Some((tag, rest));
    }
    let class = Class::of(first);
    let constructed = first & 0x20 != 0;
    // A number in base 128, most significant group first, every byte but
    // the last with its high bit set. A first group of zero is a byte it
    // does not need, and a number below 31 is written in the first byte.
    let mut number = 0_u32;
    for read in 1..=4_u8 {
        let (&byte, after) = rest.split_first()?;
        if read == 1 && byte == 0x80 {
            return None;
        }
        // A group shifted past the next, so the sum is the bits of both.
        number = (number << 7).saturating_add(u32::from(byte & 0x7f));
        rest = after;
        if byte & 0x80 == 0 {
            return (number >= 0x1f).then_some((Tag::new(class, constructed, number), rest));
        }
    }
    None
}

/// The content of the one element of tag `tag` that is the whole of `der`.
#[must_use]
pub fn whole(der: &[u8], tag: Tag) -> Option<&[u8]> {
    let mut reader = Reader::new(der);
    let content = reader.element(tag)?;
    reader.end()?;
    Some(content)
}

/// The unsigned big-endian value of an `INTEGER`'s content, without the zero
/// byte that keeps it positive. A negative integer, and one with more
/// leading bytes than it needs, are refused.
#[must_use]
pub fn unsigned(content: &[u8]) -> Option<&[u8]> {
    match content {
        [] => None,
        [first, ..] if *first >= 0x80 => None,
        [0, second, ..] if *second < 0x80 => None,
        [0, rest @ ..] => Some(rest),
        _ => Some(content),
    }
}

/// The content of a `BIT STRING` that has no unused bits, which is how a
/// key and a signature are written into one.
#[must_use]
pub fn bits(content: &[u8]) -> Option<&[u8]> {
    match content {
        [0, rest @ ..] => Some(rest),
        _ => None,
    }
}

/// The tag of an `INTEGER`.
pub(crate) const INTEGER: Tag = Tag::INTEGER;
/// The tag of a `BIT STRING`.
pub(crate) const BIT_STRING: Tag = Tag::BIT_STRING;
/// The tag of an `OCTET STRING`.
pub(crate) const OCTET_STRING: Tag = Tag::OCTET_STRING;
/// The tag of a `NULL`.
pub(crate) const NULL: Tag = Tag::NULL;
/// The tag of an `OBJECT IDENTIFIER`.
pub(crate) const OID: Tag = Tag::OID;
/// The tag of a `SEQUENCE`.
pub(crate) const SEQUENCE: Tag = Tag::SEQUENCE;
/// The tag of `[0]` around a structure: the attributes of a PKCS#8 key, and
/// the parameters of an EC private key.
pub(crate) const CONTEXT_0: Tag = Tag::explicit(0);
/// The tag of `[1]` around a structure: the public key of an EC private key,
/// and the one some writers give a PKCS#8 key's.
pub(crate) const CONTEXT_1: Tag = Tag::explicit(1);
/// The tag of `[1]` in place of a `BIT STRING`: the public key of a PKCS#8
/// key as RFC 5958 writes it.
pub(crate) const IMPLICIT_1: Tag = Tag::implicit(1);
/// A `NULL`, whole: the parameters RFC 3279 gives an RSA key.
pub(crate) const NULL_ELEMENT: [u8; 2] = [0x05, 0x00];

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
/// The content of the object identifier `id-ml-dsa-44` (RFC 9881).
pub(crate) const ML_DSA_44: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x03, 0x11];
/// The content of the object identifier `id-ml-dsa-65`.
pub(crate) const ML_DSA_65: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x03, 0x12];
/// The content of the object identifier `id-ml-dsa-87`.
pub(crate) const ML_DSA_87: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x03, 0x13];

/// The tag and the length that open a DER element of `length` bytes of
/// content, each in its shortest form, the one spelling the reader takes.
#[must_use]
pub fn header(tag: Tag, length: usize) -> Vec<u8> {
    let mut out = tag.identifier();
    if length < 0x80 {
        out.extend(length.to_be_bytes().last());
    } else {
        let bytes = length.to_be_bytes();
        let start = bytes.iter().take_while(|byte| **byte == 0).count();
        let significant = bytes.get(start..).unwrap_or_default();
        out.extend(
            u8::try_from(significant.len())
                .ok()
                // The long form's bit beside a count below it.
                .map(|count| 0x80_u8.saturating_add(count)),
        );
        out.extend_from_slice(significant);
    }
    out
}

/// One DER element of tag `tag` whose content is `parts` one after the
/// other: a structure is written from the elements it holds, each written
/// first.
///
/// What it writes is public. A private key is written by
/// [`PrivateKey`](crate::PrivateKey), into memory that is zeroed when it
/// is dropped.
#[must_use]
pub fn write(tag: Tag, parts: &[&[u8]]) -> Vec<u8> {
    std::mem::take(&mut *write_held(tag, parts))
}

/// The unsigned big-endian `value` as one DER `INTEGER`: its leading zeros
/// taken off, and one put back where the first bit would make it negative,
/// so that it has the one spelling the reader takes.
#[must_use]
pub fn integer(value: &[u8]) -> Vec<u8> {
    std::mem::take(&mut *integer_held(value))
}

/// One DER element of tag `tag` whose content is `parts` one after the
/// other, in a buffer of exactly its size.
///
/// The buffer never grows, so no copy of what it holds is left behind in
/// memory that was given back: a private key is written through here into a
/// buffer that is zeroed when it is dropped, and no other copy of it exists.
pub(crate) fn write_held(tag: Tag, parts: &[&[u8]]) -> Zeroizing<Vec<u8>> {
    let length: usize = parts.iter().map(|part| part.len()).sum();
    let header = header(tag, length);
    let mut out = Zeroizing::new(Vec::with_capacity(header.len().saturating_add(length)));
    out.extend_from_slice(&header);
    for part in parts {
        out.extend_from_slice(part);
    }
    out
}

/// [`integer`], in a buffer that is zeroed when it is dropped, for the
/// numbers of a private key.
pub(crate) fn integer_held(value: &[u8]) -> Zeroizing<Vec<u8>> {
    let start = value.iter().take_while(|byte| **byte == 0).count();
    let trimmed = value.get(start..).unwrap_or_default();
    match trimmed.first() {
        Some(first) if *first < 0x80 => write_held(INTEGER, &[trimmed]),
        _ => write_held(INTEGER, &[&[0], trimmed]),
    }
}

#[cfg(test)]
mod tests;
