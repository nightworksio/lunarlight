//! JSON as a message carries it: on one line, and read by its members.

use lunarlight_json::{Object, Value};

/// The member `key` of `object`, where it is an object.
pub(crate) fn object_of<'d>(object: Object<'d>, key: &str) -> Option<Object<'d>> {
    match object.get(key).map(|node| node.value()) {
        Some(Value::Object(found)) => Some(found),
        _ => None,
    }
}

/// `text`, which is JSON, without the space JSON allows between its
/// values: every byte of a string kept, every space, tab and line end
/// outside one left out.
///
/// A message on stdio is one line, and JSON written by hand has line ends
/// between its members, while a string of JSON never holds one unescaped.
/// The numbers and the order of the members stay as their author wrote
/// them, so what is listed is what is checked.
pub(crate) fn squeezed(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let (mut quoted, mut escaped) = (false, false);
    for character in text.chars() {
        if quoted {
            out.push(character);
            if escaped {
                escaped = false;
            } else if character == '\\' {
                escaped = true;
            } else if character == '"' {
                quoted = false;
            }
        } else if !matches!(character, ' ' | '\t' | '\n' | '\r') {
            quoted = character == '"';
            out.push(character);
        }
    }
    out
}

/// The most a number may be to be the same number wherever it is read:
/// the largest integer a JSON number holds exactly in every host.
pub(crate) const MOST_COUNTED: u64 = 9_007_199_254_740_991;

/// The number `text` writes, where it is a whole number of at most `most`
/// written in decimal the one way: digits alone, with no sign and no
/// leading zero.
pub(crate) fn counted(text: &str, most: u64) -> Option<u64> {
    let number = text.parse::<u64>().ok()?;
    (number <= most && number.to_string() == text).then_some(number)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn space_outside_a_string_is_left_out_and_a_string_is_kept_whole() {
        assert_eq!(
            squeezed("{\n  \"a b\" : [ 1,\t2 ],\r\n  \"c\": \"d e\"\n}\n"),
            r#"{"a b":[1,2],"c":"d e"}"#
        );
        assert_eq!(squeezed(" 1.50 "), "1.50");
        assert_eq!(squeezed(""), "");
    }

    #[test]
    fn an_escaped_quote_does_not_end_its_string() {
        assert_eq!(squeezed(r#"[ "a\" b", "c\\", 1 ]"#), r#"["a\" b","c\\",1]"#);
        assert_eq!(squeezed(r#"[ "\\\" x", 2 ]"#), r#"["\\\" x",2]"#);
    }

    #[test]
    fn a_count_is_written_in_decimal_the_one_way() {
        assert_eq!(counted("0", 9), Some(0));
        assert_eq!(counted("9", 9), Some(9));
        assert_eq!(counted("10", 9), None);
        assert_eq!(
            counted("9007199254740991", MOST_COUNTED),
            Some(MOST_COUNTED)
        );
        assert_eq!(counted("9007199254740992", MOST_COUNTED), None);
        for bad in [
            "",
            "+1",
            "-1",
            "01",
            "00",
            "1.0",
            "1e1",
            " 1",
            "a",
            "99999999999999999999",
        ] {
            assert_eq!(counted(bad, u64::MAX), None, "{bad}");
        }
    }
}
