//! A redactor of a trace's attributes, in memory.

use std::borrow::Cow;
use std::fmt;

use lunarlight_secret::REDACTED;
use lunarlight_trace::Scrub;
use serde_json::Value as Json;

/// The keys whose value the rules a redactor ships with take whole, in any
/// case.
const CREDENTIALS: [&str; 4] = ["password", "api_key", "token", "authorization"];

/// The shape of a credential in text: what follows it, to the next space.
const SHAPE: &str = "password=";

/// A [`Scrub`] that takes a credential out as the rules a redactor ships
/// with do, so a crate below the redactor is tested without one: the value
/// of a member whose key names a credential, in any case, goes whole as
/// the marker, what follows each `password=` goes to the next space, and
/// each value it was told of is taken out of any text.
///
/// It stands in for those rules alone: it reads a value however large it
/// is, where a redactor leaves one too large to read as the marker whole.
///
/// Its inherent [`FakeScrub::text`] and [`FakeScrub::value`] are what its
/// port's methods answer, so a crate's own unit tests, where the port is
/// another type than the one this implements, hand their stand-in's work
/// to the same code.
#[derive(Clone)]
pub struct FakeScrub {
    known: Vec<String>,
}

impl FakeScrub {
    /// The rules that ship, knowing no value of the application's.
    #[must_use]
    pub fn shipped() -> Self {
        Self { known: Vec::new() }
    }

    /// The rules that ship, knowing `value` too.
    #[must_use]
    pub fn knowing(value: &str) -> Self {
        Self {
            known: vec![value.to_owned()],
        }
    }

    /// `text` with every value it knows and every `password=` taken out.
    #[must_use]
    pub fn text<'t>(&self, text: &'t str) -> Cow<'t, str> {
        let mut text = Cow::Borrowed(text);
        for known in &self.known {
            if text.contains(known.as_str()) {
                text = Cow::Owned(text.replace(known.as_str(), REDACTED));
            }
        }
        if !text.contains(SHAPE) {
            return text;
        }
        let mut withheld = String::with_capacity(text.len());
        let mut rest: &str = &text;
        while let Some((before, after)) = rest.split_once(SHAPE) {
            withheld.push_str(before);
            withheld.push_str(SHAPE);
            withheld.push_str(REDACTED);
            rest = after.find(' ').map_or("", |space| &after[space..]);
        }
        withheld.push_str(rest);
        Cow::Owned(withheld)
    }

    /// `value` with each credential's member withheld whole and each text
    /// in it as [`FakeScrub::text`] leaves it.
    pub fn value(&self, value: &mut Json) {
        match value {
            Json::String(text) => *text = self.text(text).into_owned(),
            Json::Array(items) => items.iter_mut().for_each(|item| self.value(item)),
            Json::Object(members) => {
                for (key, member) in members.iter_mut() {
                    let credential = CREDENTIALS
                        .iter()
                        .any(|credential| key.eq_ignore_ascii_case(credential));
                    if credential {
                        *member = Json::String(REDACTED.to_owned());
                    } else {
                        self.value(member);
                    }
                }
            }
            _ => {}
        }
    }
}

impl Scrub for FakeScrub {
    fn text<'t>(&self, text: &'t str) -> Cow<'t, str> {
        Self::text(self, text)
    }

    fn value(&self, value: &mut Json) {
        Self::value(self, value);
    }
}

/// How many values it knows: they are the secrets it takes out.
impl fmt::Debug for FakeScrub {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FakeScrub")
            .field("known", &self.known.len())
            .finish()
    }
}

#[cfg(test)]
mod tests;
