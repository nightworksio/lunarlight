//! What a client in Rust checks a body's numbers with, before it writes
//! the body: the text of its serializer, which `finite.rs` holds where an
//! operation sends a body.

/// The checker of a body's numbers, which `serde_json` would write as
/// `null` where one is not finite.
pub(super) const FINITE: &str = r#"/// What a body is checked with before it is written: a number that is not
/// finite is refused, as JSON has no way to write one and `serde_json`
/// writes `null` in its place.
#[derive(Clone, Copy)]
pub(super) struct FiniteBody;

impl FiniteBody {
    fn number(value: f64) -> Result<(), ::serde_json::Error> {
        if value.is_finite() {
            Ok(())
        } else {
            Err(<::serde_json::Error as ::serde::ser::Error>::custom(
                "a number of the body is not finite",
            ))
        }
    }
}

impl ::serde::Serializer for FiniteBody {
    type Ok = ();
    type Error = ::serde_json::Error;
    type SerializeSeq = Self;
    type SerializeTuple = Self;
    type SerializeTupleStruct = Self;
    type SerializeTupleVariant = Self;
    type SerializeMap = Self;
    type SerializeStruct = Self;
    type SerializeStructVariant = Self;

    fn serialize_bool(self, _: bool) -> Result<(), Self::Error> {
        Ok(())
    }
    fn serialize_i8(self, _: i8) -> Result<(), Self::Error> {
        Ok(())
    }
    fn serialize_i16(self, _: i16) -> Result<(), Self::Error> {
        Ok(())
    }
    fn serialize_i32(self, _: i32) -> Result<(), Self::Error> {
        Ok(())
    }
    fn serialize_i64(self, _: i64) -> Result<(), Self::Error> {
        Ok(())
    }
    fn serialize_u8(self, _: u8) -> Result<(), Self::Error> {
        Ok(())
    }
    fn serialize_u16(self, _: u16) -> Result<(), Self::Error> {
        Ok(())
    }
    fn serialize_u32(self, _: u32) -> Result<(), Self::Error> {
        Ok(())
    }
    fn serialize_u64(self, _: u64) -> Result<(), Self::Error> {
        Ok(())
    }
    fn serialize_f32(self, value: f32) -> Result<(), Self::Error> {
        Self::number(f64::from(value))
    }
    fn serialize_f64(self, value: f64) -> Result<(), Self::Error> {
        Self::number(value)
    }
    fn serialize_char(self, _: char) -> Result<(), Self::Error> {
        Ok(())
    }
    fn serialize_str(self, _: &str) -> Result<(), Self::Error> {
        Ok(())
    }
    fn serialize_bytes(self, _: &[u8]) -> Result<(), Self::Error> {
        Ok(())
    }
    fn serialize_none(self) -> Result<(), Self::Error> {
        Ok(())
    }
    fn serialize_some<T: ?Sized + ::serde::Serialize>(self, value: &T) -> Result<(), Self::Error> {
        value.serialize(self)
    }
    fn serialize_unit(self) -> Result<(), Self::Error> {
        Ok(())
    }
    fn serialize_unit_struct(self, _: &'static str) -> Result<(), Self::Error> {
        Ok(())
    }
    fn serialize_unit_variant(self, _: &'static str, _: u32, _: &'static str) -> Result<(), Self::Error> {
        Ok(())
    }
    fn serialize_newtype_struct<T: ?Sized + ::serde::Serialize>(self, _: &'static str, value: &T) -> Result<(), Self::Error> {
        value.serialize(self)
    }
    fn serialize_newtype_variant<T: ?Sized + ::serde::Serialize>(self, _: &'static str, _: u32, _: &'static str, value: &T) -> Result<(), Self::Error> {
        value.serialize(self)
    }
    fn serialize_seq(self, _: Option<usize>) -> Result<Self, Self::Error> {
        Ok(self)
    }
    fn serialize_tuple(self, _: usize) -> Result<Self, Self::Error> {
        Ok(self)
    }
    fn serialize_tuple_struct(self, _: &'static str, _: usize) -> Result<Self, Self::Error> {
        Ok(self)
    }
    fn serialize_tuple_variant(self, _: &'static str, _: u32, _: &'static str, _: usize) -> Result<Self, Self::Error> {
        Ok(self)
    }
    fn serialize_map(self, _: Option<usize>) -> Result<Self, Self::Error> {
        Ok(self)
    }
    fn serialize_struct(self, _: &'static str, _: usize) -> Result<Self, Self::Error> {
        Ok(self)
    }
    fn serialize_struct_variant(self, _: &'static str, _: u32, _: &'static str, _: usize) -> Result<Self, Self::Error> {
        Ok(self)
    }
}

impl ::serde::ser::SerializeSeq for FiniteBody {
    type Ok = ();
    type Error = ::serde_json::Error;

    fn serialize_element<T: ?Sized + ::serde::Serialize>(&mut self, value: &T) -> Result<(), Self::Error> {
        value.serialize(*self)
    }
    fn end(self) -> Result<(), Self::Error> {
        Ok(())
    }
}

impl ::serde::ser::SerializeTuple for FiniteBody {
    type Ok = ();
    type Error = ::serde_json::Error;

    fn serialize_element<T: ?Sized + ::serde::Serialize>(&mut self, value: &T) -> Result<(), Self::Error> {
        value.serialize(*self)
    }
    fn end(self) -> Result<(), Self::Error> {
        Ok(())
    }
}

impl ::serde::ser::SerializeTupleStruct for FiniteBody {
    type Ok = ();
    type Error = ::serde_json::Error;

    fn serialize_field<T: ?Sized + ::serde::Serialize>(&mut self, value: &T) -> Result<(), Self::Error> {
        value.serialize(*self)
    }
    fn end(self) -> Result<(), Self::Error> {
        Ok(())
    }
}

impl ::serde::ser::SerializeTupleVariant for FiniteBody {
    type Ok = ();
    type Error = ::serde_json::Error;

    fn serialize_field<T: ?Sized + ::serde::Serialize>(&mut self, value: &T) -> Result<(), Self::Error> {
        value.serialize(*self)
    }
    fn end(self) -> Result<(), Self::Error> {
        Ok(())
    }
}

impl ::serde::ser::SerializeMap for FiniteBody {
    type Ok = ();
    type Error = ::serde_json::Error;

    fn serialize_key<T: ?Sized + ::serde::Serialize>(&mut self, key: &T) -> Result<(), Self::Error> {
        key.serialize(*self)
    }
    fn serialize_value<T: ?Sized + ::serde::Serialize>(&mut self, value: &T) -> Result<(), Self::Error> {
        value.serialize(*self)
    }
    fn end(self) -> Result<(), Self::Error> {
        Ok(())
    }
}

impl ::serde::ser::SerializeStruct for FiniteBody {
    type Ok = ();
    type Error = ::serde_json::Error;

    fn serialize_field<T: ?Sized + ::serde::Serialize>(&mut self, _: &'static str, value: &T) -> Result<(), Self::Error> {
        value.serialize(*self)
    }
    fn end(self) -> Result<(), Self::Error> {
        Ok(())
    }
}

impl ::serde::ser::SerializeStructVariant for FiniteBody {
    type Ok = ();
    type Error = ::serde_json::Error;

    fn serialize_field<T: ?Sized + ::serde::Serialize>(&mut self, _: &'static str, value: &T) -> Result<(), Self::Error> {
        value.serialize(*self)
    }
    fn end(self) -> Result<(), Self::Error> {
        Ok(())
    }
}"#;
