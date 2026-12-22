//! A form's fields read into a type of the application's, through serde.
//!
//! A form is names and values of text, so a type is read from it by what
//! it asks for: a number from the digits of a value, a list from every
//! value of a name. Nothing a value holds is said of a field that is not
//! what the type reads, as it may be a password: the refusal names the
//! field alone, and only where the type itself names it.

use std::fmt;
use std::str::FromStr;

use lunarlight_http::Form;
use serde::de::value::StrDeserializer;
use serde::de::{self, DeserializeSeed, IntoDeserializer, MapAccess, SeqAccess, Visitor};
use serde::forward_to_deserialize_any;

/// A form that is not the fields a type reads: the field it first differs
/// at, where the type names it, and nothing a value holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Unfit(pub(super) Option<&'static str>);

impl fmt::Display for Unfit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the form's fields are not the ones read")
    }
}

impl std::error::Error for Unfit {}

/// What serde says of a value is dropped, as it quotes the value; the
/// name of a field is kept where it is the type's own.
impl de::Error for Unfit {
    fn custom<T: fmt::Display>(_: T) -> Self {
        Self(None)
    }

    fn missing_field(field: &'static str) -> Self {
        Self(Some(field))
    }
}

/// The fields of a form, each name once with every value it is given, in
/// the order the names first appear.
pub(super) struct Fields<'f>(Vec<(&'f str, Vec<&'f str>)>);

impl<'f> Fields<'f> {
    /// The fields of `form`.
    pub(super) fn of(form: &'f Form) -> Self {
        let mut named: Vec<(&str, Vec<&str>)> = Vec::new();
        for (name, value) in form.fields() {
            let value = value.expose().as_str();
            match named.iter_mut().find(|(held, _)| *held == name) {
                Some((_, values)) => values.push(value),
                None => named.push((name, vec![value])),
            }
        }
        Self(named)
    }

    /// The fields as a map serde walks, which names the fields `known` as
    /// the type that reads them does.
    fn entries(self, known: &'static [&'static str]) -> Entries<'f> {
        Entries {
            fields: self.0.into_iter(),
            known,
            held: (None, Vec::new()),
        }
    }
}

/// A form is read as a struct or a map, and as nothing else: it has names.
impl<'de> de::Deserializer<'de> for Fields<'_> {
    type Error = Unfit;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Unfit> {
        visitor.visit_map(self.entries(&[]))
    }

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Unfit> {
        visitor.visit_map(self.entries(fields))
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        visitor: V,
    ) -> Result<V::Value, Unfit> {
        visitor.visit_newtype_struct(self)
    }

    forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf option unit unit_struct seq tuple tuple_struct map enum
        identifier ignored_any
    }
}

/// The fields of a form, a name and then its values at a time.
struct Entries<'f> {
    fields: std::vec::IntoIter<(&'f str, Vec<&'f str>)>,
    known: &'static [&'static str],
    /// The values of the name last handed over, and that name where the
    /// type names it.
    held: (Option<&'static str>, Vec<&'f str>),
}

impl<'de> MapAccess<'de> for Entries<'_> {
    type Error = Unfit;

    fn next_key_seed<K: DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, Unfit> {
        let Some((name, values)) = self.fields.next() else {
            return Ok(None);
        };
        let known = self.known.iter().copied().find(|known| *known == name);
        self.held = (known, values);
        let name: StrDeserializer<'_, Unfit> = name.into_deserializer();
        seed.deserialize(name).map(Some)
    }

    fn next_value_seed<S: DeserializeSeed<'de>>(&mut self, seed: S) -> Result<S::Value, Unfit> {
        let (known, values) = std::mem::take(&mut self.held);
        seed.deserialize(Values(values)).map_err(|_| Unfit(known))
    }
}

/// Every value a form gives one name, in order.
struct Values<'f>(Vec<&'f str>);

impl<'f> Values<'f> {
    /// The one value, where the name is given once: of two, which is meant
    /// cannot be told.
    fn one(&self) -> Result<&'f str, Unfit> {
        match self.0.as_slice() {
            [one] => Ok(*one),
            _ => Err(Unfit(None)),
        }
    }

    /// The one value, read as a `T` reads its text.
    fn parsed<T: FromStr>(&self) -> Result<T, Unfit> {
        self.one()?.parse().map_err(|_| Unfit(None))
    }
}

/// Makes each `$method` read the one value as the number `$visit` takes.
macro_rules! whole_numbers {
    ($($method:ident => $visit:ident),+ $(,)?) => {
        $(
            fn $method<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Unfit> {
                visitor.$visit(self.parsed()?)
            }
        )+
    };
}

impl<'de> de::Deserializer<'de> for Values<'_> {
    type Error = Unfit;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Unfit> {
        visitor.visit_str(self.one()?)
    }

    /// `true` and `false`, and `on`, which is what a browser sends for a
    /// ticked checkbox that names no value of its own. One left unticked
    /// is not sent at all.
    fn deserialize_bool<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Unfit> {
        match self.one()? {
            "true" | "on" => visitor.visit_bool(true),
            "false" => visitor.visit_bool(false),
            _ => Err(Unfit(None)),
        }
    }

    whole_numbers! {
        deserialize_i8 => visit_i8,
        deserialize_i16 => visit_i16,
        deserialize_i32 => visit_i32,
        deserialize_i64 => visit_i64,
        deserialize_i128 => visit_i128,
        deserialize_u8 => visit_u8,
        deserialize_u16 => visit_u16,
        deserialize_u32 => visit_u32,
        deserialize_u64 => visit_u64,
        deserialize_u128 => visit_u128,
    }

    /// A number that is one: `NaN` and the infinities are refused, and so
    /// is a number past what the type holds, which Rust reads as infinite.
    fn deserialize_f32<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Unfit> {
        let number: f32 = self.parsed()?;
        if number.is_finite() {
            visitor.visit_f32(number)
        } else {
            Err(Unfit(None))
        }
    }

    /// As an `f32` is read.
    fn deserialize_f64<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Unfit> {
        let number: f64 = self.parsed()?;
        if number.is_finite() {
            visitor.visit_f64(number)
        } else {
            Err(Unfit(None))
        }
    }

    /// A field left blank is none: a browser sends every text input of a
    /// form, an empty one as a name with no value.
    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Unfit> {
        if self.0 == [""] {
            visitor.visit_none()
        } else {
            visitor.visit_some(self)
        }
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        visitor: V,
    ) -> Result<V::Value, Unfit> {
        visitor.visit_newtype_struct(self)
    }

    /// Every value of the name, in order: a list is a name given once for
    /// each of its members.
    fn deserialize_seq<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Unfit> {
        visitor.visit_seq(Each(self.0.into_iter()))
    }

    /// As many values as the tuple has members, and no more: serde reads
    /// the members it asks for and would pass over a value after them.
    fn deserialize_tuple<V: Visitor<'de>>(
        self,
        members: usize,
        visitor: V,
    ) -> Result<V::Value, Unfit> {
        if self.0.len() == members {
            self.deserialize_seq(visitor)
        } else {
            Err(Unfit(None))
        }
    }

    fn deserialize_tuple_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        members: usize,
        visitor: V,
    ) -> Result<V::Value, Unfit> {
        self.deserialize_tuple(members, visitor)
    }

    /// One of an enum's variants that hold nothing, by its name.
    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Unfit> {
        let variant: StrDeserializer<'_, Unfit> = self.one()?.into_deserializer();
        visitor.visit_enum(variant)
    }

    /// A field the type does not read is passed over, however often it is
    /// given.
    fn deserialize_ignored_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Unfit> {
        visitor.visit_unit()
    }

    forward_to_deserialize_any! {
        char str string bytes byte_buf unit unit_struct map struct identifier
    }
}

/// The values of one name, each read as a member of a list.
struct Each<'f>(std::vec::IntoIter<&'f str>);

impl<'de> SeqAccess<'de> for Each<'_> {
    type Error = Unfit;

    fn next_element_seed<S: DeserializeSeed<'de>>(
        &mut self,
        seed: S,
    ) -> Result<Option<S::Value>, Unfit> {
        self.0
            .next()
            .map(|value| seed.deserialize(Values(vec![value])))
            .transpose()
    }
}
