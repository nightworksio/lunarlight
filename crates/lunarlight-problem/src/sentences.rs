//! What a problem says, in no language.

use lunarlight_said::{Said, Says, Sentence};
use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};
use serde_json::value::RawValue;

/// What a [`Problem`](crate::Problem)'s three sentences say, each the id of
/// a message with its arguments.
///
/// It serialises as the member `message` of the problem's document: an
/// object with a member for each sentence, under the name the document gives
/// the sentence itself, `detail`, `means` and `todo`. Each was made of a
/// [`Sentence`], so whoever reads it may see every argument.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sentences {
    what: Said<'static>,
    means: Said<'static>,
    todo: Said<'static>,
}

impl Sentences {
    pub(crate) fn of(what: &Sentence<'_>, means: &Sentence<'_>, todo: &Sentence<'_>) -> Self {
        Self {
            what: what.said().into_owned(),
            means: means.said().into_owned(),
            todo: todo.said().into_owned(),
        }
    }

    /// What happened.
    #[must_use]
    pub const fn what(&self) -> &Said<'static> {
        &self.what
    }

    /// What it means for the reader.
    #[must_use]
    pub const fn means(&self) -> &Said<'static> {
        &self.means
    }

    /// What to do about it.
    #[must_use]
    pub const fn todo(&self) -> &Said<'static> {
        &self.todo
    }
}

/// What one text says in no language, under the name `.0` its document gives
/// the text itself.
pub(crate) struct OneSaid<'s>(pub(crate) &'static str, pub(crate) &'s Said<'static>);

impl Serialize for OneSaid<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let Self(name, said) = self;
        let mut written = serializer.serialize_map(Some(1))?;
        written.serialize_entry(name, &json::<S::Error>(said)?)?;
        written.end()
    }
}

/// `said` as the JSON it writes.
fn json<E: serde::ser::Error>(said: &Said<'_>) -> Result<Box<RawValue>, E> {
    // What a message writes is JSON, so none is refused here.
    RawValue::from_string(said.json()).map_err(E::custom)
}

impl Serialize for Sentences {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        Titled(None, self).serialize(serializer)
    }
}

/// What a problem's sentences say, after what its code's title does where
/// the code names its id.
pub(crate) struct Titled<'s>(pub(crate) Option<&'static str>, pub(crate) &'s Sentences);

impl Serialize for Titled<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let Self(title, sentences) = self;
        let mut written = serializer.serialize_map(None)?;
        if let Some(id) = title {
            written.serialize_entry("title", &json::<S::Error>(&Said::new(id))?)?;
        }
        for (name, said) in [
            ("detail", &sentences.what),
            ("means", &sentences.means),
            ("todo", &sentences.todo),
        ] {
            written.serialize_entry(name, &json::<S::Error>(said)?)?;
        }
        written.end()
    }
}
