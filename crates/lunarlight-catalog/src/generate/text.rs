//! What a message has to be in a language `lunarlight-said` has no package
//! in, where the function of a message answers its English as a text, and what
//! the files of such languages have in common.
//!
//! Such a text is made of texts, whole numbers in one run of digits and the
//! texts of other messages. A list, a length of time, a size and a number
//! with commas are written by `lunarlight-said`, and a text is quoted by it,
//! so a message with one is refused here and not written some other way.

use lunarlight_codegen::Writer;

use super::Told;
use super::sentence::{How, Piece, Sentence, When};
use crate::{ArgumentKind, Entry};

/// The comment at the head of a file, in the form Go's tools know a file
/// nobody edits by, and which says the same to a reader of any language.
pub(super) const HEAD: &str = concat!(
    "Code generated from `messages/en.toml` by `lunarlight-catalog`. ",
    "DO NOT EDIT.",
);

/// What a file is of.
pub(super) const ABOUT: &str = concat!(
    "What this package says to a person, each message a function of its arguments\n",
    "that answers its English, a private argument in it too. A test fails where\n",
    "the crate's catalog says another thing.",
);

/// Why no function of `one` answers its English as a text, where none does.
pub(super) fn refused(one: &Told<'_>) -> Option<String> {
    let mut arguments = one.entry.arguments().iter();
    if let Some(argument) = arguments.find(|argument| !is_plain(argument.kind())) {
        let (name, kind) = (argument.name(), argument.kind().name());
        return Some(format!(
            "${name} is a {kind}, which only lunarlight-said writes, and the language has none"
        ));
    }
    let chosen = one.sentence.chosen.iter();
    let pieces = chosen.clone().flat_map(|(_, pieces)| pieces);
    for piece in pieces.chain(&one.sentence.otherwise) {
        let how = match piece {
            Piece::Words(_) | Piece::Value(_, _, How::Plain) => continue,
            Piece::Value(name, _, How::Quoted) => format!("${name} in quotes"),
            Piece::Value(name, _, How::Grouped) => format!("${name} with commas"),
        };
        return Some(format!(
            "it writes {how}, as only lunarlight-said does, and the language has none"
        ));
    }
    let numbers = chosen
        .flat_map(|(when, _)| when)
        .filter_map(|when| match when {
            When::Exactly(_, number) => Some(number),
            When::One(_) | When::Many(_) | When::Is(..) => None,
        });
    numbers
        .into_iter()
        .find(|number| i64::try_from(**number).is_err())
        .map(|number| format!("it chooses by {number}, which 64 bits do not hold"))
}

/// Whether an argument of `kind` is one the language itself writes.
const fn is_plain(kind: ArgumentKind) -> bool {
    matches!(
        kind,
        ArgumentKind::Text
            | ArgumentKind::Phrase
            | ArgumentKind::Whole
            | ArgumentKind::Name
            | ArgumentKind::Message
    )
}

/// The name of the type that holds the functions of `file`, which is named
/// after it: the file's own without `.` and `extension`, where it begins with
/// a capital and has ASCII letters and digits alone. None of `taken` is one,
/// the names the language keeps and those of the types the functions name.
pub(super) fn holder<'f>(file: &'f str, extension: &str, taken: &[&str]) -> Option<&'f str> {
    let name = file.rsplit('/').next()?;
    let name = name.strip_suffix(extension)?.strip_suffix('.')?;
    let is_one = name.starts_with(|first: char| first.is_ascii_uppercase())
        && name.chars().all(|one| one.is_ascii_alphanumeric())
        && !taken.contains(&name);
    is_one.then_some(name)
}

/// Writes what a function of `sentence` answers: a condition for each variant
/// that has one, opened as `opened` writes it, and the variant that is left.
/// `english` is the expression of a variant, and `end` what a statement ends
/// with.
pub(super) fn answers(
    writer: &mut Writer,
    sentence: &Sentence,
    opened: fn(&[When]) -> String,
    english: fn(&[Piece]) -> String,
    end: &str,
) {
    for (when, pieces) in &sentence.chosen {
        writer
            .open(&opened(when))
            .line(&format!("return {}{end}", english(pieces)))
            .close("}");
    }
    writer.line(&format!("return {}{end}", english(&sentence.otherwise)));
}

/// The type of each argument of `entry` and its name in the function, a number
/// one of `whole` and any other a `text`.
pub(super) fn parameters<'e>(
    entry: &'e Entry,
    whole: &'static str,
    text: &'static str,
) -> impl Iterator<Item = (&'static str, &'e str)> {
    entry.arguments().iter().map(move |argument| {
        let ty = match argument.kind() {
            ArgumentKind::Whole => whole,
            _ => text,
        };
        (ty, argument.name())
    })
}

/// All of `when` as a condition of a language that writes one with `&&` and
/// `||`: a condition of two parts is in parentheses beside another, and in
/// none alone. `variable` is the name of an argument in the function, `number`
/// a whole number as the language writes one, and `is` whether the text of the
/// first name is the second.
pub(super) fn asked(
    when: &[When],
    variable: fn(&str) -> String,
    number: fn(i128) -> String,
    is: fn(&str, &str) -> String,
) -> String {
    let alone = when.len() == 1;
    let (one, minus_one) = (number(1), number(-1));
    let asked: Vec<String> = when
        .iter()
        .map(|when| match when {
            When::Exactly(name, exactly) => format!("{} == {}", variable(name), number(*exactly)),
            When::One(name) => {
                let name = variable(name);
                let singular = format!("{name} == {one} || {name} == {minus_one}");
                if alone {
                    singular
                } else {
                    format!("({singular})")
                }
            }
            When::Many(name) => {
                let name = variable(name);
                format!("{name} != {one} && {name} != {minus_one}")
            }
            When::Is(name, _, text) => is(&variable(name), text),
        })
        .collect();
    asked.join(" && ")
}
