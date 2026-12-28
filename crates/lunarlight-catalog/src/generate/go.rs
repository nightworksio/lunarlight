//! A file of a Go package, whose functions answer the English of each
//! message as a `string`.

use lunarlight_codegen::{Indent, Language, Writer};

use super::sentence::{Piece, Sentence, When};
use super::text::{self, ABOUT, HEAD, parameters, unkept};
use super::{Told, camel, doc};
use crate::ArgumentKind;
use crate::read::named;

/// Go's keywords, from "Keywords" of its specification, which are no name.
const KEYWORDS: [&str; 25] = [
    "break",
    "case",
    "chan",
    "const",
    "continue",
    "default",
    "defer",
    "else",
    "fallthrough",
    "for",
    "func",
    "go",
    "goto",
    "if",
    "import",
    "interface",
    "map",
    "package",
    "range",
    "return",
    "select",
    "struct",
    "switch",
    "type",
    "var",
];

/// What a function of the package may not be named: the names Go declares
/// before any package does, from "Predeclared identifiers", as one of the
/// package's own hides it in the whole package, and the two it runs itself.
const DECLARED: [&str; 46] = [
    "any",
    "append",
    "bool",
    "byte",
    "cap",
    "clear",
    "close",
    "comparable",
    "complex",
    "complex128",
    "complex64",
    "copy",
    "delete",
    "error",
    "false",
    "float32",
    "float64",
    "imag",
    "init",
    "int",
    "int16",
    "int32",
    "int64",
    "int8",
    "iota",
    "len",
    "main",
    "make",
    "max",
    "min",
    "new",
    "nil",
    "panic",
    "print",
    "println",
    "real",
    "recover",
    "rune",
    "string",
    "true",
    "uint",
    "uint16",
    "uint32",
    "uint64",
    "uint8",
    "uintptr",
];

/// The package a number is written with.
const STRCONV: &str = "strconv";

/// The name of the package `file` is one of: that of its directory, where a
/// package can have it.
pub(super) fn package(file: &str) -> Option<&str> {
    let (directory, _) = file.rsplit_once('/')?;
    let name = directory.rsplit('/').next()?;
    (named(name) && !KEYWORDS.contains(&name)).then_some(name)
}

pub(super) fn module(package: &str, told: &[&Told<'_>]) -> String {
    // The writer has no Go, whose line comments are Rust's.
    let mut writer = Writer::indented(Language::Rust, Indent::Tab);
    writer
        .comment(HEAD)
        .blank()
        .line(&format!("package {package}"));
    if told.iter().any(|one| writes_a_number(&one.sentence)) {
        writer.blank().line(&format!("import \"{STRCONV}\""));
    }
    writer.blank().comment(ABOUT);
    for one in told {
        writer.blank();
        function(&mut writer, one);
    }
    writer.finish()
}

/// Whether `sentence` writes a number, whichever of its variants does.
fn writes_a_number(sentence: &Sentence) -> bool {
    let chosen = sentence.chosen.iter().flat_map(|(_, pieces)| pieces);
    chosen
        .chain(&sentence.otherwise)
        .any(|piece| matches!(piece, Piece::Value(_, ArgumentKind::Whole, _)))
}

fn function(writer: &mut Writer, one: &Told<'_>) {
    let name = function_name(&camel(one.entry.id()));
    let arguments: Vec<(&str, String)> = parameters(one.entry, "int64", "string")
        .map(|(ty, name)| (ty, variable(name)))
        .collect();
    // On one line, as gofmt lays out the lists and the headings of a comment
    // of several.
    let note = doc(one).split_whitespace().collect::<Vec<_>>().join(" ");
    writer
        .comment(&format!("{name}: {note}"))
        .open(&format!("func {name}({}) string {{", grouped(&arguments)));
    text::answers(writer, &one.sentence, opened, english, "");
    writer.close("}");
}

/// The types and the names of `arguments`, a type written once after the names
/// of all those beside each other that have it, as Go's own code has it.
fn grouped(arguments: &[(&str, String)]) -> String {
    let runs = arguments.chunk_by(|(one, _), (next, _)| one == next);
    let runs = runs.filter_map(|run| {
        let (ty, _) = run.first()?;
        let names: Vec<&str> = run.iter().map(|(_, name)| name.as_str()).collect();
        Some(format!("{} {ty}", names.join(", ")))
    });
    runs.collect::<Vec<_>>().join(", ")
}

/// The line that asks for all of `when`, as gofmt writes it.
fn opened(when: &[When]) -> String {
    let asked = text::asked(when, variable, |number| number.to_string(), is);
    format!("if {asked} {{")
}

/// Whether the text `name` is `text`.
fn is(name: &str, text: &str) -> String {
    format!("{name} == {}", literal(text))
}

/// The name of a function, `name` with a `_` after it where Go keeps it.
fn function_name(name: &str) -> String {
    if DECLARED.contains(&name) {
        format!("{name}_")
    } else {
        variable(name)
    }
}

/// The name of the argument `name` in the function: one that Go keeps, or
/// that is the package's a number is written with, has a `_` after it.
fn variable(name: &str) -> String {
    let cased = unkept(name, &KEYWORDS);
    if cased == STRCONV {
        format!("{cased}_")
    } else {
        cased
    }
}

/// `text` as an interpreted string literal of Go's, which writes a code point
/// in eight digits, `\U0000202e`.
fn literal(text: &str) -> String {
    text::literal(text, |character| format!("\\U{:08x}", u32::from(character)))
}

/// The expression that writes a sentence as a `string`: its words and its
/// values, joined.
fn english(pieces: &[Piece]) -> String {
    let joined: Vec<String> = pieces
        .iter()
        .map(|piece| match piece {
            Piece::Words(words) => literal(words),
            Piece::Value(name, ArgumentKind::Whole, _) => {
                format!("{STRCONV}.FormatInt({}, 10)", variable(name))
            }
            Piece::Value(name, ..) => variable(name),
        })
        .collect();
    if joined.is_empty() {
        literal("")
    } else {
        joined.join(" + ")
    }
}
