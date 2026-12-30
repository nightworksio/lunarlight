//! Changing what a JSON document says, and not one byte around it.
//!
//! A document that is parsed and written again has other spaces, other numbers
//! and no member twice. So it is changed as text: each value is found where it
//! stands, and what is not changed is copied.

use lunarlight_secret::REDACTED;
use serde_json::Value;

use crate::credentials;
use crate::marker::alone;

/// What is written in place of what a document says.
pub(crate) trait Rewrite {
    /// What `text` becomes: a string, without its quotes and its escapes, the
    /// name of a member, or a whole number.
    fn text(&mut self, text: &str) -> String;

    /// Whether the value `raw` goes whole, being the one of the member `name`.
    fn takes(&mut self, name: &str, raw: &str) -> bool;

    /// Whether `name`, standing beside a value in an object of its own, says
    /// that it is a credential: `{"name": "Authorization", "value": "…"}`.
    fn announces(&mut self, name: &str) -> bool;
}

/// The members that name what the member `value` beside them is.
pub(crate) const NAMING: [&str; 3] = ["name", "key", "header"];
/// The members that hold what is named beside them.
pub(crate) const NAMED: [&str; 2] = ["value", "values"];

/// `text` as `by` rewrites it, or nothing where it is no JSON document: an
/// object or a list.
pub(crate) fn rewritten(text: &str, by: &mut dyn Rewrite) -> Option<String> {
    if !text.trim_start().starts_with(['{', '[']) {
        return None;
    }
    // This bounds the depth as well.
    serde_json::from_str::<Value>(text).ok()?;
    Some(value(text, by))
}

fn value(raw: &str, by: &mut dyn Rewrite) -> String {
    let core = raw.trim();
    let written = if let Some(inner) = within(core, '{', '}') {
        format!("{{{}}}", members(inner, by))
    } else if let Some(inner) = within(core, '[', ']') {
        format!("[{}]", items(inner, by))
    } else if let Some(text) = string(core) {
        changed(core, &text, by.text(&text))
    } else if core.bytes().all(|byte| byte.is_ascii_digit()) {
        changed(core, core, by.text(core))
    } else {
        core.to_owned()
    };
    in_place(raw, &written)
}

/// `raw`, which says `text`, or `new` where that is something else.
fn changed(raw: &str, text: &str, new: String) -> String {
    if new == text {
        raw.to_owned()
    } else if raw == text && serde_json::from_str::<serde_json::Number>(&new).is_ok() {
        new
    } else {
        lunarlight_json::quoted(&new)
    }
}

/// `written` with the space that is around `raw`.
fn in_place(raw: &str, written: &str) -> String {
    let before = raw.len().saturating_sub(raw.trim_start().len());
    let after = raw.trim_end().len().max(before);
    let (before, _) = raw.split_at(before);
    let (_, after) = raw.split_at(after);
    format!("{before}{written}{after}")
}

/// A marker in place of `raw`, or `raw` where it is one.
fn taken(raw: &str) -> String {
    if string(raw.trim()).is_some_and(|text| alone(&text)) {
        raw.to_owned()
    } else {
        in_place(raw, &lunarlight_json::quoted(REDACTED))
    }
}

fn within(core: &str, open: char, close: char) -> Option<&str> {
    core.strip_prefix(open)?.strip_suffix(close)
}

/// The text of a string, or nothing where `core` is none.
fn string(core: &str) -> Option<String> {
    serde_json::from_str(core.trim()).ok()
}

fn members(inner: &str, by: &mut dyn Rewrite) -> String {
    let members: Vec<(&str, String, &str)> = apart(inner, b',')
        .into_iter()
        .filter_map(|member| {
            let (raw, _) = member.split_at(apart(member, b':').first()?.len());
            let held = member.strip_prefix(raw)?.strip_prefix(':')?;
            Some((raw, string(raw)?, held))
        })
        .collect();
    if members.is_empty() {
        return inner.to_owned();
    }
    let is = |name: &str, of: &[&str]| of.iter().any(|one| name.eq_ignore_ascii_case(one));
    let announced = members.iter().any(|(_, name, held)| {
        is(name, &NAMING) && string(held).is_some_and(|said| by.announces(&said))
    });
    let written = members.iter().map(|(raw, name, held)| {
        let takes = (announced && is(name, &NAMED)) || by.takes(name, held);
        let held = if takes { taken(held) } else { value(held, by) };
        let name = in_place(raw, &changed(raw.trim(), name, by.text(name)));
        format!("{name}:{held}")
    });
    written.collect::<Vec<_>>().join(",")
}

/// The items of a list. A list of two may be a header and its value.
fn items(inner: &str, by: &mut dyn Rewrite) -> String {
    let items = apart(inner, b',');
    if let [name, held] = items.as_slice()
        && string(name).is_some_and(|name| credentials::withholds(&name))
        && string(held).is_some()
    {
        return format!("{name},{}", taken(held));
    }
    let written = items.into_iter().map(|item| value(item, by));
    written.collect::<Vec<_>>().join(",")
}

/// `inner` cut at each `at` that is in no string, list or object within it.
fn apart(inner: &str, at: u8) -> Vec<&str> {
    let (mut quoted, mut escaped, mut depth) = (false, false, 0_u32);
    inner
        .split(|character: char| {
            let separates = !quoted && depth == 0 && character == char::from(at);
            match character {
                '{' | '[' if !quoted => depth = depth.saturating_add(1),
                '}' | ']' if !quoted => depth = depth.saturating_sub(1),
                _ => quoted ^= character == '"' && !escaped,
            }
            escaped = quoted && character == '\\' && !escaped;
            separates
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Shouting;

    impl Rewrite for Shouting {
        fn text(&mut self, text: &str) -> String {
            text.replace("secret", "\"SE\"")
                .replace("17", "18")
                .replace("99", "?")
        }

        fn takes(&mut self, name: &str, raw: &str) -> bool {
            name == "token" && raw.trim() != "0"
        }

        fn announces(&mut self, name: &str) -> bool {
            name == "password"
        }
    }

    #[test]
    fn what_is_not_changed_is_copied() {
        let text = "{ \"a\" : 10.50,\t\"a\":[ 1 , \"\\u00eb,\\\"]\" ,{ }, [ ]],\r\n\"b\":1e2,\"c\":null}\n";
        assert_eq!(rewritten(text, &mut Shouting).as_deref(), Some(text));
        for text in ["", "1", "\"a\"", "[1", "{\"a\":\"\\ud800\"}"] {
            assert_eq!(rewritten(text, &mut Shouting), None, "{text}");
        }
    }

    #[test]
    fn what_is_changed_stays_json() {
        for (text, changed) in [
            (r#"["a \u0073ecret" ]"#, r#"["a \"SE\"" ]"#),
            (r#"{ "secret" : 170}"#, r#"{ "\"SE\"" : 180}"#),
            ("[ 99]", r#"[ "?"]"#),
            ("[17.5,-17]", "[17.5,-17]"),
            (
                r#"{"token" : {"a":[1,"}"]} ,"b":1}"#,
                r#"{"token" : "[REDACTED]" ,"b":1}"#,
            ),
            (
                r#"{"token":0,"b":{"token":1}}"#,
                r#"{"token":0,"b":{"token":"[REDACTED]"}}"#,
            ),
            (r#"{"token":"[REDACTED:A]"}"#, r#"{"token":"[REDACTED:A]"}"#),
        ] {
            assert_eq!(rewritten(text, &mut Shouting).as_deref(), Some(changed));
        }
    }

    #[test]
    fn a_text_is_cut_only_outside_its_strings() {
        assert_eq!(
            apart(r#""a\",b",["c,d"],"e\\",f"#, b','),
            [r#""a\",b""#, r#"["c,d"]"#, r#""e\\""#, "f"]
        );
    }

    /// As in an archive of requests, and in what an API tells of its own.
    #[test]
    fn a_value_is_taken_for_the_name_beside_it() {
        for (text, changed) in [
            (
                r#"[{"name":"Password","value":"a"},{"value":["a"],"Key":"password"}]"#,
                r#"[{"name":"Password","value":"a"},{"value":"[REDACTED]","Key":"password"}]"#,
            ),
            (
                r#"{"header":"password","Values":[1],"other":"a"}"#,
                r#"{"header":"password","Values":"[REDACTED]","other":"a"}"#,
            ),
            (
                r#"{"other":"password","value":"a"}"#,
                r#"{"other":"password","value":"a"}"#,
            ),
            (
                r#"[["Authorization", "a"]]"#,
                r#"[["Authorization", "[REDACTED]"]]"#,
            ),
            (r#"["accept","a"]"#, r#"["accept","a"]"#),
            (r#"["cookie","a","b"]"#, r#"["cookie","a","b"]"#),
            (r#"["cookie",1]"#, r#"["cookie",1]"#),
        ] {
            assert_eq!(rewritten(text, &mut Shouting).as_deref(), Some(changed));
        }
    }
}
