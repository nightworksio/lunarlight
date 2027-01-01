//! What `lunarlight_json::New` writes as a text of its own reads again as
//! what it was made of, on one line or laid out over many.
//!
//! The first byte says how the text is laid out, and the rest is a document,
//! whose every value is made anew. The compact text and the one laid out say
//! the same values, each number as it was spelled, and every member, one that
//! a later one of its key hides among them. What is laid out is the same
//! whichever line end and whichever indentation it has, but for those. A
//! string is escaped as `serde_json` escapes it.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_json::{
    Document, Indent, Limits, LineEnd, MOST_INDENT, New, Node, Options, Value, parse, quoted,
};

/// How deep a document nests here, so that making its values anew, one call
/// within another, takes little of the stack.
const DEEP: usize = 16;

/// The value of `node`, made anew.
fn made<'a>(node: &Node<'a>) -> New<'a> {
    match node.value() {
        Value::Null => New::Null,
        Value::Bool(flag) => New::Bool(flag),
        Value::Number(raw) => New::number(raw).expect("JSON spelled it so"),
        Value::String(text) => New::String(text),
        Value::Array(array) => New::Array(array.items().map(|item| made(&item)).collect()),
        Value::Object(object) => New::Object(
            object
                .members()
                .map(|member| (member.name(), made(&member)))
                .collect(),
        ),
    }
}

/// Whether `text` is JSON that says what `document` does, member for member.
fn says(text: &str, document: &Document<'_>) {
    let options = Options::new().limits(Limits::default().bytes(text.len()).depth(DEEP));
    let read = parse(text, &options).expect("what is written is JSON");
    assert_eq!(read.nodes().count(), document.nodes().count());
    for (after, before) in read.nodes().zip(document.nodes()) {
        assert_eq!(
            (after.name(), after.depth(), after.index()),
            (before.name(), before.depth(), before.index())
        );
        match (after.value(), before.value()) {
            (Value::Null, Value::Null)
            | (Value::Array(_), Value::Array(_))
            | (Value::Object(_), Value::Object(_)) => {}
            (Value::Bool(after), Value::Bool(before)) => assert_eq!(after, before),
            (Value::Number(after), Value::Number(before))
            | (Value::String(after), Value::String(before)) => assert_eq!(after, before),
            (after, before) => panic!("{before:?} is written as {after:?}"),
        }
    }
}

fuzz_target!(|data: &[u8]| {
    let Some((&choice, rest)) = data.split_first() else {
        return;
    };
    let Ok(text) = std::str::from_utf8(rest) else {
        return;
    };
    assert_eq!(
        quoted(text),
        serde_json::to_string(text).expect("a text is JSON")
    );
    let options = Options::new().limits(Limits::default().bytes(4096).depth(DEEP));
    let Ok(document) = parse(text, &options) else {
        return;
    };
    let value = made(&document.root());
    let compact = value.compact();
    says(&compact, &document);

    let width = usize::from(choice) % (MOST_INDENT + 1);
    let spaces = Indent::spaces(width).expect("it is within the most");
    let laid_out = value.indented(spaces, LineEnd::Lf);
    says(&laid_out, &document);
    assert_eq!(
        value.indented(spaces, LineEnd::CrLf),
        laid_out.replace('\n', "\r\n")
    );
    // A string holds no tab and no line end that is not escaped, so each tab
    // is a level.
    let tabbed = value.indented(Indent::TAB, LineEnd::Lf);
    assert_eq!(tabbed.replace('\t', &" ".repeat(width)), laid_out);
});
