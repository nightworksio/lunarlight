//! A module of a Rust crate, over `lunarlight-said`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::iter::once;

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
    for line in imports(told) {
        writer.line(&line);
    }
    for one in told {
        writer.blank();
        function(&mut writer, one);
    }
    writer.finish()
}

/// The lines that import what the functions name of `lunarlight-said`. A type
/// that every function naming it is behind a feature for is behind the same:
/// without them nothing would use it, which a compiler warns of.
fn imports(told: &[&Told<'_>]) -> Vec<String> {
    let mut uses: BTreeMap<&str, BTreeSet<Vec<&str>>> = BTreeMap::new();
    for one in told {
        let declared = one.entry.arguments().iter();
        let held = declared.filter_map(|argument| held(argument.kind(), one.open));
        let mut behind = one.features.clone();
        behind.sort_unstable();
        for name in once(one.answered()).chain(held) {
            uses.entry(name).or_default().insert(behind.clone());
        }
    }
    // By what they are behind, those behind nothing first.
    let mut lines: BTreeMap<Option<String>, Vec<&str>> = BTreeMap::new();
    for (name, behind) in uses {
        lines.entry(either(&behind)).or_default().push(name);
    }
    lines
        .into_iter()
        .flat_map(|(behind, names)| {
            let imported = match names.as_slice() {
                [one] => format!("use lunarlight_said::{one};"),
                many => format!("use lunarlight_said::{{{}}};", many.join(", ")),
            };
            behind
                .map(|behind| format!("#[cfg({behind})]"))
                .into_iter()
                .chain(once(imported))
        })
        .collect()
}

/// The condition that holds where the features of one of `behind` are all
/// there, or nothing where one of them needs none. One that needs all another
/// does and more says nothing beside it.
fn either(behind: &BTreeSet<Vec<&str>>) -> Option<String> {
    let least = behind.iter().filter(|one| {
        let covers = |other: &Vec<&str>| other.iter().all(|feature| one.contains(feature));
        !behind.iter().any(|other| other != *one && covers(other))
    });
    let conditions: Option<Vec<String>> = least.map(|one| every(one)).collect();
    let conditions = conditions?;
    Some(match conditions.as_slice() {
        [one] => one.clone(),
        many => format!("any({})", many.join(", ")),
    })
}

/// The condition that holds where each of `features` is there, or nothing
/// where there is none.
fn every(features: &[&str]) -> Option<String> {
    let named: Vec<String> = features
        .iter()
        .map(|feature| {
            format!(
                "feature = {}",
                Language::Rust.literal(feature, Style::default())
            )
        })
        .collect();
    match named.as_slice() {
        [] => None,
        [one] => Some(one.clone()),
        many => Some(format!("all({})", many.join(", "))),
    }
}

/// The type of `lunarlight-said` an argument of `kind` is handed over as,
/// where it is one of that crate's. A message within one that is `open` is
/// open too.
const fn held(kind: ArgumentKind, open: bool) -> Option<&'static str> {
    match kind {
        ArgumentKind::Text => None,
        ArgumentKind::Phrase => Some("Phrase"),
        ArgumentKind::Whole => Some("Whole"),
        ArgumentKind::Decimal => Some("Decimal"),
        ArgumentKind::Instant => Some("Instant"),
        ArgumentKind::Lasting => Some("Lasting"),
        ArgumentKind::Bytes => Some("ByteSize"),
        ArgumentKind::List => Some("List"),
        ArgumentKind::Name => Some("Name"),
        ArgumentKind::Message if open => Some("Sentence"),
        ArgumentKind::Message => Some("Says"),
    }
}

/// How many lifetimes a parameter of `kind` has: a borrowed sentence is
/// written with its own beside the borrow's.
const fn lifetimes(kind: ArgumentKind, open: bool) -> usize {
    match kind {
        ArgumentKind::Message if open => 2,
        _ if borrows(kind) => 1,
        _ => 0,
    }
}

/// Whether an argument of `kind` is borrowed from whoever hands it over.
const fn borrows(kind: ArgumentKind) -> bool {
    matches!(
        kind,
        ArgumentKind::Text
            | ArgumentKind::Phrase
            | ArgumentKind::Decimal
            | ArgumentKind::Instant
            | ArgumentKind::List
            | ArgumentKind::Message
    )
}

fn function(writer: &mut Writer, one: &Told<'_>) {
    let arguments = one.entry.arguments();
    writer.doc(&doc(one));
    if let Some(behind) = every(&one.features) {
        writer.line(&format!("#[cfg({behind})]"));
    }
    // One lifetime is left out, as every one that can be is; two that are
    // tied to one answer are named.
    let borrowed: usize = arguments
        .iter()
        .map(|argument| lifetimes(argument.kind(), one.open))
        .sum();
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
                ty(argument.kind(), one.open, tied)
            )
        })
        .collect();
    let constant = if arguments.is_empty() { "const " } else { "" };
    writer.open(&format!(
        "pub(crate) {constant}fn {}{named}({}) -> {}<{answered}> {{",
        Language::Rust.unreserved(&snake(one.entry.id()), Place::Function),
        parameters.join(", "),
        one.answered()
    ));
    body(writer, one);
    writer.close("}");
}

fn body(writer: &mut Writer, one: &Told<'_>) {
    let (id, arguments) = (
        Language::Rust.literal(&one.id, Style::default()),
        one.entry.arguments(),
    );
    let answered = one.answered();
    let Sentence { chosen, otherwise } = &one.sentence;
    if arguments.is_empty() {
        // With no argument there is no value to write.
        let english = words(otherwise).unwrap_or_default();
        let english = Language::Rust.literal(&english, Style::default());
        writer.line(&format!("{answered}::plain({id}, {english})"));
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
        .line(&format!("{answered}::new({id}, english)"))
        .indent();
    for argument in arguments {
        let marked = match argument.marking() {
            Marking::Public => "public",
            Marking::Private => "private",
        };
        let name = variable(argument.name());
        let value = match argument.kind() {
            // A sentence is an argument by its own conversion.
            ArgumentKind::Message if !one.open => format!("{name}.said()"),
            _ => name,
        };
        writer.line(&format!(
            ".{marked}({}, {value})",
            Language::Rust.literal(argument.name(), Style::default())
        ));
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
                ArgumentKind::Phrase | ArgumentKind::Name => ".as_str()",
                _ => "",
            };
            if text.is_empty() {
                format!("{}{read}.is_empty()", variable(name))
            } else {
                format!(
                    "{}{read} == {}",
                    variable(name),
                    Language::Rust.literal(text, Style::default())
                )
            }
        }
    }
}

fn ty(kind: ArgumentKind, open: bool, tied: &str) -> String {
    let life = if tied.is_empty() { "'_" } else { "'m" };
    match (kind, held(kind, open)) {
        (ArgumentKind::Whole, _) => "impl Into<Whole>".to_owned(),
        (ArgumentKind::Message, _) if open => format!("&{tied}Sentence<{life}>"),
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

/// The words of a sentence, or nothing where it has a value in it.
fn words(pieces: &[Piece]) -> Option<String> {
    let words = pieces.iter().map(|piece| match piece {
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
    if let Some(words) = words(pieces) {
        return format!(
            "String::from({})",
            Language::Rust.literal(&words, Style::default())
        );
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
    format!(
        "format!({}{given})",
        Language::Rust.literal(&format, Style::default())
    )
}
