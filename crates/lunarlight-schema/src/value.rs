//! A value read for checking: what it says, and where it stands.
//!
//! A check asks the same value many times, from many schemas, so it is
//! read once out of `json`'s tree into one of its own, with its numbers as
//! decimals and each member that a later one of the same key hides left
//! out, as every reader that keeps one of two keeps the later.

use std::fmt;
use std::ops::Range;

use lunarlight_json::{Node, Value as Read};

use crate::number::Decimal;

/// A value, and the bytes it stands at.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Json {
    pub(crate) span: Range<usize>,
    pub(crate) value: Value,
}

/// What a value says.
#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Value {
    Null,
    Bool(bool),
    /// A number as the decimal it is, and as it is written.
    Number(Decimal, String),
    String(String),
    Array(Vec<Json>),
    Object(Members),
}

/// The members of an object, in the order they are written, and their
/// places among them in the order of their keys' bytes, which a key is
/// looked up in by halves: a value of many members held to a schema of
/// many names is checked in time that grows with the log of how many
/// members it has, and not with how many.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Members {
    pub(crate) list: Vec<Member>,
    by_key: Vec<usize>,
}

impl Members {
    fn of(list: Vec<Member>) -> Self {
        let mut by_key: Vec<usize> = (0..list.len()).collect();
        by_key.sort_by(|one, other| {
            let key = |at: &usize| list.get(*at).map_or("", |member| member.key.as_str());
            key(one).cmp(key(other))
        });
        Self { list, by_key }
    }

    /// The value of the member with `key`.
    pub(crate) fn get(&self, key: &str) -> Option<&Json> {
        let key_at = |at: &usize| self.list.get(*at).map_or("", |member| member.key.as_str());
        let at = self
            .by_key
            .binary_search_by(|at| key_at(at).cmp(key))
            .ok()?;
        let place = self.by_key.get(at)?;
        self.list.get(*place).map(|member| &member.value)
    }
}

/// A member of an object: its key, where the key stands, and its value.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Member {
    pub(crate) key: String,
    pub(crate) key_span: Range<usize>,
    pub(crate) value: Json,
}

impl Json {
    /// The value `node` is, with everything in it. It calls itself once for
    /// each level, and `json` has read no deeper than the limits.
    pub(crate) fn of(node: Node<'_>) -> Self {
        let value = match node.value() {
            Read::Null => Value::Null,
            Read::Bool(value) => Value::Bool(value),
            // `json` reads no number without a digit, so this is never zero
            // for want of one.
            Read::Number(written) => Value::Number(
                Decimal::read(written).unwrap_or_else(Decimal::zero),
                written.to_owned(),
            ),
            Read::String(text) => Value::String(text.to_owned()),
            Read::Array(array) => Value::Array(array.items().map(Self::of).collect()),
            Read::Object(object) => Value::Object(Members::of(
                object
                    .members()
                    .filter(|member| !member.is_shadowed())
                    .map(|member| Member {
                        key: member.name().to_owned(),
                        key_span: member.key().map_or(0..0, |key| key.span()),
                        value: Self::of(member),
                    })
                    .collect(),
            )),
        };
        Self {
            span: node.span(),
            value,
        }
    }

    /// The name of its type, as `type` names it: an integer is a
    /// `number` here, and `type` asks [`Decimal::is_integer`] apart.
    pub(crate) const fn kind(&self) -> &'static str {
        match self.value {
            Value::Null => "null",
            Value::Bool(_) => "boolean",
            Value::Number(..) => "number",
            Value::String(_) => "string",
            Value::Array(_) => "array",
            Value::Object(_) => "object",
        }
    }

    /// The value of the member of an object with `key`.
    pub(crate) fn member(&self, key: &str) -> Option<&Json> {
        match &self.value {
            Value::Object(members) => members.get(key),
            _ => None,
        }
    }
}

/// Its kind and its bytes' range, and not what it says: a value may hold a
/// credential.
impl fmt::Debug for Json {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Json")
            .field("kind", &self.kind())
            .field("span", &self.span)
            .finish_non_exhaustive()
    }
}

/// Whether `one` and `other` are equal as JSON Schema compares values:
/// numbers as numbers, so `1` is `1.0`, objects whatever the order of
/// their members, and arrays item by item. `spend` is asked once for each
/// pair of values compared, and stops the comparison where it refuses; a
/// member is found among the other's by its key at once, so each pair is
/// found in time that grows with the log of how many members there are.
pub(crate) fn equal<E>(
    one: &Json,
    other: &Json,
    spend: &mut impl FnMut() -> Result<(), E>,
) -> Result<bool, E> {
    spend()?;
    Ok(match (&one.value, &other.value) {
        (Value::Null, Value::Null) => true,
        (Value::Bool(one), Value::Bool(other)) => one == other,
        (Value::Number(one, _), Value::Number(other, _)) => one.compare(other).is_eq(),
        (Value::String(one), Value::String(other)) => one == other,
        (Value::Array(one), Value::Array(other)) => {
            if one.len() != other.len() {
                return Ok(false);
            }
            for (left, right) in one.iter().zip(other) {
                if !equal(left, right, spend)? {
                    return Ok(false);
                }
            }
            true
        }
        (Value::Object(one), Value::Object(other)) => {
            if one.list.len() != other.list.len() {
                return Ok(false);
            }
            for member in &one.list {
                let Some(theirs) = other.get(&member.key) else {
                    return Ok(false);
                };
                if !equal(&member.value, theirs, spend)? {
                    return Ok(false);
                }
            }
            true
        }
        _ => false,
    })
}

#[cfg(test)]
mod tests {
    use lunarlight_json::{Options, parse};

    use super::*;

    fn read(text: &str) -> Json {
        Json::of(parse(text, &Options::new()).unwrap().root())
    }

    fn same(one: &str, other: &str) -> bool {
        let mut asked = false;
        let answer = equal(&read(one), &read(other), &mut || {
            asked = true;
            Ok::<(), ()>(())
        });
        assert!(asked);
        answer.unwrap()
    }

    #[test]
    fn values_are_equal_as_json_schema_compares_them() {
        for (one, other) in [
            ("null", "null"),
            ("true", "true"),
            ("1", "1.0"),
            ("1e2", "100"),
            ("\"a\"", "\"\\u0061\""),
            ("[1, [2]]", "[1.0, [2e0]]"),
            ("{\"a\": 1, \"b\": 2}", "{\"b\": 2, \"a\": 1}"),
            ("{\"a\": 1, \"a\": 2}", "{\"a\": 2}"),
            ("{}", "{}"),
            ("[]", "[]"),
        ] {
            assert!(same(one, other), "{one} {other}");
        }
        for (one, other) in [
            ("null", "false"),
            ("true", "false"),
            ("0", "false"),
            ("1", "\"1\""),
            ("[1]", "[1, 1]"),
            ("[1, 2]", "[2, 1]"),
            ("{\"a\": 1}", "{\"a\": 1, \"b\": 1}"),
            ("{\"a\": 1}", "{\"b\": 1}"),
            ("{\"a\": 1}", "{\"a\": 2}"),
            ("[[1]]", "[[2]]"),
            ("[]", "{}"),
        ] {
            assert!(!same(one, other), "{one} {other}");
        }
    }

    #[test]
    fn a_refusal_to_spend_stops_the_comparison() {
        let mut left = 2;
        let answer = equal(&read("[1, 2, 3]"), &read("[1, 2, 3]"), &mut || {
            if left == 0 {
                return Err("spent");
            }
            left -= 1;
            Ok(())
        });
        assert_eq!(answer, Err("spent"));
    }

    #[test]
    fn a_value_knows_where_it_stands_and_its_members_by_key() {
        let value = read("{\"a\": [1], \"b\": 2, \"b\": \"x\"}");
        assert_eq!(value.span, 0..28);
        assert_eq!(value.kind(), "object");
        assert_eq!(value.member("a").map(|a| a.span.clone()), Some(6..9));
        assert_eq!(value.member("b").map(Json::kind), Some("string"));
        assert!(value.member("c").is_none());
        assert!(read("[]").member("a").is_none());
        // Keys are found by their bytes, whatever order they are written in.
        let text = "{\"z\": 1, \"\u{e9}\": 2, \"a\": 3, \"\u{1f409}\": 4, \"\": 5}";
        let many = read(text);
        for (key, at) in [
            ("z", 6),
            ("\u{e9}", 15),
            ("a", 23),
            ("\u{1f409}", 34),
            ("", 41),
        ] {
            assert_eq!(
                many.member(key).map(|found| found.span.start),
                Some(at),
                "{key}"
            );
        }
        assert!(many.member("b").is_none());
        assert!(matches!(
            &value.value,
            Value::Object(members)
                if members.list.len() == 2
                    && members.list.first().map(|a| a.key_span.clone()) == Some(1..4)
        ));
        assert_eq!(
            format!("{value:?}"),
            "Json { kind: \"object\", span: 0..28, .. }"
        );
        let kinds: Vec<&str> = ["null", "true", "1", "\"\"", "[]", "{}"]
            .into_iter()
            .map(|text| read(text).kind())
            .collect();
        assert_eq!(
            kinds,
            ["null", "boolean", "number", "string", "array", "object"]
        );
    }
}
