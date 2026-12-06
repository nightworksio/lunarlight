//! `lunarlight_markdown::FrontMatter` never stops the process: its fields
//! are read, or refused, and a field written again changes its own bytes
//! and no others.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_markdown::{FrontMatter, Limits};

/// Values that each style holds in its own way, or not at all.
const VALUES: [&str; 8] = ["Hallo", "", "yes", "a: b", "it's", "a\nb\n", "'''\"\"\"", "\u{1}\t"];

fuzz_target!(|data: &[u8]| {
    let Some((choice, rest)) = data.split_first() else {
        return;
    };
    let Ok(text) = std::str::from_utf8(rest) else {
        return;
    };
    let Some(front) = FrontMatter::find(text) else {
        return;
    };
    assert!(front.whole().end <= text.len());
    let limits = Limits::default();
    let Ok(fields) = front.fields(text, limits) else {
        return;
    };
    let Some(field) = fields.get(usize::from(*choice) % fields.len().max(1)) else {
        return;
    };
    let value = VALUES[usize::from(*choice) % VALUES.len()];
    let path: Vec<&str> = field.path().iter().map(String::as_str).collect();
    if let Ok(written) = front.set(text, &path, value, limits) {
        let at = field.at();
        assert!(written.starts_with(&text[..at.start]));
        assert!(written.ends_with(&text[at.end..]));
        let again = FrontMatter::find(&written).expect("the front matter stays");
        let read = again.fields(&written, limits).expect("what is written reads");
        assert!(read.iter().any(|field| field.path() == path && field.value() == value));
    }
});
