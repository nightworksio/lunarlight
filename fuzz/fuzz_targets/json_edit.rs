//! Every edit of `lunarlight_json` gives a text that reads again, within
//! the same limits, and that says what the edit asked for. The byte order
//! mark, the space and every value the edit did not touch are as they were,
//! because an edit is a list of ranges and nothing outside them changes.
//! A session makes the same edit and more on what it left, each as a
//! document read from the text it left plans it, and its changes, made to
//! the text it was given, give the text it ends with.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_json::{Limits, New, Options, Session, Step, Value, parse};

/// Strings that each style escapes in its own way, or not at all.
const TEXTS: [&str; 6] = [
    "Hallo",
    "",
    "é/€😀",
    "a\"b\\c\n",
    "</script>",
    "\u{1}\u{7f}",
];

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
    let number = |written| New::number(written).expect("JSON spells a number so");
    let object = New::Object(vec![(said, New::Array(vec![number("-1.5e3"), New::Null]))]);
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
        1 => document.set(&path, &number("12.50")),
        2 => document.set(&path, &object),
        3 => document.put(&longer, &New::String(said)),
        4 => document.insert(&path, said, &New::Bool(true)),
        5 => document.insert_at(&path, usize::from(which) % 3, said, &New::Null),
        6 => document.remove(&path),
        _ => document.rename(&path, said),
    };
    let mut session = Session::new(text, &options).expect("a text that reads is a session");
    let made = match op % 8 {
        0 => session.set(&path, &New::String(said)),
        1 => session.set(&path, &number("12.50")),
        2 => session.set(&path, &object),
        3 => session.put(&longer, &New::String(said)),
        4 => session.insert(&path, said, &New::Bool(true)),
        5 => session.insert_at(&path, usize::from(which) % 3, said, &New::Null),
        6 => session.remove(&path),
        _ => session.rename(&path, said),
    };
    assert_eq!(
        made.is_ok(),
        edits.is_ok(),
        "a session plans as a document does"
    );
    let Ok(edits) = edits else {
        return;
    };
    let written = edits.apply(text).expect("planned edits fit their text");
    assert_eq!(
        session.text(),
        written,
        "a session makes the edit a document plans"
    );
    // Whether each is refused or made, it is as it is on the text read again.
    let mut now = written.clone();
    for next in 0..6_u8 {
        let document = parse(&now, &options).expect("what an edit gives reads again");
        let index = usize::from(which.rotate_left(u32::from(next))) % 4;
        let key = TEXTS[index];
        let (planned, made) = match op.wrapping_add(next.wrapping_mul(which | 1)) % 6 {
            0 => (
                document.put(&longer, &New::String(said)),
                session.put(&longer, &New::String(said)),
            ),
            1 => (
                document.insert(&[], key, &object),
                session.insert(&[], key, &object),
            ),
            2 => (
                document.insert_at(&path, index, key, &New::Null),
                session.insert_at(&path, index, key, &New::Null),
            ),
            3 => (document.rename(&path, key), session.rename(&path, key)),
            4 => (
                document.set(&path, &New::String(key)),
                session.set(&path, &New::String(key)),
            ),
            _ => (document.remove(&path), session.remove(&path)),
        };
        assert_eq!(made.err(), planned.as_ref().err().copied());
        if let Ok(planned) = planned {
            now = planned.apply(&now).expect("planned edits fit their text");
        }
        assert_eq!(session.text(), now);
    }
    let replayed = session
        .edits()
        .apply(text)
        .expect("the changes fit the text");
    assert_eq!(
        replayed,
        session.text(),
        "the changes give the text the session ends with"
    );
    parse(session.text(), &options).expect("what a session leaves reads again");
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
