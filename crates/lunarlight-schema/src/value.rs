//! A value read for checking: what it says, and where it stands.
//!
//! A check asks the same value many times, from many schemas, so it is
//! read once out of `json`'s tree into one of its own, with its numbers as
//! decimals, its strings with how many characters they have, and each
//! member that a later one of the same key hides left out, as every reader
//! that keeps one of two keeps the later.

use std::fmt;
use std::ops::Range;
use std::sync::Arc;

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
    String(Text),
    Array(Vec<Json>),
    Object(Members),
}

/// A string, and how many characters it has.
///
/// The characters are counted once, as the string is read: a check asks
/// a string's length of many schemas and spends work by it, and counting
/// it again at each would be work that no limit sees. The text is shared,
/// so a key held as a string, as `propertyNames` holds it, is not copied.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Text {
    text: Arc<str>,
    characters: u64,
}

impl Text {
    /// `text`, its characters counted.
    pub(crate) fn of(text: &str) -> Self {
        Self {
            text: Arc::from(text),
            characters: characters(text),
        }
    }

    /// The text.
    pub(crate) fn as_str(&self) -> &str {
        &self.text
    }

    /// How many characters it has, each a code point, as JSON Schema
    /// counts a length.
    pub(crate) const fn characters(&self) -> u64 {
        self.characters
    }

    /// The work of looking it up or comparing it: its characters, and one
    /// for a string that has none, as a lookup is work whatever it finds.
    pub(crate) fn cost(&self) -> u64 {
        self.characters.max(1)
    }
}

/// How many characters `text` has, each a code point.
pub(crate) fn characters(text: &str) -> u64 {
    u64::try_from(text.chars().count()).unwrap_or(u64::MAX)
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
    pub(crate) key: Text,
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
            Read::String(text) => Value::String(Text::of(text)),
            Read::Array(array) => Value::Array(array.items().map(Self::of).collect()),
            Read::Object(object) => Value::Object(Members::of(
                object
                    .members()
                    .filter(|member| !member.is_shadowed())
                    .map(|member| Member {
                        key: Text::of(member.name()),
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
/// their members, and arrays item by item.
///
/// `spend` is asked for each pair of values compared before it is, with
/// what comparing it costs, and stops the comparison where it refuses: the
/// characters of the shorter of two strings, the significant digits of the
/// shorter of two numbers, and one for any other pair, never less than
/// one. A member is found among the other's by its key at once, in time
/// that grows with the log of how many members there are, and `spend` is
/// asked for each key looked up with its characters, at least one.
pub(crate) fn equal<E>(
    one: &Json,
    other: &Json,
    spend: &mut impl FnMut(u64) -> Result<(), E>,
) -> Result<bool, E> {
    let cost = match (&one.value, &other.value) {
        (Value::Number(one, _), Value::Number(other, _)) => one.cost().min(other.cost()),
        (Value::String(one), Value::String(other)) => one.cost().min(other.cost()),
        _ => 1,
    };
    spend(cost)?;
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
                spend(member.key.cost())?;
                let Some(theirs) = other.get(member.key.as_str()) else {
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
        let answer = equal(&read(one), &read(other), &mut |_| {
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
        let answer = equal(&read("[1, 2, 3]"), &read("[1, 2, 3]"), &mut |_| {
            if left == 0 {
                return Err("spent");
            }
            left -= 1;
            Ok(())
        });
        assert_eq!(answer, Err("spent"));
    }

    /// Each cost `equal` asks for, in the order it asks.
    fn costs(one: &str, other: &str) -> Vec<u64> {
        let mut asked = Vec::new();
        equal(&read(one), &read(other), &mut |cost| {
            asked.push(cost);
            Ok::<(), ()>(())
        })
        .unwrap();
        asked
    }

    #[test]
    fn a_comparison_costs_what_it_compares() {
        // Two strings cost the characters of the shorter, each a code point.
        assert_eq!(costs(r#""abc""#, r#""abcde""#), [3]);
        assert_eq!(costs(r#""abcde""#, r#""abc""#), [3]);
        assert_eq!(costs("\"\u{e9}\u{1f409}\"", "\"\u{e9}\u{1f409}\""), [2]);
        assert_eq!(costs("\"\"", "\"\""), [1], "at least one");
        // Two numbers cost the significant digits of the shorter.
        assert_eq!(costs("12345", "1.5"), [2]);
        assert_eq!(costs("1.5", "12345"), [2]);
        assert_eq!(
            costs("1000", "1e3"),
            [1],
            "zeros after the last digit are not digits"
        );
        assert_eq!(costs("0", "0"), [1], "at least one");
        // A pair of other kinds, or of two kinds, costs one.
        assert_eq!(costs(r#""abc""#, "123"), [1]);
        assert_eq!(costs("null", "null"), [1]);
        // An object's pair, then for each member its key, then its values.
        assert_eq!(
            costs(r#"{"abc": "xy", "": 1}"#, r#"{"": 1, "abc": "xy"}"#),
            [1, 3, 2, 1, 1]
        );
        assert_eq!(costs("[\"abcd\", 22]", "[\"abcd\", 22]"), [1, 4, 2]);
    }

    #[test]
    fn a_string_counts_its_characters_once_as_it_is_read() {
        let text = Text::of("a\u{e9}\u{1f409}");
        assert_eq!(text.as_str(), "a\u{e9}\u{1f409}");
        assert_eq!(text.characters(), 3);
        assert_eq!(text.cost(), 3);
        assert_eq!(Text::of("").characters(), 0);
        assert_eq!(Text::of("").cost(), 1);
        let value = read(r#"{"\u00e9\u00e9": "\ud83d\udc09x"}"#);
        let Value::Object(members) = &value.value else {
            panic!("an object");
        };
        let member = members.list.first().unwrap();
        assert_eq!(member.key.characters(), 2);
        assert!(matches!(&member.value.value, Value::String(text) if text.characters() == 2));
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
