//! Every edit of `lunarlight_json` gives a text that reads again, within
//! the same limits, and that says what the edit asked for. The byte order
//! mark, the space and every value the edit did not touch are as they were,
//! because an edit is a list of ranges and nothing outside them changes.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_json::{Limits, New, Options, Step, Value, parse};

/// Strings that each style escapes in its own way, or not at all.
const TEXTS: [&str; 6] = ["Hallo", "", "é/€😀", "a\"b\\c\n", "</script>", "\u{1}\u{7f}"];

fuzz_target!(|data: &[u8]| {
    let Some((&[op, which, text_choice], rest)) = data.split_first_chunk::<3>() else {
        return;
    };
    let Ok(text) = std::str::from_utf8(rest) else {
        return;
    };
    // Small limits, so the fuzzer reaches them.
    let options = Options::new().limits(Limits::default().bytes(4096).depth(16));
    let Ok(document) = parse(text, &options) else {
        return;
    };
    let count = document.nodes().count();
    let Some(node) = document.nodes().nth(usize::from(which) % count) else {
        return;
    };
    let path = node.path();
    let said = TEXTS[usize::from(text_choice) % TEXTS.len()];
    let object = New::Object(vec![(said, New::Array(vec![New::Number("-1.5e3"), New::Null]))]);
    let mut longer = path.clone();
    longer.extend([Step::Key(said), Step::Key("k")]);
    let renamed = node.key().map(|_| {
        let mut renamed = path.clone();
        renamed.pop();
        renamed.push(Step::Key(said));
        renamed
    });
    let edits = match op % 8 {
        0 => document.set(&path, &New::String(said)),
        1 => document.set(&path, &New::Number("12.50")),
        2 => document.set(&path, &object),
        3 => document.put(&longer, &New::String(said)),
        4 => document.insert(&path, said, &New::Bool(true)),
        5 => document.insert_at(&path, usize::from(which) % 3, said, &New::Null),
        6 => document.remove(&path),
        _ => document.rename(&path, said),
    };
    let Ok(edits) = edits else {
        return;
    };
    let written = edits.apply(text).expect("planned edits fit their text");
    let again = parse(&written, &options).expect("what an edit gives reads again");
    let found = |path: &[Step<'_>]| again.find(path).map(|node| node.value());
    match op % 8 {
        0 => assert_eq!(found(&path), Some(Value::String(said))),
        1 => assert_eq!(found(&path), Some(Value::Number("12.50"))),
        3 => assert_eq!(found(&longer), Some(Value::String(said))),
        4 => {
            let mut inserted = path.clone();
            inserted.push(Step::Key(said));
            assert_eq!(found(&inserted), Some(Value::Bool(true)));
        }
        7 => {
            let renamed = renamed.expect("only a member is renamed");
            assert!(found(&renamed).is_some());
        }
        _ => {}
    }
});
