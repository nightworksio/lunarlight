//! A module of a Python package, whose functions answer the English of each
//! message as a `str`.

use lunarlight_codegen::{Language, Place, Style, Writer};

use super::sentence::{Piece, Sentence, When};
use super::{Told, doc, snake};
use crate::ArgumentKind;

/// The module's own doc.
const HEAD: &str = concat!(
    "What this package says to a person, each message a function of its arguments that answers its\n",
    "English, a private argument in it too.\n",
    "\n",
    "Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by\n",
    "hand: a test fails where the two differ.",
);

/// What has a formatter pass the module over, which is laid out one way, and
/// a linter leave its long lines, and say nothing where it has none.
const PASSED_OVER: &str = "fmt: off\nruff: noqa: E501, RUF100";

/// The names a function calls or declares a type by, which none of its own
/// has.
const OWN: [&str; 3] = ["abs", "int", "str"];

pub(super) fn module(told: &[&Told<'_>]) -> String {
    let mut writer = Writer::new(Language::Python);
    writer.module_doc(HEAD).blank().comment(PASSED_OVER);
    for one in told {
        writer.blank().blank();
        function(&mut writer, one);
    }
    writer.finish()
}

fn function(writer: &mut Writer, one: &Told<'_>) {
    let Sentence { chosen, otherwise } = &one.sentence;
    let parameters: Vec<String> = one
        .entry
        .arguments()
        .iter()
        .map(|argument| {
            let ty = match argument.kind() {
                ArgumentKind::Whole => "int",
                _ => "str",
            };
            format!("{}: {ty}", variable(argument.name()))
        })
        .collect();
    writer
        .open(&format!(
            "def {}({}) -> str:",
            unowned(&snake(one.entry.id()), Place::Function),
            parameters.join(", ")
        ))
        .doc(&doc(one));
    for (when, pieces) in chosen {
        let asked: Vec<String> = when.iter().map(condition).collect();
        writer
            .open(&format!("if {}:", asked.join(" and ")))
            .line(&format!("return {}", english(pieces)))
            .dedent();
    }
    writer
        .line(&format!("return {}", english(otherwise)))
        .dedent();
}

fn condition(when: &When) -> String {
    match when {
        When::Exactly(name, number) => format!("{} == {number}", variable(name)),
        When::One(name) => format!("abs({}) == 1", variable(name)),
        When::Many(name) => format!("abs({}) != 1", variable(name)),
        When::Is(name, _, text) => format!(
            "{} == {}",
            variable(name),
            Language::Python.literal(text, Style::default())
        ),
    }
}

/// The name of the argument `name` in the function.
fn variable(name: &str) -> String {
    unowned(name, Place::Variable)
}

/// `name`, with a `_` after it where the module or the language keeps it.
fn unowned(name: &str, place: Place) -> String {
    if OWN.contains(&name) {
        format!("{name}_")
    } else {
        Language::Python.unreserved(name, place).into_owned()
    }
}

/// The expression that writes a sentence as a `str`: a literal of words
/// alone, a value alone as it is, and an f-string of anything else.
fn english(pieces: &[Piece]) -> String {
    let literal = |text: &str| Language::Python.literal(text, Style::default());
    match pieces {
        [] => return literal(""),
        [Piece::Words(words)] => return literal(words),
        [Piece::Value(name, ArgumentKind::Whole, _)] => {
            return format!("str({})", variable(name));
        }
        [Piece::Value(name, ..)] => return variable(name),
        _ => {}
    }
    let template: String = pieces
        .iter()
        .map(|piece| match piece {
            Piece::Words(words) => words.replace('{', "{{").replace('}', "}}"),
            Piece::Value(name, ..) => format!("{{{}}}", variable(name)),
        })
        .collect();
    // A name is written as itself in a literal, so what is between braces is
    // the code it was.
    format!("f{}", literal(&template))
}
