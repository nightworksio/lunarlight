//! A request read from a JSON object alone.
//!
//! serde reads a struct from a list as well, by the place of each field: a
//! struct whose every field may be left out would read `[]` as `{}`, and an
//! event's parts would be read from `["1", "/orders", "placed"]`, by a rule
//! no host is told of. A request of the wrong shape is refused instead.

use std::fmt;
use std::marker::PhantomData;

use serde::de::value::MapAccessDeserializer;
use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer};

#[cfg(any(
    test,
    feature = "cassette",
    feature = "cloudevents",
    feature = "egress",
    feature = "hls",
    feature = "http",
    feature = "messageformat",
    feature = "redact",
    feature = "schedule",
    feature = "session"
))]
use crate::failure::{Failure, read};

/// The request `json` holds, read as `T` from a JSON object alone.
#[cfg(any(
    test,
    feature = "cassette",
    feature = "cloudevents",
    feature = "egress",
    feature = "hls",
    feature = "http",
    feature = "messageformat",
    feature = "redact",
    feature = "schedule",
    feature = "session"
))]
pub(crate) fn read_object<'a, T: Deserialize<'a>>(json: &'a str) -> Result<T, Failure> {
    read(json).map(|Object(held)| held)
}

/// A `T` that is written as a JSON object, and as nothing else.
#[derive(Default)]
pub(crate) struct Object<T>(pub(crate) T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(Members(PhantomData))
    }
}

/// What reads the members of an object as a `T`.
struct Members<T>(PhantomData<T>);

impl<'de, T: Deserialize<'de>> Visitor<'de> for Members<T> {
    type Value = Object<T>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("an object")
    }

    fn visit_map<A: MapAccess<'de>>(self, members: A) -> Result<Object<T>, A::Error> {
        T::deserialize(MapAccessDeserializer::new(members)).map(Object)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Deserialize, PartialEq)]
    #[serde(deny_unknown_fields)]
    struct Pair {
        one: u8,
        #[serde(default)]
        two: u8,
    }

    #[test]
    fn a_request_is_an_object_that_names_each_member_once() {
        assert_eq!(
            read_object(r#"{"one":1,"two":2}"#),
            Ok(Pair { one: 1, two: 2 })
        );
        assert_eq!(read_object(r#"{"one":1}"#), Ok(Pair { one: 1, two: 0 }));
        for refused in [
            "[1,2]",
            "[1]",
            "1",
            "null",
            "{}",
            r#"{"one":1,"three":3}"#,
            r#"{"one":1,"one":2}"#,
        ] {
            let failure = read_object::<Pair>(refused).unwrap_err();
            assert_eq!(failure.kind, Failure::REQUEST, "{refused}");
        }
    }

    #[test]
    fn what_is_no_object_is_told_what_was_expected() {
        let error = serde_json::from_str::<Object<Pair>>("[1,2]").err().unwrap();
        let said = error.to_string();
        let expected = "invalid type: sequence, expected an object";
        assert!(said.starts_with(expected), "{said}");
    }
}
