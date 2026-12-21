use lunarlight_testkit::Seeded;
use php_ast::{ArrayElementKind, ExprKind, StmtKind};
use php_rs_parser::bumpalo::Bump;

use super::*;

/// A fixed source of numbers, so that a failure is found again.
struct Random(Seeded);

impl Random {
    fn below(&mut self, bound: usize) -> usize {
        self.0.below(bound)
    }

    fn text(&mut self, pieces: &[&str]) -> String {
        self.0.text(pieces)
    }

    fn quote(&mut self) -> Quote {
        if self.below(2) == 0 {
            Quote::Single
        } else {
            Quote::Double
        }
    }
}

/// What can be written between quotes, each escape PHP has among them.
const WRITTEN: &[&str] = &[
    "a",
    "Z",
    "_",
    " ",
    "$",
    "{",
    "}",
    "é",
    "\u{1f600}",
    "\\\\",
    "\\$",
    "\\\"",
    "\\'",
    "\\n",
    "\\t",
    "\\r",
    "\\v",
    "\\e",
    "\\f",
    "\\q",
    "\\x41",
    "\\x4",
    "\\xg",
    "\\101",
    "\\0",
    "\\400",
    "\\7",
    "\\u{e9}",
    "\\u{1F600}",
    "\\u{}",
    "\\u{d800}",
    "\\u{110000}",
    "\\u",
    "\\u{41",
    "\\xff",
    "'",
    "\"",
    "\\",
    "$a",
    "${",
    "{$",
    "$1",
    "\t",
    "\n",
];

/// What a text may say.
const SAID: &[&str] = &[
    "a", "_", " ", "$", "{", "}", "é", "\\", "\"", "'", "\n", "\r", "\t", "\u{7}", "\u{1b}", "1",
    "x", "q", "$a", "{$",
];

/// What PHP's own reader, `php-rs-parser`, reads a string as.
#[derive(Debug, PartialEq)]
enum Read {
    /// The bytes it says.
    Says(Vec<u8>),
    /// A string it works out a part of.
    Worked,
}

/// What PHP's own reader, `php-rs-parser`, reads `written` as, and nothing
/// for what it refuses.
fn php_reads(written: &str) -> Option<Read> {
    let source = format!("<?php return [{written}];");
    let arena = Bump::new();
    let result = php_rs_parser::parse_arena(&arena, &source);
    if !result.errors.is_empty() {
        return None;
    }
    let StmtKind::Return(Some(returned)) = &result.program.stmts.first()?.kind else {
        return None;
    };
    let ExprKind::Array(elements) = &returned.kind else {
        return None;
    };
    let [element] = &elements[..] else {
        return None;
    };
    let ArrayElementKind::Value(value) = &element.kind else {
        return None;
    };
    Some(match &value.kind {
        ExprKind::String(said) => Read::Says(said.as_bytes().to_vec()),
        _ => Read::Worked,
    })
}

#[test]
fn a_string_says_what_php_reads_it_as() {
    let mut random = Random(Seeded::new(0x5afe_5afe_5afe_5afe));
    let mut agreed = 0_usize;
    for _ in 0..30_000 {
        let quote = random.quote();
        let mark = char::from(quote.byte());
        let prefix = ["", "b"][random.below(2)];
        let written = format!("{prefix}{mark}{}{mark}", random.text(WRITTEN));
        let Some(php) = php_reads(&written) else {
            continue;
        };
        // PHP itself opens code at each `{$` and `${` in double quotes, and
        // refuses one with no variable after it, which `php-rs-parser`
        // reads as text: no file PHP runs holds one.
        let opens = quote == Quote::Double && (written.contains("{$") || written.contains("${"));
        if opens && php != Read::Worked {
            continue;
        }
        let ours = said(&written).map(|(_, text)| text.into_bytes());
        let theirs = match php {
            Read::Says(bytes) => Some(bytes).filter(|bytes| std::str::from_utf8(bytes).is_ok()),
            Read::Worked => None,
        };
        assert_eq!(ours, theirs, "{written}");
        agreed = agreed.saturating_add(1);
    }
    assert!(agreed > 10_000, "{agreed}");
}

#[test]
fn a_changed_string_says_the_new_text_and_nothing_else() {
    let mut random = Random(Seeded::new(0x0dd_ba11));
    let mut tried = 0_usize;
    for _ in 0..40_000 {
        let quote = random.quote();
        let mark = char::from(quote.byte());
        let written = format!("{mark}{}{mark}", random.text(WRITTEN));
        if said(&written).is_none() {
            continue;
        }
        tried = tried.saturating_add(1);
        let new = random.text(SAID);
        let made = changed(&written, &new).unwrap();
        assert_eq!(
            said(&made),
            Some((quote, new.clone())),
            "{written} to {new:?}"
        );
        assert_eq!(
            php_reads(&made),
            Some(Read::Says(new.clone().into_bytes())),
            "{made}"
        );
    }
    assert!(tried > 10_000, "{tried}");
}

#[test]
fn what_is_kept_of_a_changed_string_is_its_start_and_its_end() {
    assert_eq!(
        changed("\"a\\tb\\tc\"", "a\tb\td").as_deref(),
        Some("\"a\\tb\\td\"")
    );
    assert_eq!(changed("'it\\'s'", "it's").as_deref(), Some("'it\\'s'"));
    assert_eq!(changed("b'x'", "y").as_deref(), Some("b'y'"));
    assert_eq!(
        changed("\"\\x41\\x42\"", "AxB").as_deref(),
        Some("\"\\x41x\\x42\"")
    );
    // A `$` kept beside a letter written again would be read with it.
    assert_eq!(changed("\"$\"", "$a").as_deref(), Some("\"\\$a\""));
    assert_eq!(changed("\"a\"", "a\u{7}").as_deref(), Some("\"a\\u{7}\""));
    assert_eq!(changed("a", "b"), None);
    // What is written again would be part of a character that is kept.
    assert_eq!(changed("\"\\xc3\\xa9\"", "è"), None);
}

#[test]
fn what_is_no_string_closed_by_its_quote_says_nothing() {
    // A quote alone opens what nothing closes.
    assert_eq!(said("'"), None);
    assert_eq!(said("b\""), None);
    // A backslash before the last quote escapes it.
    assert_eq!(said("'a\\'"), None);
    assert_eq!(said("\"a\\\""), None);
}

#[test]
fn a_text_is_written_in_its_quotes_with_their_escapes() {
    assert_eq!(quoted("it's \\ $a", Quote::Single), "'it\\'s \\\\ $a'");
    assert_eq!(
        quoted("\"$a\"\n\r\t\u{0}", Quote::Double),
        "\"\\\"\\$a\\\"\\n\\r\\t\\u{0}\""
    );
}
