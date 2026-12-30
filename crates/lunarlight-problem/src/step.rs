//! What each step of some work came to, where a problem ended it part-way.

use std::fmt;

use lunarlight_said::{Said, Sentence};
use lunarlight_secret::withheld::{Quoted, QuotedSaid};
use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};

use crate::remedy::quoted;
use crate::sentences::OneSaid;

/// What a step came to.
///
/// Four, so that whoever reads a list of them knows each. Why a step came to
/// it is the application's own word, [`Step::because`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Came {
    /// It was done.
    Done,
    /// It was left out, as it did not have to be done.
    Skipped,
    /// It was begun and not done.
    Failed,
    /// One before it failed, so it was not begun.
    NotReached,
}

impl Came {
    /// What it came to as every language spells it, and as a problem's
    /// document holds it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::Skipped => "skipped",
            Self::Failed => "failed",
            Self::NotReached => "not_reached",
        }
    }
}

impl fmt::Display for Came {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One step of work that a problem ended part-way, with what it came to.
///
/// It is data beside the explanation, so a program reads what was done, and
/// what cannot be undone, without reading a sentence that was written for a
/// person.
///
/// It serialises as a problem's document holds it: its `name`, what it
/// `came` to, `because` and `lasting` where it says them, and, where the
/// name is a message, `message`, which holds what the name says in no
/// language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    name: Quoted,
    came: Came,
    because: Option<Quoted>,
    lasting: bool,
    said: Option<QuotedSaid>,
}

impl Step {
    /// The step `name`, which `came` to that. A name is an id of the
    /// application's, the same in every language: a step a person reads in
    /// words is made by [`saying`](Self::saying). Any credential in it is
    /// withheld, as a caller may have made it of what another system said.
    #[must_use]
    pub fn new(name: impl Into<String>, came: Came) -> Self {
        Self {
            name: Quoted::new(name.into()),
            came,
            because: None,
            lasting: false,
            said: None,
        }
    }

    /// The step whose name is a sentence, with its id and its arguments kept
    /// beside its English, for whoever shows it in another language. Any
    /// credential in it is withheld from both.
    #[must_use]
    pub fn saying(name: &Sentence<'_>, came: Came) -> Self {
        let (name, said) = QuotedSaid::of(name);
        Self {
            said: Some(said),
            ..Self::new(name, came)
        }
    }

    /// The step, saying why it came to that: a word of the application's
    /// own, the same in every language, such as `unreachable`. Any credential
    /// in it is withheld, and an empty word is none.
    #[must_use]
    pub fn because(mut self, word: impl Into<String>) -> Self {
        self.because = quoted(&word.into());
        self
    }

    /// The step, saying that what it did lasts: it reached somewhere that
    /// going back does not undo.
    #[must_use]
    pub const fn lasting(mut self) -> Self {
        self.lasting = true;
        self
    }

    /// What the step is called.
    #[must_use]
    pub fn name(&self) -> &str {
        self.name.as_str()
    }

    /// What it came to.
    #[must_use]
    pub const fn came(&self) -> Came {
        self.came
    }

    /// Why it came to that, where it says so.
    #[must_use]
    pub fn reason(&self) -> Option<&str> {
        self.because.as_ref().map(Quoted::as_str)
    }

    /// Whether what it did lasts.
    #[must_use]
    pub const fn lasts(&self) -> bool {
        self.lasting
    }

    /// What its name says in no language, where it is a message.
    #[must_use]
    pub fn said(&self) -> Option<&Said<'static>> {
        self.said.as_ref().map(QuotedSaid::said)
    }

    /// The step with its name in other words, as it is where its name is an
    /// id, or nothing where `say` has no words for it.
    pub(crate) fn translated(&self, say: &dyn Fn(&Said<'_>) -> Option<String>) -> Option<Self> {
        let mut translated = self.clone();
        if let Some(said) = &self.said {
            translated.name = Quoted::new(said.told(say)?);
        }
        Some(translated)
    }
}

impl Serialize for Step {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut written = serializer.serialize_map(None)?;
        written.serialize_entry("name", self.name())?;
        written.serialize_entry("came", self.came.as_str())?;
        if let Some(word) = self.reason() {
            written.serialize_entry("because", word)?;
        }
        if self.lasting {
            written.serialize_entry("lasting", &true)?;
        }
        if let Some(said) = self.said() {
            written.serialize_entry("message", &OneSaid("name", said))?;
        }
        written.end()
    }
}
