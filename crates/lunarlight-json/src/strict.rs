//! JSON read through serde into a caller's types, an object alone where a
//! struct is read.
//!
//! A type that derives `Deserialize` takes a struct from a JSON array as
//! well as from an object: serde reads the array's items as its fields, in
//! order. `["main", "0123…"]` is then a branch, and `[1, "t", null]` an
//! issue, where every other language's reader asks for an object by its
//! keys and refuses an array. A reader of what another system wrote, which
//! has to give the same answer in every language, reads through [`Strict`],
//! which hands every struct, at any depth, only an object.
//!
//! Everything else is read as `serde_json` reads it, within its depth of
//! 128 open arrays and objects: an object's members, a list of structs, a
//! value kept as a `serde_json::Value`, a field the type does not name.
//!
//! What a stranger wrote is read by [`unique`], in one call: first within
//! the caller's [`Limits`] and with each key of an object once, as
//! [`parse_unique`] reads it, and only then through serde. Of two members
//! with one key `serde_json` keeps the later and other readers the first,
//! so a text that has one says two things to two readers.
//!
//! ```
//! use serde::Deserialize;
//!
//! #[derive(Deserialize)]
//! struct Branch {
//!     name: String,
//! }
//!
//! let read: Branch = lunarlight_json::strict::from_slice(br#"{"name": "main"}"#)?;
//! assert_eq!(read.name, "main");
//! assert!(lunarlight_json::strict::from_slice::<Branch>(br#"["main"]"#).is_err());
//! # Ok::<(), serde_json::Error>(())
//! ```

use std::fmt;

use serde::de::{
    DeserializeOwned, DeserializeSeed, Deserializer, EnumAccess, MapAccess, SeqAccess,
    VariantAccess, Visitor,
};

use crate::{Error, Limits, Options, parse_unique};

/// `bytes` read whole as `T`, each struct from an object alone.
///
/// # Errors
///
/// Where `bytes` is not JSON, holds more than one value, or is not a `T`:
/// among them an array where `T` reads a struct.
pub fn from_slice<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, serde_json::Error> {
    let mut read = serde_json::Deserializer::from_slice(bytes);
    let value = T::deserialize(Strict(&mut read))?;
    read.end()?;
    Ok(value)
}

/// `text` read whole as `T`, as [`from_slice`] reads its bytes.
///
/// # Errors
///
/// As [`from_slice`] says.
pub fn from_str<T: DeserializeOwned>(text: &str) -> Result<T, serde_json::Error> {
    from_slice(text.as_bytes())
}

/// `value` read as `T`, each struct from an object alone.
///
/// # Errors
///
/// Where `value` is not a `T`: among them an array where `T` reads a
/// struct.
pub fn from_value<T: DeserializeOwned>(value: serde_json::Value) -> Result<T, serde_json::Error> {
    T::deserialize(Strict(value))
}

/// What [`unique`] does with a byte order mark before the value.
///
/// RFC 8259 lets a reader pass one over and forbids a writer to send one,
/// and readers differ: `serde_json`, `JSON.parse` and `json_decode` refuse
/// the text. Which of the two a caller does is part of what it answers, so
/// it says which.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mark {
    /// The text is refused, as `serde_json` refuses it: a reader whose
    /// answer every language gives refuses what the others refuse.
    Refused,
    /// The mark is passed over, and the value after it is read.
    Passed,
}

/// Why [`unique`] did not read a text. Neither holds a part of the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Unread {
    /// The bounded reader refused it, as [`parse_unique`] says: it is
    /// longer or deeper than the limits allow, is no JSON, or has an
    /// object that names a key twice.
    Json(Error),
    /// It is JSON within the limits, and serde did not read it: it is not
    /// the type asked for, nests 128 arrays and objects or more, which
    /// `serde_json` refuses, holds a number past the largest double where
    /// a number is read, or starts with a byte order mark that is refused.
    Unfit {
        /// The line `serde_json` stopped on, the first being 1. A line
        /// ends at `\n` alone.
        line: usize,
        /// How many bytes into that line it stopped, the first being 1.
        column: usize,
    },
}

impl Unread {
    /// Its word, in `snake_case`: what a caller logs and matches on. The
    /// word of the bounded reader's kind, as [`Kind::name`](crate::Kind::name)
    /// answers it, or `unfit` where serde did not read the text.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Json(error) => error.kind(),
            Self::Unfit { .. } => "unfit",
        }
    }

    /// The line the text was refused on, the first being 1: the bounded
    /// reader's, or the one serde stopped on.
    #[must_use]
    pub const fn line(&self) -> usize {
        match self {
            Self::Json(error) => error.line(),
            Self::Unfit { line, .. } => *line,
        }
    }

    /// How many bytes into that line serde stopped, the first being 1.
    /// None where the bounded reader refused the text: it names a byte of
    /// the text, which its error answers.
    #[must_use]
    pub const fn column(&self) -> Option<usize> {
        match self {
            Self::Json(_) => None,
            Self::Unfit { column, .. } => Some(*column),
        }
    }
}

/// The bounded reader's own words, or where serde stopped: never what the
/// text holds there, which may be a credential.
impl fmt::Display for Unread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => fmt::Display::fmt(error, f),
            Self::Unfit { line, column } => {
                write!(
                    f,
                    "line {line}, column {column}: the JSON is not what is read"
                )
            }
        }
    }
}

impl std::error::Error for Unread {}

/// `text` read whole as `T`: first within `limits` and with each key of an
/// object once, as [`parse_unique`] reads it, then through serde as
/// [`from_str`] reads it, each struct from an object alone.
///
/// The bounded reader recurses at no depth or length, so it is what takes
/// a stranger's text first, and serde reads only what it let through. The
/// text is read twice, and the tree of the first reading is let go of
/// before the second. A byte order mark counts towards the bytes of
/// `limits` whatever `mark` says of it.
///
/// ```
/// use lunarlight_json::strict::{Mark, Unread, unique};
/// use lunarlight_json::{Kind, Limits};
/// use serde_json::{Value, json};
///
/// let read: Value = unique(r#"{"aud": "a"}"#, Limits::default(), Mark::Refused)?;
/// assert_eq!(read, json!({ "aud": "a" }));
///
/// let twice = r#"{"aud": "a", "aud": "b"}"#;
/// let refused = unique::<Value>(twice, Limits::default(), Mark::Refused);
/// assert!(matches!(refused, Err(Unread::Json(error)) if error.reason() == Kind::Repeated));
/// # Ok::<(), Unread>(())
/// ```
///
/// # Errors
///
/// [`Unread::Json`] where [`parse_unique`] refuses `text` within `limits`,
/// with its error; and [`Unread::Unfit`] where serde does not read what it
/// let through, at the line and column `serde_json` stopped at.
pub fn unique<T: DeserializeOwned>(text: &str, limits: Limits, mark: Mark) -> Result<T, Unread> {
    parse_unique(text, &Options::new().limits(limits)).map_err(Unread::Json)?;
    let value = match mark {
        Mark::Refused => text,
        Mark::Passed => text.strip_prefix('\u{feff}').unwrap_or(text),
    };
    from_str(value).map_err(|unfit| Unread::Unfit {
        line: unfit.line(),
        column: unfit.column(),
    })
}

/// A deserializer that reads what the one it wraps reads, and gives a
/// struct only an object.
///
/// A struct is read as a map, so an array where one is asked for is refused
/// as the wrapped deserializer refuses an array for a map; and every value
/// within, a field's, an item's or a variant's, is read through `Strict`
/// again.
#[derive(Debug)]
pub struct Strict<D>(pub D);

impl<'de, D: Deserializer<'de>> Deserializer<'de> for Strict<D> {
    type Error = D::Error;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, D::Error> {
        self.0.deserialize_any(Within(visitor))
    }

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        _fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, D::Error> {
        self.0.deserialize_map(Within(visitor))
    }

    fn deserialize_map<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, D::Error> {
        self.0.deserialize_map(Within(visitor))
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, D::Error> {
        self.0.deserialize_option(Within(visitor))
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        name: &'static str,
        visitor: V,
    ) -> Result<V::Value, D::Error> {
        self.0.deserialize_newtype_struct(name, Within(visitor))
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        name: &'static str,
        variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, D::Error> {
        self.0.deserialize_enum(name, variants, Within(visitor))
    }

    fn deserialize_ignored_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, D::Error> {
        self.0.deserialize_ignored_any(visitor)
    }

    // Every other kind of value is told by what the JSON holds, which is
    // what `serde_json` reads each of them by.
    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf unit unit_struct seq tuple tuple_struct identifier
    }
}

/// A visitor that reads what the one it wraps reads, every value within
/// read through [`Strict`].
struct Within<V>(V);

impl<'de, V: Visitor<'de>> Visitor<'de> for Within<V> {
    type Value = V::Value;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.expecting(formatter)
    }

    fn visit_bool<E: serde::de::Error>(self, value: bool) -> Result<V::Value, E> {
        self.0.visit_bool(value)
    }

    fn visit_i64<E: serde::de::Error>(self, value: i64) -> Result<V::Value, E> {
        self.0.visit_i64(value)
    }

    fn visit_u64<E: serde::de::Error>(self, value: u64) -> Result<V::Value, E> {
        self.0.visit_u64(value)
    }

    fn visit_f64<E: serde::de::Error>(self, value: f64) -> Result<V::Value, E> {
        self.0.visit_f64(value)
    }

    fn visit_str<E: serde::de::Error>(self, value: &str) -> Result<V::Value, E> {
        self.0.visit_str(value)
    }

    fn visit_borrowed_str<E: serde::de::Error>(self, value: &'de str) -> Result<V::Value, E> {
        self.0.visit_borrowed_str(value)
    }

    fn visit_string<E: serde::de::Error>(self, value: String) -> Result<V::Value, E> {
        self.0.visit_string(value)
    }

    fn visit_unit<E: serde::de::Error>(self) -> Result<V::Value, E> {
        self.0.visit_unit()
    }

    fn visit_none<E: serde::de::Error>(self) -> Result<V::Value, E> {
        self.0.visit_none()
    }

    fn visit_some<D: Deserializer<'de>>(self, value: D) -> Result<V::Value, D::Error> {
        self.0.visit_some(Strict(value))
    }

    fn visit_newtype_struct<D: Deserializer<'de>>(self, value: D) -> Result<V::Value, D::Error> {
        self.0.visit_newtype_struct(Strict(value))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, items: A) -> Result<V::Value, A::Error> {
        self.0.visit_seq(Within(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, members: A) -> Result<V::Value, A::Error> {
        self.0.visit_map(Within(members))
    }

    fn visit_enum<A: EnumAccess<'de>>(self, data: A) -> Result<V::Value, A::Error> {
        self.0.visit_enum(Within(data))
    }
}

/// A seed that reads what the one it wraps reads, through [`Strict`].
struct Seed<S>(S);

impl<'de, S: DeserializeSeed<'de>> DeserializeSeed<'de> for Seed<S> {
    type Value = S::Value;

    fn deserialize<D: Deserializer<'de>>(self, value: D) -> Result<S::Value, D::Error> {
        self.0.deserialize(Strict(value))
    }
}

impl<'de, A: SeqAccess<'de>> SeqAccess<'de> for Within<A> {
    type Error = A::Error;

    fn next_element_seed<T: DeserializeSeed<'de>>(
        &mut self,
        seed: T,
    ) -> Result<Option<T::Value>, A::Error> {
        self.0.next_element_seed(Seed(seed))
    }
}

impl<'de, A: MapAccess<'de>> MapAccess<'de> for Within<A> {
    type Error = A::Error;

    fn next_key_seed<K: DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, A::Error> {
        self.0.next_key_seed(Seed(seed))
    }

    fn next_value_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<T::Value, A::Error> {
        self.0.next_value_seed(Seed(seed))
    }
}

impl<'de, A: EnumAccess<'de>> EnumAccess<'de> for Within<A> {
    type Error = A::Error;
    type Variant = Within<A::Variant>;

    fn variant_seed<T: DeserializeSeed<'de>>(
        self,
        seed: T,
    ) -> Result<(T::Value, Within<A::Variant>), A::Error> {
        self.0
            .variant_seed(Seed(seed))
            .map(|(variant, data)| (variant, Within(data)))
    }
}

impl<'de, A: VariantAccess<'de>> VariantAccess<'de> for Within<A> {
    type Error = A::Error;

    fn unit_variant(self) -> Result<(), A::Error> {
        self.0.unit_variant()
    }

    fn newtype_variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> Result<T::Value, A::Error> {
        self.0.newtype_variant_seed(Seed(seed))
    }

    fn tuple_variant<V: Visitor<'de>>(self, len: usize, visitor: V) -> Result<V::Value, A::Error> {
        self.0.tuple_variant(len, Within(visitor))
    }

    fn struct_variant<V: Visitor<'de>>(
        self,
        _fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, A::Error> {
        // A struct variant is read as a map, as a struct is.
        self.0.newtype_variant_seed(Seed(Variant(visitor)))
    }
}

/// A seed that reads a struct variant's fields from a map alone, through
/// the variant's own visitor.
struct Variant<V>(V);

impl<'de, V: Visitor<'de>> DeserializeSeed<'de> for Variant<V> {
    type Value = V::Value;

    fn deserialize<D: Deserializer<'de>>(self, value: D) -> Result<V::Value, D::Error> {
        value.deserialize_map(self.0)
    }
}

#[cfg(test)]
mod tests;
