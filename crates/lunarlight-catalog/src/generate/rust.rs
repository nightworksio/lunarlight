//! A module of a Rust crate, over `lunarlight-said`.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use lunarlight_codegen::{Language, Place, Style, Writer};
use lunarlight_said::Marking;

use super::sentence::{How, Piece, Sentence, When};
use super::{Told, doc, snake};
use crate::ArgumentKind;

/// The module's own doc.
const HEAD: &str = concat!(
    "What this crate says to a person, each message a function of its arguments.\n",
    "\n",
    "Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test\n",
    "fails where the two differ.",
);

/// The name each function holds the English by, which no argument has.
const ENGLISH: &str = "english";

pub(super) fn module(told: &[&Told<'_>]) -> String {
    let mut writer = Writer::new(Language::Rust);
    writer.module_doc(HEAD).blank();
    let mut names = BTreeSet::from(["Message"]);
    let declared = told.iter().flat_map(|one| one.entry.arguments());
    names.extend(declared.filter_map(|argument| held(argument.kind())));
    let names: Vec<&str> = names.into_iter().collect();
    writer.line(&match names.as_slice() {
        [one] => format!("use lunarlight_said::{one};"),
        many => format!("use lunarlight_said::{{{}}};", many.join(", ")),
    });
    for one in told {
        writer.blank();
        function(&mut writer, one);
    }
    writer.finish()
}

/// The type of `lunarlight-said` an argument of `kind` is handed over as,
/// where it is one of that crate's.
const fn held(kind: ArgumentKind) -> Option<&'static str> {
    match kind {
        ArgumentKind::Text => None,
        ArgumentKind::Whole => Some("Whole"),
        ArgumentKind::Decimal => Some("Decimal"),
        ArgumentKind::Instant => Some("Instant"),
        ArgumentKind::Lasting => Some("Lasting"),
        ArgumentKind::Bytes => Some("ByteSize"),
        ArgumentKind::List => Some("List"),
        ArgumentKind::Name => Some("Name"),
        ArgumentKind::Message => Some("Says"),
    }
}

/// Whether an argument of `kind` is borrowed from whoever hands it over.
const fn borrows(kind: ArgumentKind) -> bool {
    matches!(
        kind,
        ArgumentKind::Text
            | ArgumentKind::Decimal
            | ArgumentKind::Instant
            | ArgumentKind::List
            | ArgumentKind::Message
    )
}

fn function(writer: &mut Writer, one: &Told<'_>) {
    let arguments = one.entry.arguments();
    writer.doc(&doc(one));
    match one.features.as_slice() {
        [] => {}
        [feature] => {
            writer.line(&format!("#[cfg(feature = {})]", literal(feature)));
        }
        many => {
            let every: Vec<String> = many
                .iter()
                .map(|feature| format!("feature = {}", literal(feature)))
                .collect();
            writer.line(&format!("#[cfg(all({}))]", every.join(", ")));
        }
    }
    // One lifetime is left out, as every one that can be is; two that are
    // tied to one answer are named.
    let borrowed = arguments.iter().filter(|one| borrows(one.kind())).count();
    let (named, tied, answered) = match borrowed {
        0 => ("", "", "'static"),
        1 => ("", "", "'_"),
        _ => ("<'m>", "'m ", "'m"),
    };
    let parameters: Vec<String> = arguments
        .iter()
        .map(|argument| {
            format!(
                "{}: {}",
                variable(argument.name()),
                ty(argument.kind(), tied)
            )
        })
        .collect();
    let constant = if arguments.is_empty() { "const " } else { "" };
    writer.open(&format!(
        "pub(crate) {constant}fn {}{named}({}) -> Message<{answered}> {{",
        Language::Rust.unreserved(&snake(one.entry.id()), Place::Function),
        parameters.join(", ")
    ));
    body(writer, one);
    writer.close("}");
}

fn body(writer: &mut Writer, one: &Told<'_>) {
    let (id, arguments) = (literal(&one.id), one.entry.arguments());
    let Sentence { chosen, otherwise } = &one.sentence;
    if arguments.is_empty() {
        let english = literal(&words(otherwise));
        writer.line(&format!("Message::plain({id}, {english})"));
        return;
    }
    let whole = arguments
        .iter()
        .filter(|argument| argument.kind() == ArgumentKind::Whole);
    for argument in whole {
        let name = variable(argument.name());
        writer.line(&format!("let {name}: Whole = {name}.into();"));
    }
    if chosen.is_empty() {
        writer.line(&format!("let english = {};", said(otherwise)));
    } else {
        let mut opening = "let english = if";
        for (when, pieces) in chosen {
            let asked: Vec<String> = when.iter().map(condition).collect();
            let asked = asked.join(" && ");
            writer.open(&format!("{opening} {asked} {{"));
            writer.line(&said(pieces)).dedent();
            opening = "} else if";
        }
        writer.open("} else {").line(&said(otherwise)).close("};");
    }
    writer
        .line(&format!("Message::new({id}, english)"))
        .indent();
    for argument in arguments {
        let marked = match argument.marking() {
            Marking::Public => "public",
            Marking::Private => "private",
        };
        let name = variable(argument.name());
        let value = match argument.kind() {
            ArgumentKind::Message => format!("{name}.said()"),
            _ => name,
        };
        writer.line(&format!(".{marked}({}, {value})", literal(argument.name())));
    }
    writer.dedent();
}

fn condition(when: &When) -> String {
    match when {
        When::Exactly(name, number) => format!("{}.get() == {number}", variable(name)),
        When::One(name) => format!("{}.is_one()", variable(name)),
        When::Many(name) => format!("{}.is_many()", variable(name)),
        When::Is(name, kind, text) => {
            let read = match kind {
                ArgumentKind::Name => ".as_str()",
                _ => "",
            };
            if text.is_empty() {
                format!("{}{read}.is_empty()", variable(name))
            } else {
                format!("{}{read} == {}", variable(name), literal(text))
            }
        }
    }
}

fn ty(kind: ArgumentKind, tied: &str) -> String {
    let life = if tied.is_empty() { "'_" } else { "'m" };
    match (kind, held(kind)) {
        (ArgumentKind::Whole, _) => "impl Into<Whole>".to_owned(),
        (ArgumentKind::Message, _) => format!("&{tied}dyn Says"),
        (_, None) => format!("&{tied}str"),
        (_, Some(name)) if borrows(kind) => format!("{name}<{life}>"),
        (_, Some(name)) => name.to_owned(),
    }
}

/// The name of the argument `name` in the function: one that Rust keeps has
/// a `_` after it, as a raw name is none a format string captures.
fn variable(name: &str) -> String {
    if name == ENGLISH || Language::Rust.is_reserved(name, Place::Variable) {
        format!("{name}_")
    } else {
        name.to_owned()
    }
}

fn literal(text: &str) -> String {
    Language::Rust.literal(text, Style::default())
}

/// The words of a sentence with no value in it.
fn words(pieces: &[Piece]) -> String {
    let words = pieces.iter().filter_map(|piece| match piece {
        Piece::Words(words) => Some(words.as_str()),
        Piece::Value(..) => None,
    });
    words.collect()
}

/// The expression that writes a sentence as a `String`.
fn said(pieces: &[Piece]) -> String {
    if let [Piece::Value(name, ArgumentKind::Text, How::Plain)] = pieces {
        return format!("String::from({})", variable(name));
    }
    if pieces.iter().all(|piece| matches!(piece, Piece::Words(_))) {
        return format!("String::from({})", literal(&words(pieces)));
    }
    let mut format = String::new();
    let mut given = String::new();
    for piece in pieces {
        // Writing to a `String` cannot fail.
        let _ = match piece {
            Piece::Words(words) => {
                format.push_str(&words.replace('{', "{{").replace('}', "}}"));
                Ok(())
            }
            Piece::Value(name, _, How::Plain) => write!(format, "{{{}}}", variable(name)),
            Piece::Value(name, _, How::Quoted) => write!(format, "{{{}:?}}", variable(name)),
            Piece::Value(name, _, How::Grouped) => {
                format.push_str("{}");
                write!(given, ", {}.grouped()", variable(name))
            }
        };
    }
    format!("format!({}{given})", literal(&format))
}
