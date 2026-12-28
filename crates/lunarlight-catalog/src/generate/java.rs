//! A file of a Java package, whose class has a function for each message that
//! answers its English as a `String`, or a constant that is it where the
//! message has no arguments.
//!
//! Java reads `\u0022` as the quote it names before it reads anything else, in
//! a comment as in a literal. So a backslash of a text is written as two, of
//! which the second opens no such escape, and none is written into a comment.

use lunarlight_codegen::{Casing, Language, Writer};

use super::sentence::{Piece, When};
use super::text::{self, ABOUT, HEAD, parameters, unkept};
use super::{Told, note, snake};
use crate::ArgumentKind;
use crate::read::named;

/// What the class says of itself beside what each language's file does.
const CONSTANT: &str = "A message of no arguments is a constant.";

/// The types a function names, neither of which is the class it is in.
const TYPES: [&str; 2] = ["Long", "String"];

/// The words that are no name, from sections 3.9 and 3.10 of the language's
/// specification: its reserved keywords, without the `_` that no name of a
/// catalog is, and its literals.
const KEYWORDS: [&str; 53] = [
    "abstract",
    "assert",
    "boolean",
    "break",
    "byte",
    "case",
    "catch",
    "char",
    "class",
    "const",
    "continue",
    "default",
    "do",
    "double",
    "else",
    "enum",
    "extends",
    "false",
    "final",
    "finally",
    "float",
    "for",
    "goto",
    "if",
    "implements",
    "import",
    "instanceof",
    "int",
    "interface",
    "long",
    "native",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "short",
    "static",
    "strictfp",
    "super",
    "switch",
    "synchronized",
    "this",
    "throw",
    "throws",
    "transient",
    "true",
    "try",
    "void",
    "volatile",
    "while",
];

/// The methods every class has from `java.lang.Object`, which a static one of
/// its own cannot take the place of.
const INHERITED: [&str; 9] = [
    "clone",
    "equals",
    "finalize",
    "getClass",
    "hashCode",
    "notify",
    "notifyAll",
    "toString",
    "wait",
];

/// The package `file` is one of and the class in it: the directories below
/// the `src/<set>/java` its build keeps the sources of a set in, and the
/// file's own name. Nothing where either is no name.
pub(super) fn class(file: &str) -> Option<(String, &str)> {
    let class = text::holder(file, "java", &TYPES)?;
    let parts: Vec<&str> = file.split('/').collect();
    let (_, directories) = parts.split_last()?;
    let root = directories
        .windows(3)
        .rposition(|three| matches!(three, ["src", _, "java"]))?;
    let package = directories.get(root.saturating_add(3)..)?;
    let is_one = !package.is_empty()
        && package
            .iter()
            .all(|part| named(part) && !KEYWORDS.contains(part));
    is_one.then(|| (package.join("."), class))
}

pub(super) fn module(package: &str, class: &str, told: &[&Told<'_>]) -> String {
    // The writer has no Java, whose line comments are Rust's and whose doc
    // comments are TypeScript's.
    let mut writer = Writer::indented(Language::TypeScript, Language::Rust.indent());
    writer
        .comment(HEAD)
        .line(&format!("package {package};"))
        .blank()
        .doc(&documented(&format!("{ABOUT}\n{CONSTANT}")))
        .open(&format!("final class {class} {{"))
        .line(&format!("private {class}() {{}}"));
    for one in told {
        writer.blank();
        if one.entry.arguments().is_empty() {
            constant(&mut writer, one);
        } else {
            function(&mut writer, one);
        }
    }
    writer.close("}");
    writer.finish()
}

/// A message of no arguments, which has one sentence and no variant.
fn constant(writer: &mut Writer, one: &Told<'_>) {
    writer.doc(&documented(&note(one))).line(&format!(
        "static final String {} = {};",
        Casing::ScreamingSnake.of(&snake(one.entry.id())),
        english(&one.sentence.otherwise)
    ));
}

fn function(writer: &mut Writer, one: &Told<'_>) {
    let parameters: Vec<String> = parameters(one.entry, "long", "String")
        .map(|(ty, name)| format!("{ty} {}", variable(name)))
        .collect();
    writer.doc(&documented(&note(one))).open(&format!(
        "static String {}({}) {{",
        function_name(one.entry.id()),
        parameters.join(", ")
    ));
    text::answers(writer, &one.sentence, opened, english, ";");
    writer.close("}");
}

/// `text` as a doc comment holds it, which is HTML: what opens a tag of it, an
/// entity or a tag of Javadoc's is written as the entity it is, and so is what
/// would end the comment.
///
/// A backslash is one too, as `\u` begins an escape in a comment, and so is a
/// character that shows as nothing, which the writer would name after one.
fn documented(text: &str) -> String {
    text.chars()
        .map(|character| match character {
            '\n' => "\n".to_owned(),
            '&' | '<' | '>' | '@' => entity(character),
            _ if is_escaped(character) => entity(character),
            _ => character.to_string(),
        })
        .collect::<String>()
        .replace("*/", "*&#x2f;")
}

/// `character` by its code point, as HTML writes one.
fn entity(character: char) -> String {
    format!("&#x{:x};", u32::from(character))
}

/// Whether a literal writes `character` by an escape, for another reason than
/// that it is the literal's quote.
fn is_escaped(character: char) -> bool {
    character != '"' && literal(character.encode_utf8(&mut [0; 4])).starts_with("\"\\")
}

fn opened(when: &[When]) -> String {
    let asked = text::asked(when, variable, |number| format!("{number}L"), is);
    format!("if ({asked}) {{")
}

/// Whether the text `name` is `text`: `==` would ask whether they are one
/// object.
fn is(name: &str, text: &str) -> String {
    format!("{}.equals({name})", literal(text))
}

/// The name of the function of the message `id`, with a `_` after it where
/// Java keeps it or every class has a method of the name.
fn function_name(id: &str) -> String {
    let name = variable(id);
    if INHERITED.contains(&name.as_str()) {
        format!("{name}_")
    } else {
        name
    }
}

/// The name of the message or the argument `name`, with a `_` after it where
/// Java keeps it.
fn variable(name: &str) -> String {
    unkept(name, &KEYWORDS)
}

/// `text` as a string literal of Java's, which writes a character by the units
/// of its UTF-16, `\u202e`, two of them for one beyond the basic plane. None
/// of those is a quote, a backslash or the end of a line, which Java would
/// read as itself.
fn literal(text: &str) -> String {
    text::literal(text, |character| {
        character
            .encode_utf16(&mut [0; 2])
            .iter()
            .map(|unit| format!("\\u{unit:04x}"))
            .collect::<Vec<_>>()
            .concat()
    })
}

/// The expression that writes a sentence as a `String`: its words and its
/// values, joined. A number is a text first, as two beside each other would be
/// added.
fn english(pieces: &[Piece]) -> String {
    let joined: Vec<String> = pieces
        .iter()
        .map(|piece| match piece {
            Piece::Words(words) => literal(words),
            Piece::Value(name, ArgumentKind::Whole, _) => {
                format!("Long.toString({})", variable(name))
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
