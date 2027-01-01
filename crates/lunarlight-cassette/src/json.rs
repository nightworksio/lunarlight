//! Changing what a JSON document says, and not one byte around it.
//!
//! A document that is parsed and written again has other spaces, other numbers
//! and no member twice. So it is changed as text: each value is found where it
//! stands, and what is not changed is copied. The text is walked once, however
//! deep it is nested.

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
    Some(value(&Walk { rest: text }.value(), by))
}

/// A value of a document, with the space around it.
struct Part<'t> {
    raw: &'t str,
    holds: Holds<'t>,
}

enum Holds<'t> {
    Members(Vec<Member<'t>>),
    /// An empty list holds one value of nothing but the space in it.
    Items(Vec<Part<'t>>),
    /// A string, a number or a word.
    Plain,
}

/// A name, as it is written and as it reads, and the value after its `:`.
struct Member<'t> {
    raw: &'t str,
    name: String,
    held: Part<'t>,
}

/// One walk over a document that was read before, so that what opens closes.
struct Walk<'t> {
    rest: &'t str,
}

impl<'t> Walk<'t> {
    /// The value that stands next, up to the sign after it.
    fn value(&mut self) -> Part<'t> {
        let from = self.rest;
        self.plain();
        let holds = if self.rest.starts_with('{') {
            self.sign();
            Holds::Members(self.members())
        } else if self.rest.starts_with('[') {
            self.sign();
            Holds::Items(self.items())
        } else {
            Holds::Plain
        };
        // The space after what closed.
        self.plain();
        let (raw, _) = from.split_at(from.len().saturating_sub(self.rest.len()));
        Part { raw, holds }
    }

    /// The members up to the `}` that closes them, which goes with them.
    fn members(&mut self) -> Vec<Member<'t>> {
        let mut members = Vec::new();
        loop {
            let raw = self.plain();
            // An empty object closes where a name would stand.
            if self.sign() != Some(':') {
                return members;
            }
            let name = string(raw).unwrap_or_default();
            let held = self.value();
            members.push(Member { raw, name, held });
            if self.sign() != Some(',') {
                return members;
            }
        }
    }

    /// The items up to the `]` that closes them, which goes with them.
    fn items(&mut self) -> Vec<Part<'t>> {
        let mut items = vec![self.value()];
        while self.sign() == Some(',') {
            items.push(self.value());
        }
        items
    }

    /// The text up to the next sign that is in no string.
    fn plain(&mut self) -> &'t str {
        let (mut quoted, mut escaped) = (false, false);
        let sign = self.rest.find(|character: char| {
            let sign = !quoted && matches!(character, '{' | '}' | '[' | ']' | ',' | ':');
            quoted ^= character == '"' && !escaped;
            escaped = quoted && character == '\\' && !escaped;
            sign
        });
        let (plain, rest) = self.rest.split_at(sign.unwrap_or(self.rest.len()));
        self.rest = rest;
        plain
    }

    /// The sign that stands next.
    fn sign(&mut self) -> Option<char> {
        let mut rest = self.rest.chars();
        let sign = rest.next();
        self.rest = rest.as_str();
        sign
    }
}

fn value(part: &Part<'_>, by: &mut dyn Rewrite) -> String {
    let written = match &part.holds {
        // The space between the braces names nothing.
        Holds::Members(held) if held.is_empty() => return part.raw.to_owned(),
        Holds::Members(held) => format!("{{{}}}", members(held, by)),
        Holds::Items(held) => format!("[{}]", items(held, by)),
        Holds::Plain => plain(part.raw.trim(), by),
    };
    in_place(part.raw, &written)
}

fn plain(core: &str, by: &mut dyn Rewrite) -> String {
    if let Some(text) = string(core) {
        changed(core, &text, by.text(&text))
    } else if core.bytes().all(|byte| byte.is_ascii_digit()) {
        changed(core, core, by.text(core))
    } else {
        core.to_owned()
    }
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

/// The text of a string, or nothing where `core` is none.
fn string(core: &str) -> Option<String> {
    serde_json::from_str(core.trim()).ok()
}

fn members(members: &[Member<'_>], by: &mut dyn Rewrite) -> String {
    let is = |name: &str, of: &[&str]| of.iter().any(|one| name.eq_ignore_ascii_case(one));
    let announced = members.iter().any(|Member { name, held, .. }| {
        is(name, &NAMING) && string(held.raw).is_some_and(|said| by.announces(&said))
    });
    let written = members.iter().map(|Member { raw, name, held }| {
        let takes = (announced && is(name, &NAMED)) || by.takes(name, held.raw);
        let held = if takes {
            taken(held.raw)
        } else {
            value(held, by)
        };
        let name = in_place(raw, &changed(raw.trim(), name, by.text(name)));
        format!("{name}:{held}")
    });
    written.collect::<Vec<_>>().join(",")
}

/// The items of a list. A list of two may be a header and its value.
fn items(items: &[Part<'_>], by: &mut dyn Rewrite) -> String {
    if let [name, held] = items
        && string(name.raw).is_some_and(|name| credentials::withholds(&name))
        && string(held.raw).is_some()
    {
        return format!("{},{}", name.raw, taken(held.raw));
    }
    let written = items.iter().map(|item| value(item, by));
    written.collect::<Vec<_>>().join(",")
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
        let mut walk = Walk {
            rest: r#"["a\",b" ,["c,d]"], "e\\",{"f:}":1}] "#,
        };
        let Holds::Items(items) = walk.value().holds else {
            panic!("a list");
        };
        let raw: Vec<&str> = items.iter().map(|item| item.raw).collect();
        let cut = [r#""a\",b" "#, r#"["c,d]"]"#, r#" "e\\""#, r#"{"f:}":1}"#];
        assert_eq!(raw, cut);
        assert_eq!(walk.rest, "");
    }

    #[test]
    fn a_document_is_changed_at_its_deepest() {
        let nested = |held: &str| {
            let (open, close) = (r#"{"a": [ "#.repeat(60), " ] }".repeat(60));
            format!("{open}{held}{close}")
        };
        assert_eq!(
            rewritten(&nested(r#"{"token":1}"#), &mut Shouting),
            Some(nested(r#"{"token":"[REDACTED]"}"#))
        );
    }

    /// The same id is the same number in every language, and a new one is
    /// counted where it is first read: in a value before its name.
    #[test]
    fn a_value_is_read_before_its_name() {
        struct Told(Vec<String>);
        impl Rewrite for Told {
            fn text(&mut self, text: &str) -> String {
                self.0.push(text.to_owned());
                text.to_owned()
            }

            fn takes(&mut self, _: &str, _: &str) -> bool {
                false
            }

            fn announces(&mut self, _: &str) -> bool {
                false
            }
        }
        let mut told = Told(Vec::new());
        rewritten(r#"{"a":{"b":1},"c":[2,"d"],"e":{}}"#, &mut told).unwrap();
        assert_eq!(told.0, ["1", "b", "a", "2", "d", "c", "e"]);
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
