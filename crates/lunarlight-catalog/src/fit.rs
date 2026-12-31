//! Which of `MessageFormat` 2's functions write which kind of argument.

use lunarlight_messageformat::{Declaration, Expression, Function, Message, Operand, Part};

use crate::ArgumentKind;

/// The function that writes a text in double quotes with what hides in it
/// escaped, as Rust's `{:?}` does: how a message quotes a text a stranger
/// sent. It is none of `MessageFormat`'s own, so it is in a namespace.
pub const QUOTED: &str = "lunarlight:quoted";

/// The functions that write an argument of `kind`, beside none at all,
/// which writes any as it is written plainly.
const fn functions(kind: ArgumentKind) -> &'static [&'static str] {
    match kind {
        ArgumentKind::Text => &["string", QUOTED],
        ArgumentKind::Phrase | ArgumentKind::Name => &["string"],
        ArgumentKind::Whole => &["integer", "number", "offset"],
        ArgumentKind::Decimal => &["currency", "integer", "number", "percent"],
        ArgumentKind::Instant => &["date", "datetime", "time"],
        ArgumentKind::Lasting
        | ArgumentKind::Bytes
        | ArgumentKind::List
        | ArgumentKind::Message => &[],
    }
}

/// Each variable `message` writes or chooses by, with the function it does
/// so with, in the order they are written.
pub(crate) fn uses(message: &Message) -> Vec<(&str, Option<&Function>)> {
    let mut found = Vec::new();
    let declared = message.declarations().iter();
    for Declaration { value, .. } in declared {
        found.extend(used(value));
    }
    let mut waiting = vec![message.pattern()];
    while let Some(pattern) = waiting.pop() {
        for part in pattern {
            match part {
                Part::Expression(expression) => found.extend(used(expression)),
                Part::Select(select) => {
                    found.extend(select.selectors.iter().filter_map(used));
                    waiting.extend(select.variants.iter().map(|variant| &*variant.pattern));
                }
                Part::Text(_) | Part::Markup(_) => {}
            }
        }
    }
    found
}

/// The variable `expression` writes, with the function it does so with.
pub(crate) fn used(expression: &Expression) -> Option<(&str, Option<&Function>)> {
    match &expression.operand {
        Some(Operand::Variable(name)) => Some((name, expression.function.as_ref())),
        _ => None,
    }
}

/// Whether `function` writes an argument of `kind`.
pub(crate) fn fits(kind: ArgumentKind, function: &Function) -> bool {
    functions(kind).contains(&function.name.as_str())
}

/// Whether each place `message` writes the argument `name` introduces it: by
/// a colon before it or a quote it opens in, or as [`QUOTED`] writes it.
pub(crate) fn introduced(message: &Message, name: &str) -> bool {
    let mut waiting = vec![message.pattern()];
    while let Some(pattern) = waiting.pop() {
        let mut before = "";
        for part in pattern {
            let text = std::mem::take(&mut before);
            match part {
                Part::Text(written) => before = &written.text,
                Part::Expression(expression) => {
                    if let Some((written, function)) = used(expression)
                        && written == name
                        && function.is_none_or(|function| function.name != QUOTED)
                        && !text.trim_end().ends_with(OPENING)
                    {
                        return false;
                    }
                }
                Part::Select(select) => {
                    waiting.extend(select.variants.iter().map(|variant| &*variant.pattern));
                }
                Part::Markup(_) => before = text,
            }
        }
    }
    true
}

/// What the text before somebody else's words ends in: a colon, as wide as
/// Chinese and Japanese write it too, or a quote that opens.
const OPENING: [char; 12] = [
    ':', '\u{ff1a}', '"', '\'', '`', '\u{201c}', '\u{201e}', '\u{2018}', '\u{201a}', '\u{ab}',
    '\u{bb}', '\u{300c}',
];
