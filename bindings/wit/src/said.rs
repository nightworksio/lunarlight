//! What an engine's error said in no language, as the world's `said`.
//!
//! A message may be given another, which no type of WIT holds of its own
//! kind, so every message is in one list: the one said first, and each
//! message it is given after it, named by its place there. A private
//! argument is withheld, as `Said::json()` writes it `null`.

use lunarlight_bridge::Failure;
use lunarlight_said::{Argument, Marking, Said as Engine};

use crate::bindings::exports::nightworksio::lunarlight::said::{
    Given, Lasting, Message, Said, Value,
};

/// What the engine's error `failure` is of said, or none where it is said
/// in words alone.
pub(crate) fn of(failure: &Failure) -> Option<Said> {
    let said = failure.said.as_deref()?;
    let mut messages = Vec::new();
    held(said, &mut messages);
    Some(Said { messages })
}

/// Puts `said` among `messages`, then each message it is given, and answers
/// its place there.
fn held(said: &Engine<'_>, messages: &mut Vec<Message>) -> u32 {
    let place = messages.len();
    messages.push(Message {
        id: said.id().to_owned(),
        arguments: Vec::new(),
    });
    let arguments = said
        .arguments()
        .iter()
        .map(|given| Given {
            name: given.name().to_owned(),
            value: match given.marking() {
                Marking::Public => value(given.argument(), messages),
                Marking::Private => None,
            },
        })
        .collect();
    if let Some(message) = messages.get_mut(place) {
        message.arguments = arguments;
    }
    // No error says four billion messages; one that did would name its
    // last place, and never another's.
    u32::try_from(place).unwrap_or(u32::MAX)
}

/// The value of a public argument, or none for one that is withheld.
fn value(argument: &Argument<'_>, messages: &mut Vec<Message>) -> Option<Value> {
    Some(match argument {
        // A phrase is written as it is, as a text is; the catalog says
        // which of the two an argument is.
        Argument::Text(text) => Value::Text(text.to_string()),
        Argument::Phrase(phrase) => Value::Text(phrase.as_str().to_owned()),
        Argument::Whole(whole) => i64::try_from(whole.get())
            .map_or_else(|_| Value::Digits(whole.to_string()), Value::Whole),
        Argument::Decimal(decimal) => Value::Digits(decimal.as_str().to_owned()),
        Argument::Instant(instant) => Value::Instant(instant.as_str().to_owned()),
        Argument::Lasting(lasting) => {
            let lasting = lasting.get();
            Value::Lasting(Lasting {
                seconds: lasting.as_secs(),
                nanoseconds: lasting.subsec_nanos(),
            })
        }
        Argument::Bytes(size) => Value::Bytes(size.get()),
        Argument::List(list) => Value::Texts(list.texts().map(str::to_owned).collect()),
        Argument::Name(name) => Value::Name(name.as_str().to_owned()),
        Argument::Said(said) => Value::Message(held(said, messages)),
        Argument::Withheld => return None,
    })
}
