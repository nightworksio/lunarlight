//! `Lunarlight\Crypto\Tag`, `TagClass`, `DerElement`, `DerReader` and
//! `Der`: the reader of DER the keys and certificates travel in, one
//! element at a time in DER's one spelling of each, and its writers, which
//! write that spelling and no other. DER may hold a private key, PKCS#8's,
//! PKCS#1's or SEC1's, so whatever bytes they are handed are a
//! `SensitiveParameter`, which no trace shows, and an element a dump shows
//! by its tag and its length alone. A key is kept in a secret by
//! `PrivateKey`, which is what reads one to be used.

use ext_php_rs::binary::Binary;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use lunarlight_crypto::der::{self, Class, MOST_TAG_NUMBER};

use crate::failure;
use crate::number::whole;
use crate::thrown::made_by_factories;

/// The class of a tag: whose numbering its number is in, by the name it
/// has in every language. An object PHP makes with no constructor holds
/// the first, which PHP never makes of a final class of an extension.
#[php_enum]
#[php(name = "Lunarlight\\Crypto\\TagClass")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TagClass {
    /// ASN.1's own types: `INTEGER`, `SEQUENCE` and the rest.
    #[default]
    #[php(value = "universal")]
    Universal,
    /// A type an application defines.
    #[php(value = "application")]
    Application,
    /// A field of the structure it is in, by its number there: `[0]`.
    #[php(value = "context")]
    Context,
    /// A type an organisation defines, for its private use. The case is not
    /// named `Private`, a word the extension's bindings keep from a case;
    /// its value is the class's name.
    #[php(value = "private")]
    PrivateUse,
}

impl TagClass {
    /// The crate's class this case is.
    const fn read(self) -> Class {
        match self {
            Self::Universal => Class::Universal,
            Self::Application => Class::Application,
            Self::Context => Class::Context,
            Self::PrivateUse => Class::Private,
        }
    }

    /// The case of the crate's class.
    const fn of(class: Class) -> Self {
        match class {
            Class::Universal => Self::Universal,
            Class::Application => Self::Application,
            Class::Context => Self::Context,
            Class::Private => Self::PrivateUse,
        }
    }
}

/// The tag of an element: its class, whether it is constructed of other
/// elements, and its number. Two tags are the same where `equals()` says
/// so.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\Tag")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Tag(pub(crate) der::Tag);

#[php_impl]
impl Tag {
    /// The largest tag number that is read and written: 2^28 - 1, the most
    /// four bytes of a tag's number hold.
    const MOST_TAG_NUMBER: u32 = MOST_TAG_NUMBER;

    /// The tag of class `class` and number `number`, constructed of other
    /// elements where `constructed` says so.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `number` is below zero or past
    /// `MOST_TAG_NUMBER`, which no reader reads.
    pub fn __construct(
        class: TagClass,
        constructed: bool,
        number: i64,
    ) -> Result<Self, PhpException> {
        Ok(Self(der::Tag::new(
            class.read(),
            constructed,
            numbered(number)?,
        )))
    }

    /// The tag a one-byte identifier is, such as `0x30` for a `SEQUENCE`
    /// or `0xa0` for `[0]` around another element, as the reader reads it;
    /// `null` where the five low bits are all set, as that byte opens a tag
    /// whose number is written in the bytes after it, or where `byte` is
    /// no byte.
    pub fn from_byte(byte: i64) -> Option<Self> {
        u8::try_from(byte)
            .ok()
            .and_then(der::Tag::from_byte)
            .map(Self)
    }

    /// The context tag `[number]` around another element, as an
    /// `EXPLICIT` field is written: constructed, with the element inside.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `number` is below zero or past
    /// `MOST_TAG_NUMBER`.
    pub fn explicit(number: i64) -> Result<Self, PhpException> {
        Ok(Self(der::Tag::explicit(numbered(number)?)))
    }

    /// The context tag `[number]` in place of a primitive element's own, as
    /// an `IMPLICIT` field of a primitive type is written.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `number` is below zero or past
    /// `MOST_TAG_NUMBER`.
    pub fn implicit(number: i64) -> Result<Self, PhpException> {
        Ok(Self(der::Tag::implicit(numbered(number)?)))
    }

    /// The tag's class.
    #[php(getter)]
    pub fn get_class(&self) -> TagClass {
        TagClass::of(self.0.class())
    }

    /// Whether the element is constructed of other elements.
    #[php(getter)]
    pub fn get_constructed(&self) -> bool {
        self.0.constructed()
    }

    /// The tag's number in its class.
    #[php(getter)]
    pub fn get_number(&self) -> u32 {
        self.0.number()
    }

    /// Whether `other` is the same tag.
    pub fn equals(&self, other: &Tag) -> bool {
        self.0 == other.0
    }

    /// The tag's class, form and number, as a dump shows them.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut shown = ZendHashTable::new();
        shown.insert("class", self.0.class().name())?;
        shown.insert("constructed", self.0.constructed())?;
        shown.insert("number", i64::from(self.0.number()))?;
        Ok(shown)
    }
}

/// A tag number PHP handed over, as the crate takes it.
fn numbered(number: i64) -> Result<u32, PhpException> {
    u32::try_from(number)
        .ok()
        .filter(|number| *number <= MOST_TAG_NUMBER)
        .ok_or_else(|| failure::value_error("a tag number is 0 to Tag::MOST_TAG_NUMBER"))
}

/// One element that was read: its tag, its content, and the whole of its
/// encoding, tag and length too, which a signature over it covers. Its
/// content may be a private key's, so a dump shows its tag and the length
/// of its content alone.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\DerElement")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
pub struct DerElement {
    tag: der::Tag,
    content: Vec<u8>,
    encoded: Vec<u8>,
}

/// An empty `SEQUENCE`, which PHP never makes of a final class of an
/// extension with no constructor.
impl Default for DerElement {
    fn default() -> Self {
        Self {
            tag: der::Tag::SEQUENCE,
            content: Vec::new(),
            encoded: vec![0x30, 0x00],
        }
    }
}

#[php_impl]
impl DerElement {
    /// The element's tag.
    #[php(getter)]
    pub fn get_tag(&self) -> Tag {
        Tag(self.tag)
    }

    /// The element's content, without its tag and its length: a method,
    /// and no property, so that nothing that prints the element shows it.
    pub fn content(&self) -> Binary<u8> {
        Binary::from(self.content.clone())
    }

    /// The element as it is written, tag and length and content: a method,
    /// as `content()` is.
    pub fn encoded(&self) -> Binary<u8> {
        Binary::from(self.encoded.clone())
    }

    /// What a dump shows of it: its tag and the length of its content, and
    /// none of the content, which may be a private key's.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut shown = ZendHashTable::new();
        shown.insert("tag", Tag(self.tag))?;
        shown.insert("length", whole(self.content.len()))?;
        Ok(shown)
    }
}

/// A cursor over DER, which hands out one element at a time. Each method
/// answers `null` where the next element is not what it asks for, and
/// takes nothing then, so the caller says what that means. The DER may be
/// a private key's, so no trace shows it and a dump shows none of it.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\DerReader")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct DerReader {
    der: Vec<u8>,
    /// How many bytes have been read.
    at: usize,
}

#[php_impl]
impl DerReader {
    /// A reader at the start of `der`.
    #[php(sensitive(der))]
    pub fn __construct(der: BinarySlice<u8>) -> Self {
        Self {
            der: <&[u8]>::from(der).to_vec(),
            at: 0,
        }
    }

    /// The tag of the next element, without reading it, where it can be
    /// read.
    pub fn peek(&self) -> Option<Tag> {
        der::Reader::new(self.rest_of()).peek().map(Tag)
    }

    /// The next element, whatever its tag. A tag or a length that is not
    /// in its one spelling, an indefinite length, and one past the bytes
    /// that are left, are each refused.
    pub fn any(&mut self) -> Option<DerElement> {
        self.reading(|reader| {
            reader.any().map(|element| DerElement {
                tag: element.tag(),
                content: element.content().to_vec(),
                encoded: element.encoded().to_vec(),
            })
        })
    }

    /// The content of the next element, which must have the tag `tag`.
    pub fn element(&mut self, tag: &Tag) -> Option<Binary<u8>> {
        self.reading(|reader| reader.element(tag.0).map(<[u8]>::to_vec))
            .map(Binary::from)
    }

    /// The content of the next element where it has the tag `tag`, and
    /// `null` where another element or none follows. One of that tag that
    /// cannot be read is left where it is, so the structure it is in does
    /// not end where it must.
    pub fn optional(&mut self, tag: &Tag) -> Option<Binary<u8>> {
        self.reading(|reader| reader.optional(tag.0).map(<[u8]>::to_vec))
            .map(Binary::from)
    }

    /// The unsigned big-endian value of the next `INTEGER`, without the
    /// zero byte that keeps it positive. A negative integer, and one with
    /// more leading bytes than it needs, are refused.
    pub fn unsigned(&mut self) -> Option<Binary<u8>> {
        self.reading(|reader| reader.unsigned().map(<[u8]>::to_vec))
            .map(Binary::from)
    }

    /// The bytes that have not been read.
    pub fn rest(&self) -> Binary<u8> {
        Binary::from(self.rest_of().to_vec())
    }

    /// Whether every byte has been read.
    pub fn is_empty(&self) -> bool {
        self.rest_of().is_empty()
    }
}

impl DerReader {
    /// The bytes that have not been read.
    fn rest_of(&self) -> &[u8] {
        self.der.get(self.at..).unwrap_or_default()
    }

    /// What `read` answers of a reader at where this one is, which then
    /// stands where that one is left.
    fn reading<T>(&mut self, read: impl FnOnce(&mut der::Reader<'_>) -> Option<T>) -> Option<T> {
        let mut reader = der::Reader::new(self.rest_of());
        let answer = read(&mut reader);
        let left = reader.rest().len();
        self.at = self.der.len().saturating_sub(left);
        answer
    }
}

/// What reads an element whole and what writes one. Only its static
/// methods are called.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\Der")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Der;

#[php_impl]
impl Der {
    /// The content of the one element of tag `tag` that is the whole of
    /// `der`, or `null` where it is not.
    #[php(sensitive(der))]
    pub fn whole(der: BinarySlice<u8>, tag: &Tag) -> Option<Binary<u8>> {
        der::whole(<&[u8]>::from(der), tag.0).map(|content| Binary::from(content.to_vec()))
    }

    /// The unsigned big-endian value of an `INTEGER`'s content, without the
    /// zero byte that keeps it positive, or `null` for a negative integer
    /// or one with more leading bytes than it needs.
    #[php(sensitive(content))]
    pub fn unsigned(content: BinarySlice<u8>) -> Option<Binary<u8>> {
        der::unsigned(<&[u8]>::from(content)).map(|value| Binary::from(value.to_vec()))
    }

    /// The content of a `BIT STRING` that has no unused bits, which is how
    /// a key and a signature are written into one, or `null` where it has
    /// some.
    #[php(sensitive(content))]
    pub fn bits(content: BinarySlice<u8>) -> Option<Binary<u8>> {
        der::bits(<&[u8]>::from(content)).map(|bits| Binary::from(bits.to_vec()))
    }

    /// The tag and the length that open an element of `length` bytes of
    /// content, each in its one spelling.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `length` is below zero.
    pub fn header(tag: &Tag, length: i64) -> Result<Binary<u8>, PhpException> {
        let length =
            usize::try_from(length).map_err(|_| failure::value_error("a length is 0 or more"))?;
        Ok(Binary::from(der::header(tag.0, length)))
    }

    /// One element of tag `tag` whose content is `parts` one after the
    /// other: a structure is written from the elements it holds, each
    /// written first.
    #[php(sensitive(parts))]
    pub fn write(tag: &Tag, parts: &[BinarySlice<u8>]) -> Binary<u8> {
        let parts: Vec<&[u8]> = parts.iter().map(|part| **part).collect();
        Binary::from(der::write(tag.0, &parts))
    }

    /// The unsigned big-endian `value` as one `INTEGER`: its leading zeros
    /// taken off, and one put back where the first bit would make it
    /// negative.
    #[php(sensitive(value))]
    pub fn integer(value: BinarySlice<u8>) -> Binary<u8> {
        Binary::from(der::integer(<&[u8]>::from(value)))
    }
}
