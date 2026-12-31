//! How long a message is at its longest, as it is sent: in characters,
//! each Unicode scalar value one, with its arguments written in.
//!
//! A place that shows a message may cut what is longer than it takes: a
//! chat's button, a field of a form, a line of a notification. A message
//! in `en.toml` may say the most it is, and [`check`](crate::check) holds
//! every language to it. The words of a message are known; an argument's
//! are not, so each argument of a message that has a most says its own,
//! and the length is told, never guessed.

use std::collections::BTreeMap;

use lunarlight_messageformat::{Expression, Message, Operand, Part};

use crate::WITHHELD;

/// How long each value a message writes may be, by the name it writes it
/// by, and whether each is isolated, as a language read from the right
/// writes every value between two marks.
pub(crate) struct Measure<'m> {
    /// The most characters of each argument, by its name.
    pub(crate) most: &'m dyn Fn(&str) -> Option<u64>,
    /// Whether each value is written between two marks.
    pub(crate) isolated: bool,
}

/// The characters that stand in the place of a value its reader may not
/// see, which a private argument is written as no fewer of.
pub(crate) fn withheld() -> u64 {
    u64::try_from(WITHHELD.chars().count()).unwrap_or(u64::MAX)
}

/// The most characters `message` writes, its longest variant chosen in
/// each choice and each value as long as `measure` says it may be; nothing
/// where it writes a value whose length nobody says.
pub(crate) fn longest(message: &Message, measure: &Measure<'_>) -> Option<u64> {
    let mut known: BTreeMap<&str, u64> = BTreeMap::new();
    for declaration in message.declarations() {
        let length = value(&declaration.value, &known, measure)?;
        known.insert(&declaration.name, length);
    }
    pattern(message.pattern(), &known, measure)
}

/// The most characters `parts` write.
fn pattern(parts: &[Part], known: &BTreeMap<&str, u64>, measure: &Measure<'_>) -> Option<u64> {
    let mut length: u64 = 0;
    for part in parts {
        let more = match part {
            Part::Text(text) => characters(&text.text),
            Part::Expression(expression) => {
                let marks = if measure.isolated { 2 } else { 0 };
                value(expression, known, measure)?.saturating_add(marks)
            }
            // A mark in the text is no character of it.
            Part::Markup(_) => 0,
            Part::Select(select) => {
                let mut longest: u64 = 0;
                for variant in &select.variants {
                    longest = longest.max(pattern(&variant.pattern, known, measure)?);
                }
                longest
            }
        };
        length = length.saturating_add(more);
    }
    Some(length)
}

/// The most characters `expression` writes: a literal's own, and a
/// variable's as a declaration before it or its argument says.
fn value(
    expression: &Expression,
    known: &BTreeMap<&str, u64>,
    measure: &Measure<'_>,
) -> Option<u64> {
    match &expression.operand {
        Some(Operand::Literal(literal)) => Some(characters(literal)),
        Some(Operand::Variable(name)) => known
            .get(name.as_str())
            .copied()
            .or_else(|| (measure.most)(name)),
        None => None,
    }
}

/// How many characters `text` is.
fn characters(text: &str) -> u64 {
    u64::try_from(text.chars().count()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests;
