//! What a problem says, in no language.

use lunarlight_said::{Said, Says, Sentence};
use serde::ser::{Error as _, SerializeMap};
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

impl Serialize for Sentences {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut written = serializer.serialize_map(Some(3))?;
        for (name, said) in [
            ("detail", &self.what),
            ("means", &self.means),
            ("todo", &self.todo),
        ] {
            // What a message writes is JSON, so none is refused here.
            let json = RawValue::from_string(said.json()).map_err(S::Error::custom)?;
            written.serialize_entry(name, &json)?;
        }
        written.end()
    }
}
