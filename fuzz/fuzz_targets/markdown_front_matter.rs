//! `lunarlight_markdown::FrontMatter` never stops the process: its fields
//! are read, or refused, and a field written again changes the front
//! matter alone, holds the new value, and leaves every other field as it
//! was.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_markdown::{FrontMatter, Options};

/// Values that each style holds in its own way, or not at all.
const VALUES: [&str; 8] = [
    "Hallo",
    "",
    "yes",
    "a: b",
    "it's",
    "a\nb\n",
    "'''\"\"\"",
    "\u{1}\t",
];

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
    // Half the inputs take YAML's tags, so that a tagged value is read and
    // written over too.
    let options = if choice & 0x80 == 0 {
        Options::new()
    } else {
        Options::new().yaml_tags()
    };
    let Ok(fields) = front.fields(text, &options) else {
        return;
    };
    for field in &fields {
        assert!(field.at() >= front.inner().start && field.at() <= front.inner().end);
    }
    let Some(field) = fields.get(usize::from(*choice) % fields.len().max(1)) else {
        return;
    };
    let value = VALUES[usize::from(*choice) % VALUES.len()];
    let path: Vec<&str> = field.path().iter().map(String::as_str).collect();
    if let Ok(written) = front.set(text, &path, value, &options) {
        let inner = front.inner();
        assert!(written.starts_with(&text[..inner.start]));
        assert!(written.ends_with(&text[inner.end..]));
        let again = FrontMatter::find(&written).expect("the front matter stays");
        assert_eq!(again.language(), front.language());
        let read = again
            .fields(&written, &options)
            .expect("what is written reads");
        assert_eq!(read.len(), fields.len());
        for (now, was) in read.iter().zip(&fields) {
            assert_eq!(now.path(), was.path());
            let said = if now.path() == path {
                value
            } else {
                was.value()
            };
            assert_eq!(now.value(), said);
        }
    }
});
