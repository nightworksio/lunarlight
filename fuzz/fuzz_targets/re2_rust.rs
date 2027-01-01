//! `lunarlight_re2` reads any text as an expression of Go's without stopping
//! the process, and what it writes is one the `regex` crate takes.
//!
//! What is written is at most sixteen times as long as the text, opens a
//! group for each name it answers, and compiles: a query of `promql`, which
//! reads a label's matcher through this crate and compiles it, is refused
//! for its expression exactly where this crate refuses it. A refusal is of
//! the one kind, and its `Debug` quotes nothing.
//!
//! A text between `\Q` and `\E` stands for itself, so it is always read, and
//! what is written of it is read back here as the text.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_promql::{Kind, Limits, Query};
use lunarlight_re2::{Written, rust, written};

/// How many groups an expression opens, at most, that is compiled: the
/// `regex` crate nests groups, and what is in them, 250 deep.
const GROUPS: usize = 50;

/// How many groups that capture `text`, an expression of Rust's, opens. Each
/// other parenthesis in one written here is an escape.
fn groups(text: &str) -> usize {
    text.split('(')
        .skip(1)
        .filter(|after| !after.starts_with('?'))
        .count()
}

/// The text that `expression`, letters, digits and `\x{…}` alone, matches.
fn spelled(expression: &str) -> Option<String> {
    let mut parts = expression.split("\\x{");
    let mut text = parts.next()?.to_owned();
    for part in parts {
        let (digits, after) = part.split_once('}')?;
        text.push(char::from_u32(u32::from_str_radix(digits, 16).ok()?)?);
        text.push_str(after);
    }
    Some(text)
}

/// Whether a query that holds a label to `expression` is read: none where it
/// is refused for anything but its expression.
fn compiles(expression: &str) -> Option<bool> {
    let literal = expression
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n");
    let limits = Limits::new().query_bytes(usize::MAX).compiled(1 << 20);
    match Query::parse(&format!("a{{b=~\"{literal}\"}}"), limits) {
        Ok(_) => Some(true),
        Err(error) if error.reason() == Kind::Regex => Some(false),
        Err(_) => None,
    }
}

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let answer = written(text);
    assert_eq!(rust(text), answer.clone().map(Written::into_text));
    match &answer {
        Ok(written) => {
            assert!(
                written.text().len() <= 16 * text.len(),
                "{}",
                written.text()
            );
            let (whole, names) = written.names().split_first().expect("the whole match");
            assert_eq!(*whole, None);
            assert_eq!(names.len(), groups(written.text()), "{}", written.text());
            assert!(names.iter().flatten().all(|name| {
                !name.is_empty()
                    && name
                        .chars()
                        .all(|one| one.is_ascii_alphanumeric() || one == '_')
            }));
        }
        Err(error) => {
            assert_eq!(error.kind(), "not_re2");
            assert!(!error.to_string().is_empty());
            assert_eq!(format!("{error:?}"), "Error { kind: \"not_re2\" }");
        }
    }
    let small = text.matches('(').count() <= GROUPS;
    if let Some(compiled) = small.then(|| compiles(text)).flatten() {
        assert_eq!(compiled, answer.is_ok(), "{text:?}");
    }

    if !text.contains("\\E") {
        let quoted = rust(&format!("\\Q{text}\\E")).expect("what is quoted is read");
        assert_eq!(spelled(&quoted).as_deref(), Some(text));
    }
});
