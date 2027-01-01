//! `Lunarlight\Cbor\CborError`, its `Reason`, and the `Shape` of an item.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use crate::number::whole;
use crate::thrown::{Made, thrown_by_factories};
use crate::{entries, enumeration, failure};

/// Why bytes are not one CBOR item in deterministic form, by the name
/// it has in every language. An object PHP makes with no constructor holds
/// the first, which PHP never makes of a final class of an extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reason {
    /// The bytes are more than the limits let be read, and none of them
    /// was.
    #[default]
    TooLong,
    /// The bytes end inside an item.
    Truncated,
    /// A head's additional information is one RFC 8949 reserves.
    Reserved,
    /// An item's length is not given before it.
    Indefinite,
    /// A head's number is written in more bytes than it needs.
    NotMinimal,
    /// The item is tagged.
    Tag,
    /// The item is a floating-point number.
    Float,
    /// The item is a simple value other than `false`, `true` and `null`.
    Simple,
    /// The item is text that is not UTF-8.
    Utf8,
    /// A map or an array is nested deeper than is read.
    Depth,
    /// The bytes hold more items than are read.
    Items,
    /// A map's key is written before the key it follows.
    Unsorted,
    /// A map's key is the key before it again.
    DuplicateKey,
    /// Something follows the one item.
    Trailing,
}

impl Reason {
    /// The crate's reason this case is, one that is a limit with none passed.
    pub(crate) const fn read(self) -> lunarlight_cbor::Reason {
        match self {
            Self::TooLong => lunarlight_cbor::Reason::TooLong { most: 0 },
            Self::Truncated => lunarlight_cbor::Reason::Truncated,
            Self::Reserved => lunarlight_cbor::Reason::Reserved,
            Self::Indefinite => lunarlight_cbor::Reason::Indefinite,
            Self::NotMinimal => lunarlight_cbor::Reason::NotMinimal,
            Self::Tag => lunarlight_cbor::Reason::Tag,
            Self::Float => lunarlight_cbor::Reason::Float,
            Self::Simple => lunarlight_cbor::Reason::Simple,
            Self::Utf8 => lunarlight_cbor::Reason::Utf8,
            Self::Depth => lunarlight_cbor::Reason::Depth { most: 0 },
            Self::Items => lunarlight_cbor::Reason::Items { most: 0 },
            Self::Unsorted => lunarlight_cbor::Reason::Unsorted,
            Self::DuplicateKey => lunarlight_cbor::Reason::DuplicateKey,
            Self::Trailing => lunarlight_cbor::Reason::Trailing,
        }
    }

    /// The case the crate's reason is, or none where the crate refuses for
    /// a reason PHP has no case for yet: the crate's reasons may grow.
    fn of(reason: lunarlight_cbor::Reason) -> Option<Self> {
        enumeration::case_of(&Self::ALL, |case| case.read().kind(), &reason.kind())
    }

    /// Every case, in the order they are declared.
    const ALL: [Self; 14] = [
        Self::TooLong,
        Self::Truncated,
        Self::Reserved,
        Self::Indefinite,
        Self::NotMinimal,
        Self::Tag,
        Self::Float,
        Self::Simple,
        Self::Utf8,
        Self::Depth,
        Self::Items,
        Self::Unsorted,
        Self::DuplicateKey,
        Self::Trailing,
    ];
}

/// What an item is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// An integer, from −2⁶⁴ to 2⁶⁴ − 1.
    Integer,
    /// A string of bytes.
    Bytes,
    /// A text, in UTF-8.
    Text,
    /// An array of items.
    Array,
    /// A map of items to items.
    Map,
    /// `false` or `true`.
    Bool,
    /// `null`.
    Null,
}

enumeration::enumeration!(Reason, "Lunarlight\\Cbor\\Reason", [
    TooLong = "TooLong": "too_long",
    Truncated = "Truncated": "truncated",
    Reserved = "Reserved": "reserved",
    Indefinite = "Indefinite": "indefinite",
    NotMinimal = "NotMinimal": "not_minimal",
    Tag = "Tag": "tag",
    Float = "Float": "float",
    Simple = "Simple": "simple",
    Utf8 = "Utf8": "utf8",
    Depth = "Depth": "depth",
    Items = "Items": "items",
    Unsorted = "Unsorted": "unsorted",
    DuplicateKey = "DuplicateKey": "duplicate_key",
    Trailing = "Trailing": "trailing",
]);

enumeration::enumeration!(
    Shape,
    "Lunarlight\\Cbor\\Shape",
    [
        Integer = "Integer",
        Bytes = "Bytes",
        Text = "Text",
        Array = "Array",
        Map = "Map",
        Bool = "Bool",
        Null = "Null",
    ]
);

/// Why bytes are not one CBOR item in deterministic form, and the byte,
/// counted from 0, the fault is at. It holds nothing of the bytes, so it
/// may be printed wherever they may not.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Cbor\\CborError")]
#[php(extends(ce = entries::invalid_argument_exception, stub = "\\InvalidArgumentException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct CborError {
    reason: Reason,
    at: Option<i64>,
    most: Option<i64>,
}

#[php_impl]
impl CborError {
    /// Why the bytes were refused.
    #[php(getter)]
    pub fn get_reason(&self) -> Reason {
        self.reason
    }

    /// The byte the fault is at: the first of the item at fault, or, for
    /// bytes that end inside an item's items, where the next was to begin,
    /// and for `Reason::Trailing` the first after the item. Bytes refused
    /// before they are read, `Reason::TooLong`, name none.
    #[php(getter)]
    pub fn get_at(&self) -> Option<i64> {
        self.at
    }

    /// The limit the bytes passed, for a reason that is one: in bytes, in
    /// levels of maps and arrays, or in items.
    #[php(getter)]
    pub fn get_most(&self) -> Option<i64> {
        self.most
    }

    /// Why the bytes were refused.
    pub fn reason(&self) -> Reason {
        self.reason
    }

    /// Its reason's name, in `snake_case`, the same in every language.
    pub fn kind(&self) -> &'static str {
        self.reason.read().kind()
    }
}

impl CborError {
    /// The crate's refusal, to be thrown. One of a reason PHP has no case for
    /// yet is an `Error` that names it, which no build of the extension's own
    /// crate makes.
    pub(crate) fn thrown(error: lunarlight_cbor::Error) -> PhpException {
        let unknown = error.kind();
        let at = error.position().map(whole);
        let most = error.reason().most().map(whole);
        let made = Reason::of(error.reason());
        let made = made.map(|reason| Made::of(Self { reason, at, most }, &error));
        made.map(Made::thrown)
            .ok_or(unknown)
            .unwrap_or_else(failure::uncased)
    }
}
