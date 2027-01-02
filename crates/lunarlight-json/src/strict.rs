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
//! A refusal is this crate's own [`ReadError`], which says where the reading
//! stopped and which member of the type it stopped at, and never what the
//! text holds there: serde's own message quotes it, and the text may be a
//! token response or a webhook's body. A caller that wants serde's words
//! reads with `serde_json` itself.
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
//! # Ok::<(), lunarlight_json::strict::ReadError>(())
//! ```

use std::cell::Cell;
use std::fmt;

use lunarlight_said::{Said, Says};
use serde::de::{
    DeserializeOwned, DeserializeSeed, Deserializer, EnumAccess, IgnoredAny, MapAccess, SeqAccess,
    VariantAccess, Visitor,
};

use crate::{Error, Kind, Limits, Options, messages, parse_unique};

/// `bytes` read whole as `T`, each struct from an object alone.
///
/// # Errors
///
/// [`ReadError::Unfit`] where `bytes` is not JSON, holds more than one value,
/// or is not a `T`, among them an array where `T` reads a struct: at the
/// line and column `serde_json` stopped at, with the member
/// [`unread_member`] names, and never what the text holds there.
pub fn from_slice<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, ReadError> {
    let mut read = serde_json::Deserializer::from_slice(bytes);
    T::deserialize(Strict::new(&mut read))
        .and_then(|value| read.end().map(|()| value))
        .map_err(|refused| ReadError::unfit(&refused, unread_member::<T>(bytes)))
}

/// `text` read whole as `T`, as [`from_slice`] reads its bytes.
///
/// # Errors
///
/// As [`from_slice`] says.
pub fn from_str<T: DeserializeOwned>(text: &str) -> Result<T, ReadError> {
    from_slice(text.as_bytes())
}

/// `value` read as `T`, each struct from an object alone.
///
/// # Errors
///
/// [`ReadError::Unfit`] where `value` is not a `T`, among them an array where
/// `T` reads a struct: with the member it stopped at, as [`unread_member`]
/// names one, and a line and a column of 0, as a value read from no text
/// has none.
pub fn from_value<T: DeserializeOwned>(value: serde_json::Value) -> Result<T, ReadError> {
    let trail = Trail::default();
    let told = Told {
        trail: Some(&trail),
        key: false,
    };
    T::deserialize(Strict { inner: value, told })
        .map_err(|refused| ReadError::unfit(&refused, trail.stopped(&refused.to_string())))
}

/// The member [`from_slice`] did not read `bytes` as a `T` for, by the name
/// the type gives it: the innermost of a struct that is missing, written
/// twice or not what it is read as, or that holds what is not in a list or a
/// map of it. It is for a caller to say after a read was refused, as `bytes`
/// are read again for it.
///
/// It is a name the type was written with and never a part of `bytes`, which
/// may hold a credential: a key the type does not name, such as one of a map,
/// is passed over for the member the map is. serde's own message, which
/// quotes what it could not read, is not handed on for the same reason.
///
/// None where `bytes` is read, or is no JSON, or where no member of a struct
/// is at fault, as where the whole is of another kind. A member below a
/// flattened struct or an untagged enum is told as the one that holds it,
/// since serde buffers what it reads of one.
///
/// ```
/// use lunarlight_json::strict::unread_member;
/// use serde::Deserialize;
///
/// #[derive(Deserialize)]
/// struct Branch {
///     name: String,
///     commit: Commit,
/// }
///
/// #[derive(Deserialize)]
/// struct Commit {
///     sha: String,
/// }
///
/// let read = |text: &str| unread_member::<Branch>(text.as_bytes());
/// assert_eq!(read(r#"{"name": "main", "commit": {"sha": 7}}"#), Some("sha"));
/// assert_eq!(read(r#"{"name": "main", "commit": {}}"#), Some("sha"));
/// assert_eq!(read(r#"{"name": "main", "commit": "s3cret"}"#), Some("commit"));
/// assert_eq!(read("[]"), None);
/// ```
#[must_use]
pub fn unread_member<T: DeserializeOwned>(bytes: &[u8]) -> Option<&'static str> {
    // A text that is no JSON is refused for that, whatever was read of it
    // before the reader came to where it is none.
    serde_json::from_slice::<IgnoredAny>(bytes).ok()?;
    let trail = Trail::default();
    let mut read = serde_json::Deserializer::from_slice(bytes);
    let told = Told {
        trail: Some(&trail),
        key: false,
    };
    let refused = T::deserialize(Strict {
        inner: &mut read,
        told,
    })
    .err()?;
    trail.stopped(&refused.to_string())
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

/// Why [`unique`], [`from_slice`], [`from_str`] or [`from_value`] did not
/// read a text. Neither holds a part of the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ReadError {
    /// The bounded reader refused it, as [`parse_unique`] says: it is
    /// longer or deeper than the limits allow, is no JSON, or has an
    /// object that names a key twice.
    Json(Error),
    /// serde did not read it: it is not the type asked for, nests 128
    /// arrays and objects or more, which `serde_json` refuses, holds a
    /// number past the largest double where a number is read, or starts
    /// with a byte order mark that is refused. Read by [`from_slice`] or
    /// [`from_str`], it may also be no JSON at all.
    Unfit {
        /// The line `serde_json` stopped on, the first being 1, or 0 for a
        /// value read from no text. A line ends at `\n` alone.
        line: usize,
        /// How many bytes into that line it stopped, the first being 1, or
        /// 0 for a value read from no text.
        column: usize,
        /// The member of the type it stopped at, by the name the type gives
        /// it, as [`unread_member`] names one: never a key of the text.
        member: Option<&'static str>,
    },
}

impl ReadError {
    /// Where serde stopped, as `refused` says, at `member`. serde's own
    /// words, which quote the text, are not kept.
    fn unfit(refused: &serde_json::Error, member: Option<&'static str>) -> Self {
        Self::Unfit {
            line: refused.line(),
            column: refused.column(),
            member,
        }
    }

    /// Its word, in `snake_case`: what a caller logs and matches on. The
    /// word of the bounded reader's kind, as [`Kind::name`]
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

    /// The member of the type serde stopped at, by the name the type gives
    /// it: None where the bounded reader refused the text, or where no
    /// member of a struct is at fault.
    #[must_use]
    pub const fn member(&self) -> Option<&'static str> {
        match self {
            Self::Json(_) => None,
            Self::Unfit { member, .. } => *member,
        }
    }
}

/// The bounded reader's own words, or where serde stopped: never what the
/// text holds there, which may be a credential.
impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => fmt::Display::fmt(error, f),
            Self::Unfit { line, column, .. } => {
                fmt::Display::fmt(&messages::placed_unfit(*line, *column), f)
            }
        }
    }
}

/// The message the bounded reader's error is, or the one of where serde
/// stopped, for whoever puts it into another language.
impl Says for ReadError {
    fn said(&self) -> Said<'_> {
        match self {
            Self::Json(error) => error.said(),
            Self::Unfit { line, column, .. } => messages::placed_unfit(*line, *column).into(),
        }
    }
}

impl std::error::Error for ReadError {}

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
/// use lunarlight_json::strict::{Mark, ReadError, unique};
/// use lunarlight_json::{Kind, Limits};
/// use serde_json::{Value, json};
///
/// let read: Value = unique(r#"{"aud": "a"}"#, Limits::default(), Mark::Refused)?;
/// assert_eq!(read, json!({ "aud": "a" }));
///
/// let twice = r#"{"aud": "a", "aud": "b"}"#;
/// let refused = unique::<Value>(twice, Limits::default(), Mark::Refused);
/// assert!(matches!(refused, Err(ReadError::Json(error)) if error.reason() == Kind::Repeated));
/// # Ok::<(), ReadError>(())
/// ```
///
/// # Errors
///
/// [`ReadError::Json`] where [`parse_unique`] refuses `text` within `limits`,
/// with its error; and [`ReadError::Unfit`] where serde does not read what it
/// let through, as [`from_str`] says.
pub fn unique<T: DeserializeOwned>(text: &str, limits: Limits, mark: Mark) -> Result<T, ReadError> {
    parse_unique(text, &Options::new().limits(limits)).map_err(ReadError::Json)?;
    let value = match mark {
        Mark::Refused => text,
        Mark::Passed => text.strip_prefix('\u{feff}').unwrap_or(text),
    };
    from_str(value)
}

/// `bytes` read whole as `T`, as [`unique`] reads a text, however many they
/// are: for a body, a token's payload or a key set whose bytes the caller
/// bounded before, by a limit of its own. How deep is the default of
/// [`Limits`], past which `serde_json` reads nothing either.
///
/// # Errors
///
/// [`ReadError::Json`] of [`Kind::Unexpected`] at the first byte that is no
/// part of a UTF-8 character, as JSON is written in UTF-8; and as
/// [`unique`] for the text.
pub fn unique_bounded<T: DeserializeOwned>(bytes: &[u8], mark: Mark) -> Result<T, ReadError> {
    let text = std::str::from_utf8(bytes).map_err(|wrong| {
        ReadError::Json(Error::in_bytes(
            Kind::Unexpected,
            bytes,
            wrong.valid_up_to(),
        ))
    })?;
    unique(text, Limits::default().bytes(bytes.len()), mark)
}

/// A deserializer that reads what the one it wraps reads, and gives a
/// struct only an object.
///
/// A struct is read as a map, so an array where one is asked for is refused
/// as the wrapped deserializer refuses an array for a map; and every value
/// within, a field's, an item's or a variant's, is read through `Strict`
/// again.
#[derive(Debug)]
pub struct Strict<'t, D> {
    inner: D,
    told: Told<'t>,
}

impl<D> Strict<'_, D> {
    /// What `inner` reads, each struct from an object alone.
    #[must_use]
    pub const fn new(inner: D) -> Self {
        Self {
            inner,
            told: Told::UNTOLD,
        }
    }
}

/// Where a read stands, for [`unread_member`] to say where it stopped: the
/// member of a struct it is within, and the members of the struct it is
/// reading, by the names their type gives them and never by a key of the
/// text.
#[derive(Debug, Default)]
struct Trail {
    at: Cell<Option<&'static str>>,
    fields: Cell<&'static [&'static str]>,
}

impl Trail {
    /// The member the read stopped at, where it was refused with `said`: the
    /// one serde says is missing, which it names as the type does, or the
    /// one it was within.
    fn stopped(&self, said: &str) -> Option<&'static str> {
        said.strip_prefix("missing field `")
            .and_then(|rest| rest.split_once('`'))
            .and_then(|(name, _)| self.named(name))
            .or_else(|| self.at.get())
    }

    /// The member of the struct being read that `key` names.
    fn named(&self, key: &str) -> Option<&'static str> {
        self.fields.get().iter().copied().find(|name| *name == key)
    }
}

/// The trail a read keeps, where one is kept, and whether what is read is a
/// key.
#[derive(Debug, Clone, Copy)]
struct Told<'t> {
    trail: Option<&'t Trail>,
    key: bool,
}

impl Told<'_> {
    /// A read that keeps no trail.
    const UNTOLD: Self = Self {
        trail: None,
        key: false,
    };

    /// The same trail, of what is or is not a key.
    const fn of_key(self, key: bool) -> Self {
        Self { key, ..self }
    }

    /// An object is read next, a struct's of the members `fields`, or none
    /// of a struct's.
    fn enters(self, fields: &'static [&'static str]) {
        if let (Some(trail), false) = (self.trail, self.key) {
            trail.fields.set(fields);
        }
    }

    /// `text` is read: where it is a key that names a member of the struct
    /// being read, the read is within that member.
    fn reads(self, text: &str) {
        if let (Some(trail), true) = (self.trail, self.key)
            && let Some(name) = trail.named(text)
        {
            trail.at.set(Some(name));
        }
    }
}

impl<'de, D: Deserializer<'de>> Deserializer<'de> for Strict<'_, D> {
    type Error = D::Error;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, D::Error> {
        self.told.enters(&[]);
        self.inner.deserialize_any(Within(visitor, self.told))
    }

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, D::Error> {
        self.told.enters(fields);
        self.inner.deserialize_map(Within(visitor, self.told))
    }

    fn deserialize_map<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, D::Error> {
        self.told.enters(&[]);
        self.inner.deserialize_map(Within(visitor, self.told))
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, D::Error> {
        self.inner.deserialize_option(Within(visitor, self.told))
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        name: &'static str,
        visitor: V,
    ) -> Result<V::Value, D::Error> {
        self.inner
            .deserialize_newtype_struct(name, Within(visitor, self.told))
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        name: &'static str,
        variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, D::Error> {
        self.inner
            .deserialize_enum(name, variants, Within(visitor, self.told))
    }

    fn deserialize_ignored_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, D::Error> {
        self.inner.deserialize_ignored_any(visitor)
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
struct Within<'t, V>(V, Told<'t>);

impl<'de, V: Visitor<'de>> Visitor<'de> for Within<'_, V> {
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
        self.1.reads(value);
        self.0.visit_str(value)
    }

    fn visit_borrowed_str<E: serde::de::Error>(self, value: &'de str) -> Result<V::Value, E> {
        self.1.reads(value);
        self.0.visit_borrowed_str(value)
    }

    fn visit_string<E: serde::de::Error>(self, value: String) -> Result<V::Value, E> {
        self.1.reads(&value);
        self.0.visit_string(value)
    }

    fn visit_unit<E: serde::de::Error>(self) -> Result<V::Value, E> {
        self.0.visit_unit()
    }

    fn visit_none<E: serde::de::Error>(self) -> Result<V::Value, E> {
        self.0.visit_none()
    }

    fn visit_some<D: Deserializer<'de>>(self, value: D) -> Result<V::Value, D::Error> {
        self.0.visit_some(Strict {
            inner: value,
            told: self.1,
        })
    }

    fn visit_newtype_struct<D: Deserializer<'de>>(self, value: D) -> Result<V::Value, D::Error> {
        self.0.visit_newtype_struct(Strict {
            inner: value,
            told: self.1,
        })
    }

    fn visit_seq<A: SeqAccess<'de>>(self, items: A) -> Result<V::Value, A::Error> {
        self.0.visit_seq(Within(items, self.1))
    }

    fn visit_map<A: MapAccess<'de>>(self, members: A) -> Result<V::Value, A::Error> {
        self.0.visit_map(Members::of(members, self.1))
    }

    fn visit_enum<A: EnumAccess<'de>>(self, data: A) -> Result<V::Value, A::Error> {
        self.0.visit_enum(Within(data, self.1))
    }
}

/// A seed that reads what the one it wraps reads, through [`Strict`].
struct Seed<'t, S>(S, Told<'t>);

impl<'de, S: DeserializeSeed<'de>> DeserializeSeed<'de> for Seed<'_, S> {
    type Value = S::Value;

    fn deserialize<D: Deserializer<'de>>(self, value: D) -> Result<S::Value, D::Error> {
        self.0.deserialize(Strict {
            inner: value,
            told: self.1,
        })
    }
}

impl<'de, A: SeqAccess<'de>> SeqAccess<'de> for Within<'_, A> {
    type Error = A::Error;

    fn next_element_seed<T: DeserializeSeed<'de>>(
        &mut self,
        seed: T,
    ) -> Result<Option<T::Value>, A::Error> {
        self.0.next_element_seed(Seed(seed, self.1))
    }
}

/// The members of an object, each value read through [`Strict`], and the
/// trail set back to where the object is as each member ends: the member the
/// object is within, and its own members.
struct Members<'t, A> {
    inner: A,
    told: Told<'t>,
    at: Option<&'static str>,
    fields: &'static [&'static str],
}

impl<'t, A> Members<'t, A> {
    /// The members `inner` reads, of the object the trail has entered.
    fn of(inner: A, told: Told<'t>) -> Self {
        Self {
            inner,
            told,
            at: told.trail.and_then(|trail| trail.at.get()),
            fields: told
                .trail
                .map(|trail| trail.fields.get())
                .unwrap_or_default(),
        }
    }
}

impl<'de, A: MapAccess<'de>> MapAccess<'de> for Members<'_, A> {
    type Error = A::Error;

    fn next_key_seed<K: DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, A::Error> {
        if let Some(trail) = self.told.trail {
            trail.at.set(self.at);
            trail.fields.set(self.fields);
        }
        self.inner.next_key_seed(Seed(seed, self.told.of_key(true)))
    }

    fn next_value_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<T::Value, A::Error> {
        self.inner
            .next_value_seed(Seed(seed, self.told.of_key(false)))
    }
}

impl<'de, 't, A: EnumAccess<'de>> EnumAccess<'de> for Within<'t, A> {
    type Error = A::Error;
    type Variant = Within<'t, A::Variant>;

    fn variant_seed<T: DeserializeSeed<'de>>(
        self,
        seed: T,
    ) -> Result<(T::Value, Within<'t, A::Variant>), A::Error> {
        self.0
            .variant_seed(Seed(seed, self.1))
            .map(|(variant, data)| (variant, Within(data, self.1)))
    }
}

impl<'de, A: VariantAccess<'de>> VariantAccess<'de> for Within<'_, A> {
    type Error = A::Error;

    fn unit_variant(self) -> Result<(), A::Error> {
        self.0.unit_variant()
    }

    fn newtype_variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> Result<T::Value, A::Error> {
        self.0.newtype_variant_seed(Seed(seed, self.1))
    }

    fn tuple_variant<V: Visitor<'de>>(self, len: usize, visitor: V) -> Result<V::Value, A::Error> {
        self.0.tuple_variant(len, Within(visitor, self.1))
    }

    fn struct_variant<V: Visitor<'de>>(
        self,
        _fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, A::Error> {
        // A struct variant is read as a map, as a struct is.
        self.0.newtype_variant_seed(Seed(Variant(visitor), self.1))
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
