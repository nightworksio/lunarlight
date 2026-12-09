//! ICU's and MF2's placeholders, read from the tree [`Message::parse`]
//! gives.

use super::scan::{Found, Read, refused, slice};
use super::{MOST_PLACEHOLDERS, Placeholder, PlaceholderErrorKind, PlaceholderKind};
use crate::name::in_name;
use crate::{Expression, Message, MessageError, Operand, Part, Span, Syntax};
use std::collections::BTreeMap;

/// `text` read in `syntax`, or the first of its errors.
fn parsed(text: &str, syntax: Syntax) -> Read<Message> {
    Message::parse(text, syntax).or_else(|errors| {
        let first = errors.first().map_or(
            (crate::ErrorKind::TooLong, 0..text.len()),
            |MessageError { reason, span }| (*reason, span.clone()),
        );
        refused(PlaceholderErrorKind::Message(first.0), first.1)
    })
}

/// The placeholders of an ICU message.
pub(super) fn icu(text: &str) -> Read<Vec<Placeholder>> {
    let message = parsed(text, Syntax::One)?;
    let mut found = Found::default();
    one(text, message.pattern(), &mut found)?;
    Ok(found.placeholders)
}

/// The placeholders of an MF2 message.
pub(super) fn mf2(text: &str) -> Read<Vec<Placeholder>> {
    let message = parsed(text, Syntax::Two)?;
    let mut found = Found::default();
    two(text, message.pattern(), &declared(&message), &mut found)?;
    Ok(found.placeholders)
}

/// What a variable of an MF2 message reads: the argument, where it reads
/// one, and the function it is formatted with, where one is named.
#[derive(Clone)]
struct Reads {
    argument: Option<String>,
    function: Option<String>,
}

/// What each declared variable reads, as its declaration says. A local
/// reads what the variable it is made of reads, formatted with its own
/// function or that one's, and a local of a literal reads no argument.
/// What a translation names its locals is its own business, so a
/// placeholder of one is about the argument under it.
fn declared(message: &Message) -> BTreeMap<String, Reads> {
    let mut reads: BTreeMap<String, Reads> = BTreeMap::new();
    for declaration in message.declarations() {
        let value = &declaration.value;
        let function = value
            .function
            .as_ref()
            .map(|function| function.name.clone());
        let read = match variable(value) {
            Some(name) => {
                let under = reads.get(name).cloned().unwrap_or_else(|| Reads {
                    argument: Some(name.clone()),
                    function: None,
                });
                Reads {
                    argument: under.argument,
                    function: function.or(under.function),
                }
            }
            None => Reads {
                argument: None,
                function,
            },
        };
        reads.insert(declaration.name.clone(), read);
    }
    reads
}

/// The argument an ICU name refers to, as ICU's `MessagePattern` reads
/// it: a name of ASCII digits alone is a place, which ICU refuses with a
/// `0` before it, and any other is a name. The argument's placeholder is
/// at `span`.
fn argument(name: &str, span: &Span) -> Read<PlaceholderKind> {
    if name.is_empty() || !name.bytes().all(|digit| digit.is_ascii_digit()) {
        return Ok(PlaceholderKind::Named(name.to_owned()));
    }
    if name.len() > 1 && name.starts_with('0') {
        return refused(PlaceholderErrorKind::BadName, span.clone());
    }
    name.parse()
        .ok()
        .filter(|place| *place <= MOST_PLACEHOLDERS)
        .map_or_else(
            || refused(PlaceholderErrorKind::TooLarge, span.clone()),
            |place| Ok(PlaceholderKind::Positional(place)),
        )
}

/// What an ICU argument says after its name, as it is written: its type,
/// in small letters, and the rest after the comma that follows the name.
/// `{amount, number, ::currency}` says `number` and `number, ::currency`.
fn head(written: &str) -> (Option<String>, &str) {
    let inside = written
        .strip_prefix('{')
        .and_then(|inside| inside.strip_suffix('}'))
        .unwrap_or_default();
    let Some((_, rest)) = inside.split_once(',') else {
        return (None, "");
    };
    let rest = rest.trim();
    let kind: String = rest
        .chars()
        .take_while(|character| character.is_alphanumeric() || *character == '_')
        .collect();
    (Some(kind.to_lowercase()), rest)
}

/// The type and offset of a plural or a select, as `{count, plural,
/// offset:1 …}` writes them: `plural, offset:1`.
fn select_format(rest: &str, kind: &str) -> String {
    let after = rest
        .get(kind.len()..)
        .unwrap_or_default()
        .trim_start()
        .strip_prefix(',')
        .unwrap_or_default()
        .trim_start();
    let Some(offset) = after.strip_prefix("offset:") else {
        return kind.to_owned();
    };
    let offset = offset.trim_start();
    let digits: String = offset.chars().take_while(char::is_ascii_digit).collect();
    format!("{kind}, offset:{digits}")
}

/// The variable an expression takes, if it takes one.
fn variable(expression: &Expression) -> Option<&String> {
    match &expression.operand {
        Some(Operand::Variable(name)) => Some(name),
        _ => None,
    }
}

fn one(text: &str, pattern: &[Part], found: &mut Found) -> Read<()> {
    for part in pattern {
        match part {
            Part::Expression(
                expression @ Expression {
                    operand: Some(Operand::Variable(name)),
                    ..
                },
            ) => {
                let written = slice(text, expression.span.clone());
                let (format, conversion) = if written == "#" {
                    ("#".to_owned(), Some("number".to_owned()))
                } else {
                    let (kind, rest) = head(written);
                    (rest.to_owned(), kind)
                };
                found.push(Placeholder {
                    kind: argument(name, &expression.span)?,
                    span: expression.span.clone(),
                    format,
                    conversion,
                })?;
            }
            Part::Select(select) => {
                // An ICU select is always on an argument, which is what it
                // takes.
                let on = select.selectors.first().and_then(variable);
                on.map(|name| {
                    let (kind, rest) = head(slice(text, select.span.clone()));
                    let kind = kind.unwrap_or_default();
                    found.push(Placeholder {
                        kind: argument(name, &select.span)?,
                        span: select.span.clone(),
                        format: select_format(rest, &kind),
                        conversion: Some(kind),
                    })
                })
                .transpose()?;
                for variant in &select.variants {
                    one(text, &variant.pattern, found)?;
                }
            }
            Part::Text(_) | Part::Markup(_) | Part::Expression(_) => {}
        }
    }
    Ok(())
}

/// What an MF2 expression says after its variable, as it is written:
/// `:number minimumFractionDigits=2` of `{$count :number
/// minimumFractionDigits=2}`.
fn after_variable<'t>(text: &'t str, expression: &Expression) -> &'t str {
    let written = slice(text, expression.span.clone());
    let inside = written
        .strip_prefix('{')
        .and_then(|inside| inside.strip_suffix('}'))
        .unwrap_or_default()
        .trim_start();
    // The name may be written in another form than the tree holds it in,
    // which is NFC, so what follows it is found after the characters of a
    // name.
    let rest = inside.strip_prefix('$').unwrap_or_default();
    let length = rest
        .char_indices()
        .find(|(_, character)| !in_name(*character))
        .map_or(rest.len(), |(at, _)| at);
    rest.get(length..).unwrap_or_default().trim()
}

fn two(
    text: &str,
    pattern: &[Part],
    reads: &BTreeMap<String, Reads>,
    found: &mut Found,
) -> Read<()> {
    for part in pattern {
        match part {
            // An expression of a literal alone, of a function alone, or of
            // a local of a literal, takes no argument.
            Part::Expression(expression) => {
                let read = variable(expression).map(|name| {
                    reads.get(name).cloned().unwrap_or_else(|| Reads {
                        argument: Some(name.clone()),
                        function: None,
                    })
                });
                let Some(Reads {
                    argument: Some(argument),
                    function,
                }) = read
                else {
                    continue;
                };
                let own = expression.function.as_ref();
                found.push(Placeholder {
                    span: expression.span.clone(),
                    kind: PlaceholderKind::Named(argument),
                    format: after_variable(text, expression).to_owned(),
                    conversion: own.map(|function| function.name.clone()).or(function),
                })?;
            }
            Part::Markup(markup) => {
                let format = match markup.kind {
                    crate::MarkupKind::Open => "#",
                    crate::MarkupKind::Close => "/",
                    crate::MarkupKind::Standalone => "#/",
                };
                found.push(Placeholder {
                    span: markup.span.clone(),
                    kind: PlaceholderKind::Markup(markup.name.clone()),
                    format: format.to_owned(),
                    conversion: Some(markup.kind.name().to_owned()),
                })?;
            }
            Part::Select(select) => {
                for variant in &select.variants {
                    two(text, &variant.pattern, reads, found)?;
                }
            }
            Part::Text(_) => {}
        }
    }
    Ok(())
}
