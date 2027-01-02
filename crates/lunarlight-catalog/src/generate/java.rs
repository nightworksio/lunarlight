//! A file of a Java package, whose class has a function for each message that
//! answers its English as a `String`, or a constant that is it where the
//! message has no arguments.

use lunarlight_codegen::{Casing, Language, Place, Style, Writer};

use super::sentence::{Piece, When};
use super::text::{self, ABOUT, HEAD, parameters};
use super::{Told, camel, note, snake};
use crate::ArgumentKind;
use crate::read::named;

/// What the class says of itself beside what each language's file does.
const CONSTANT: &str = "A message of no arguments is a constant.";

/// The types a function names, neither of which is the class it is in.
const TYPES: [&str; 2] = ["Long", "String"];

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
            .all(|part| named(part) && !Language::Java.is_reserved(part, Place::Variable));
    is_one.then(|| (package.join("."), class))
}

pub(super) fn module(package: &str, class: &str, told: &[&Told<'_>]) -> String {
    let mut writer = Writer::new(Language::Java);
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

/// `text` as the words of a doc comment, which is HTML: what opens a tag of it,
/// an entity or a tag of Javadoc's is written as the entity it is.
fn documented(text: &str) -> String {
    text.replace('&', "&#x26;")
        .replace('<', "&#x3c;")
        .replace('>', "&#x3e;")
        .replace('@', "&#x40;")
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
    let name = camel(id);
    Language::Java
        .unreserved(&name, Place::Function)
        .into_owned()
}

/// The name of the argument `name`, with a `_` after it where Java keeps it.
fn variable(name: &str) -> String {
    let name = camel(name);
    Language::Java
        .unreserved(&name, Place::Variable)
        .into_owned()
}

/// `text` as a string literal of Java's.
fn literal(text: &str) -> String {
    Language::Java.literal(text, Style::default())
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
