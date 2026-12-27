//! A language tag written and read through serde, as the text it is.

use std::fmt;

use serde::de::{Deserialize, Deserializer, Error, Visitor};
use serde::ser::{Serialize, Serializer};

use crate::Tag;

/// A tag is its text, so it is the key of a map in a format whose keys are
/// text, as JSON's are.
impl Serialize for Tag {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

/// A tag is read as [`str::parse`] reads one, in any case, and written as
/// the RFC recommends. So two keys of one map that differ in case alone are
/// one tag, and the map decides what becomes of the first.
impl<'de> Deserialize<'de> for Tag {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_str(Text)
    }
}

/// What reads a tag's text where the format has it. A tag is refused here,
/// and not once its text has been handed back, as a parser knows the line
/// and the column of a value only while it reads it.
struct Text;

impl Visitor<'_> for Text {
    type Value = Tag;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a language tag, such as nl-BE")
    }

    fn visit_str<E: Error>(self, text: &str) -> Result<Tag, E> {
        text.parse().map_err(E::custom)
    }
}
