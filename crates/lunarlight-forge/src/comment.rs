//! A comment on an issue or a pull request, GitLab's note.

use jiff::Timestamp;
use lunarlight_http::Method;
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::account::{Account, HubUser, LabUser};
use crate::answer::{at, json, number};
use crate::api::Forge;
use crate::error::{Error, Kind};
use crate::issue::blank;
use crate::repository::{Repository, numbered};
use crate::single::Create;

/// A comment, as any of the forges describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comment {
    id: u64,
    body: String,
    author: Option<Account>,
    url: Option<String>,
    created: Timestamp,
}

impl Comment {
    /// Its id, the forge's own.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Its text.
    #[must_use]
    pub fn body(&self) -> &str {
        &self.body
    }

    /// Who wrote it, where the forge names them.
    #[must_use]
    pub const fn author(&self) -> Option<&Account> {
        self.author.as_ref()
    }

    /// Its web page, on GitHub and Forgejo; GitLab names none for a note.
    #[must_use]
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    /// When it was written.
    #[must_use]
    pub const fn created(&self) -> Timestamp {
        self.created
    }
}

/// A comment, as GitHub and Forgejo describe it.
#[derive(Deserialize)]
struct HubComment {
    #[serde(deserialize_with = "number")]
    id: u64,
    body: Option<String>,
    user: Option<HubUser>,
    html_url: Option<String>,
    created_at: String,
}

/// A note, as GitLab describes it.
#[derive(Deserialize)]
struct LabNote {
    #[serde(deserialize_with = "number")]
    id: u64,
    body: Option<String>,
    author: Option<LabUser>,
    created_at: String,
}

/// The comment `forge` answered with.
pub(crate) fn one(forge: Forge, body: &[u8]) -> Result<Option<Comment>, Error> {
    let comment = match forge {
        Forge::GitLab => {
            let note: LabNote = json(body)?;
            Comment {
                id: note.id,
                body: note.body.unwrap_or_default(),
                author: note.author.map(Account::from),
                url: None,
                created: at(&note.created_at)?,
            }
        }
        Forge::GitHub | Forge::Forgejo => {
            let comment: HubComment = json(body)?;
            Comment {
                id: comment.id,
                body: comment.body.unwrap_or_default(),
                author: comment.user.map(Account::from),
                url: comment.html_url,
                created: at(&comment.created_at)?,
            }
        }
    };
    Ok(Some(comment))
}

impl Repository {
    /// The flow that comments `text` on the issue `number`.
    ///
    /// # Errors
    ///
    /// [`Kind::Empty`] where `text` is blank, and [`Kind::BadName`] where
    /// `number` is larger than [`MOST_NUMBER`](crate::MOST_NUMBER).
    pub fn comment_on_issue(&self, number: u64, text: &str) -> Result<Create<Comment>, Error> {
        self.comment(&format!("/issues/{number}/notes"), number, text)
    }

    /// The flow that comments `text` on the pull request `number`: on
    /// GitHub and Forgejo as on an issue, which shares its numbers, and on
    /// GitLab as a note on the merge request.
    ///
    /// # Errors
    ///
    /// [`Kind::Empty`] where `text` is blank, and [`Kind::BadName`] where
    /// `number` is larger than [`MOST_NUMBER`](crate::MOST_NUMBER).
    pub fn comment_on_pull(&self, number: u64, text: &str) -> Result<Create<Comment>, Error> {
        self.comment(&format!("/merge_requests/{number}/notes"), number, text)
    }

    /// The flow that comments `text` at `notes` on GitLab, and on the issue
    /// `number` elsewhere.
    fn comment(&self, notes: &str, number: u64, text: &str) -> Result<Create<Comment>, Error> {
        if blank(text) {
            return Err(Error::new(Kind::Empty));
        }
        numbered(number)?;
        let tail = match self.forge() {
            Forge::GitLab => notes.to_owned(),
            Forge::GitHub | Forge::Forgejo => format!("/issues/{number}/comments"),
        };
        let body = Map::from_iter([("body".to_owned(), Value::from(text))]);
        let request = self.send(Method::Post, &tail, &Value::Object(body));
        Ok(Create::new(self.forge(), request, one))
    }
}

#[cfg(test)]
mod tests;
