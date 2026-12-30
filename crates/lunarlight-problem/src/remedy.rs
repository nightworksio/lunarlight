//! What a reader can do about a problem.

use lunarlight_said::{Said, Sentence};
use lunarlight_secret::withheld::{Quoted, QuotedSaid};
use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};

use crate::sentences::OneSaid;

/// One thing the reader of a problem can do about it.
///
/// It serialises as a problem's document holds it: its `action`, its
/// `place` where it has one, and, where the action is a message, `message`,
/// which holds what the action says in no language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remedy {
    pub(crate) action: Box<str>,
    pub(crate) place: Option<Quoted>,
    pub(crate) said: Option<QuotedSaid>,
}

impl Remedy {
    /// The remedy `action`, phrased as something to do rather than something
    /// to know.
    #[must_use]
    pub fn new(action: impl Into<String>) -> Self {
        Self {
            action: String::into_boxed_str(action.into()),
            place: None,
            said: None,
        }
    }

    /// The remedy whose action is a sentence, with its id and its arguments
    /// kept beside its English, for whoever shows it in another language.
    #[must_use]
    pub fn saying(action: &Sentence<'_>) -> Self {
        let (action, said) = QuotedSaid::of(action);
        Self {
            said: Some(said),
            ..Self::new(action)
        }
    }

    /// The remedy, naming where it is done: a command to run, a page or a
    /// setting. It is the same in every language, and is in the document, so
    /// it is for the problem's reader to see. Any credential in it is
    /// withheld, and an empty place is none.
    #[must_use]
    pub fn at(mut self, place: &str) -> Self {
        self.place = quoted(place);
        self
    }

    /// What to do.
    #[must_use]
    pub fn action(&self) -> &str {
        &self.action
    }

    /// Where it is done, where the remedy names it.
    #[must_use]
    pub fn place(&self) -> Option<&str> {
        self.place.as_ref().map(Quoted::as_str)
    }

    /// What its action says in no language, where it is a message.
    #[must_use]
    pub fn said(&self) -> Option<&Said<'static>> {
        self.said.as_ref().map(QuotedSaid::said)
    }

    /// The remedy with its action in other words, or nothing where it is no
    /// message or `say` has none for it.
    pub(crate) fn translated(&self, say: &dyn Fn(&Said<'_>) -> Option<String>) -> Option<Self> {
        let action = self.said.as_ref()?.told(say)?.into_boxed_str();
        Some(Self {
            action,
            ..self.clone()
        })
    }
}

/// `text` with any credential in it withheld, or nothing where it is empty:
/// a member that is there with nothing in it says less than none.
pub(crate) fn quoted(text: &str) -> Option<Quoted> {
    (!text.is_empty()).then(|| Quoted::new(text))
}

impl Serialize for Remedy {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut written = serializer.serialize_map(None)?;
        written.serialize_entry("action", self.action())?;
        if let Some(place) = self.place() {
            written.serialize_entry("place", place)?;
        }
        if let Some(said) = self.said() {
            written.serialize_entry("message", &OneSaid("action", said))?;
        }
        written.end()
    }
}
