//! What a message has to be in a language `lunarlight-said` has no package
//! in, where the function of a message answers its English as a text.
//!
//! Such a text is made of texts, whole numbers in one run of digits and the
//! texts of other messages. A list, a length of time, a size and a number
//! with commas are written by `lunarlight-said`, and a text is quoted by it,
//! so a message with one is refused here and not written some other way.

use super::Told;
use super::sentence::{How, Piece, When};
use crate::ArgumentKind;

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
        ArgumentKind::Text | ArgumentKind::Whole | ArgumentKind::Name | ArgumentKind::Message
    )
}
