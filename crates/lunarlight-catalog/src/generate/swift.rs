//! A file of a Swift module, whose type has a function for each message that
//! answers its English as a `String`.

use lunarlight_codegen::{Language, Place, Style, Writer};

use super::sentence::{Piece, When};
use super::text::{self, ABOUT, HEAD, parameters};
use super::{Told, camel, doc};
use crate::ArgumentKind;

/// What has `swift-format` pass the file over, which is laid out one way.
const PASSED_OVER: &str = "swift-format-ignore-file";

/// The types a function names, neither of which is the type it is in.
const TYPES: [&str; 2] = ["Int64", "String"];

/// The name of the type the functions of `file` are in, where it can have it.
pub(super) fn holder(file: &str) -> Option<&str> {
    text::holder(file, "swift", &TYPES)
        .filter(|name| !Language::Swift.is_reserved(name, Place::Type))
}

pub(super) fn module(holder: &str, told: &[&Told<'_>]) -> String {
    let mut writer = Writer::new(Language::Swift);
    writer
        .comment(HEAD)
        .comment(PASSED_OVER)
        .blank()
        .doc(ABOUT)
        .open(&format!("enum {holder} {{"));
    for (at, one) in told.iter().enumerate() {
        if at > 0 {
            writer.blank();
        }
        function(&mut writer, one);
    }
    writer.close("}");
    writer.finish()
}

fn function(writer: &mut Writer, one: &Told<'_>) {
    let parameters: Vec<String> = parameters(one.entry, "Int64", "String")
        .map(|(ty, name)| format!("_ {}: {ty}", variable(name)))
        .collect();
    writer.doc(&doc(one)).open(&format!(
        "static func {}({}) -> String {{",
        variable(one.entry.id()),
        parameters.join(", ")
    ));
    text::answers(writer, &one.sentence, opened, english, "");
    writer.close("}");
}

fn opened(when: &[When]) -> String {
    let asked = text::asked(when, variable, |number| number.to_string(), is);
    format!("if {asked} {{")
}

/// Whether the text `name` is `text`. Swift takes two texts for one that
/// Unicode holds to be the same, as a key of a message is compared too, and
/// no key code is written for is the same as a text beyond ASCII.
fn is(name: &str, text: &str) -> String {
    format!("{name} == {}", literal(text))
}

/// The name of the message or the argument `name`, with a `_` after it where
/// Swift keeps it.
fn variable(name: &str) -> String {
    let name = camel(name);
    Language::Swift
        .unreserved(&name, Place::Function)
        .into_owned()
}

/// `text` as a string literal of Swift's. A backslash in it is escaped, so no
/// `\(` of the text opens a value.
fn literal(text: &str) -> String {
    Language::Swift.literal(text, Style::default())
}

/// `text` as it is written between the quotes of a [`literal`].
fn within(text: &str) -> String {
    let literal = literal(text);
    let inside = literal.strip_prefix('"');
    let inside = inside.and_then(|inside| inside.strip_suffix('"'));
    inside.unwrap_or_default().to_owned()
}

/// The expression that writes a sentence as a `String`: a literal, each value
/// at its place in it, and a value alone as it is.
fn english(pieces: &[Piece]) -> String {
    match pieces {
        [Piece::Value(name, ArgumentKind::Whole, _)] => {
            return format!("String({})", variable(name));
        }
        [Piece::Value(name, ..)] => return variable(name),
        _ => {}
    }
    let within: String = pieces
        .iter()
        .map(|piece| match piece {
            Piece::Words(words) => within(words),
            Piece::Value(name, ..) => format!("\\({})", variable(name)),
        })
        .collect();
    format!("\"{within}\"")
}
