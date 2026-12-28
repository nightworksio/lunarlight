//! A file of a Swift module, whose type has a function for each message that
//! answers its English as a `String`.

use lunarlight_codegen::{Language, Writer};

use super::sentence::{Piece, When};
use super::text::{self, ABOUT, HEAD, parameters, unkept};
use super::{Told, doc};
use crate::ArgumentKind;

/// What has `swift-format` pass the file over, which is laid out one way.
const PASSED_OVER: &str = "swift-format-ignore-file";

/// The types a function names, and the names the language keeps that begin
/// with a capital. None of them is the type the functions are in.
const TYPES: [&str; 6] = ["Any", "Int64", "Protocol", "Self", "String", "Type"];

/// The words that are no name, from "Keywords and Punctuation" of the
/// language's reference: those of declarations, statements and expressions,
/// and those that mean something before a name alone, such as `await`, which
/// a value of that name would be read as.
const KEYWORDS: [&str; 71] = [
    "any",
    "as",
    "associatedtype",
    "async",
    "await",
    "borrowing",
    "break",
    "case",
    "catch",
    "class",
    "consume",
    "consuming",
    "continue",
    "copy",
    "default",
    "defer",
    "deinit",
    "discard",
    "do",
    "each",
    "else",
    "enum",
    "extension",
    "fallthrough",
    "false",
    "fileprivate",
    "for",
    "func",
    "guard",
    "if",
    "import",
    "in",
    "init",
    "inout",
    "internal",
    "is",
    "isolated",
    "let",
    "macro",
    "nil",
    "nonisolated",
    "open",
    "operator",
    "package",
    "precedencegroup",
    "private",
    "protocol",
    "public",
    "repeat",
    "rethrows",
    "return",
    "self",
    "sending",
    "some",
    "static",
    "struct",
    "subscript",
    "super",
    "switch",
    "then",
    "throw",
    "throws",
    "true",
    "try",
    "typealias",
    "unowned",
    "unsafe",
    "var",
    "where",
    "while",
    "yield",
];

/// The name of the type the functions of `file` are in, where it can have it.
pub(super) fn holder(file: &str) -> Option<&str> {
    text::holder(file, "swift", &TYPES)
}

pub(super) fn module(holder: &str, told: &[&Told<'_>]) -> String {
    // The writer has no Swift, whose comments are Rust's.
    let mut writer = Writer::new(Language::Rust);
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
    unkept(name, &KEYWORDS)
}

/// `text` as a string literal of Swift's, which writes a code point as Rust
/// does, `\u{202e}`. A backslash in it is escaped, so no `\(` of the text
/// opens a value.
fn literal(text: &str) -> String {
    text::literal(text, escaped)
}

fn escaped(character: char) -> String {
    format!("\\u{{{:x}}}", u32::from(character))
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
            Piece::Words(words) => text::within(words, escaped),
            Piece::Value(name, ..) => format!("\\({})", variable(name)),
        })
        .collect();
    format!("\"{within}\"")
}
