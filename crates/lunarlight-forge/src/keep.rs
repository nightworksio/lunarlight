//! A comment kept up to date: found by a marker it carries and the account
//! that wrote it, and edited in place, or made where there is none.

use lunarlight_http::{Flow, Method, Request, Response, Step};
use serde_json::{Map, Value};

use crate::Forge;
use crate::answer::checked;
use crate::comment::{self, Comment};
use crate::error::{Error, Kind};
use crate::issue::blank;
use crate::list::{List, Listed};
use crate::repository::{MOST_NAME, Repository, numbered};

/// What a kept comment is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum On {
    /// The issue of this number.
    Issue(u64),
    /// The pull request of this number, GitLab's merge request.
    Pull(u64),
}

/// What keeping a comment came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kept {
    /// No comment carried the marker, and this one was made.
    Made(Comment),
    /// This comment carried the marker, and was edited to the text.
    Edited(Comment),
    /// This comment carried the marker and held the text already, and was
    /// left as it was.
    Unchanged(Comment),
}

impl Kept {
    /// The comment, as it is now.
    #[must_use]
    pub const fn comment(&self) -> &Comment {
        match self {
            Self::Made(comment) | Self::Edited(comment) | Self::Unchanged(comment) => comment,
        }
    }

    /// The comment, taken.
    #[must_use]
    pub fn into_comment(self) -> Comment {
        match self {
            Self::Made(comment) | Self::Edited(comment) | Self::Unchanged(comment) => comment,
        }
    }

    /// What was done, as each language writes it: `made`, `edited` or
    /// `unchanged`.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Made(_) => "made",
            Self::Edited(_) => "edited",
            Self::Unchanged(_) => "unchanged",
        }
    }
}

/// Where the flow that keeps a comment stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// The comments are listed.
    Listing,
    /// The comment found is edited.
    Editing,
    /// A comment is made.
    Making,
}

/// The flow that keeps a comment on an issue or a pull request up to date:
/// the first, oldest first, that its author wrote and that carries its
/// marker is edited to its text, or left as it is where it holds it already,
/// and where none does within the limits its comments are listed within, one
/// is made. It finds nothing where the forge has no such issue, pull request
/// or repository, or shows none to the token.
///
/// The marker is written at the end of the text, on a line of its own, as an
/// HTML comment, which the forges show nothing of. Anyone who may comment
/// may write it too, so only a comment of the account the flow is told
/// writes it, its login in any ASCII case, is taken for it: a marker in
/// anyone else's is passed over, and their comment is never edited.
#[derive(Debug)]
pub struct Keeping {
    repository: Repository,
    on: On,
    author: String,
    marker: String,
    body: String,
    list: List<Comment>,
    stage: Stage,
}

impl Keeping {
    /// Whether `comment` is the one kept.
    ///
    /// A login is compared in any ASCII case: each forge reads it so, and
    /// may answer it in a case other than the caller wrote, which would
    /// have a comment made anew on every run.
    fn holds(&self, comment: &Comment) -> bool {
        comment
            .author()
            .is_some_and(|by| by.login().eq_ignore_ascii_case(&self.author))
            && comment.body().contains(&self.marker)
    }

    /// The path of the comments of what it is on, on GitLab.
    fn notes(&self) -> String {
        match self.on {
            On::Issue(number) => format!("/issues/{number}/notes"),
            On::Pull(number) => format!("/merge_requests/{number}/notes"),
        }
    }

    /// The request that writes the text: to the comment `id` where it edits
    /// one, and as a new comment where it does not.
    fn write(&self, id: Option<u64>) -> Request {
        let body = Value::Object(Map::from_iter([(
            "body".to_owned(),
            Value::from(self.body.as_str()),
        )]));
        let number = match self.on {
            On::Issue(number) | On::Pull(number) => number,
        };
        let (method, tail) = match (self.repository.forge(), id) {
            (Forge::GitLab, Some(id)) => (Method::Put, format!("{}/{id}", self.notes())),
            (Forge::GitLab, None) => (Method::Post, self.notes()),
            (Forge::GitHub | Forge::Forgejo, Some(id)) => {
                (Method::Patch, format!("/issues/comments/{id}"))
            }
            (Forge::GitHub | Forge::Forgejo, None) => {
                (Method::Post, format!("/issues/{number}/comments"))
            }
        };
        self.repository.send(method, &tail, &body)
    }
}

impl Flow for Keeping {
    type Output = Option<Kept>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.stage = Stage::Listing;
        self.list.start()
    }

    /// # Errors
    ///
    /// Where the forge refuses a page of comments or the comment written,
    /// or answers what is too long, not a listing or not a comment.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let forge = self.repository.forge();
        match self.stage {
            Stage::Listing => {
                let listed = match self.list.answer(response)? {
                    Step::Send(request) => return Ok(Step::Send(request)),
                    Step::Done(listed) => listed,
                };
                let Some(listed) = listed else {
                    return Ok(Step::Done(None));
                };
                let found = Listed::into_items(listed)
                    .into_iter()
                    .find(|comment| self.holds(comment));
                match found {
                    Some(comment) if comment.body() == self.body => {
                        Ok(Step::Done(Some(Kept::Unchanged(comment))))
                    }
                    Some(comment) => {
                        self.stage = Stage::Editing;
                        Ok(Step::Send(self.write(Some(comment.id()))))
                    }
                    None => {
                        self.stage = Stage::Making;
                        Ok(Step::Send(self.write(None)))
                    }
                }
            }
            Stage::Editing | Stage::Making => {
                let written = comment::read(forge, checked(forge, &response)?)?;
                Ok(Step::Done(Some(match self.stage {
                    Stage::Editing => Kept::Edited(written),
                    _ => Kept::Made(written),
                })))
            }
        }
    }
}

/// Whether `marker` may be written inside an HTML comment, and found there
/// alone: a line of no more than [`MOST_NAME`] bytes, not blank, that
/// neither holds `--`, `<` or `>` nor starts or ends with `-`, any of which
/// would end the comment early or leave it open.
fn marked(marker: &str) -> bool {
    !blank(marker)
        && marker.len() <= MOST_NAME
        && !marker.contains("--")
        && !marker.starts_with('-')
        && !marker.ends_with('-')
        && !marker.contains(['<', '>', '\n', '\r'])
}

impl Repository {
    /// The flow that keeps the comment `marker` names on what it is `on` up
    /// to date with `text`, which is written with the marker after it, as
    /// the account `author`: the one whose token the flow is run with, and
    /// the only one whose comment it edits.
    ///
    /// # Errors
    ///
    /// [`Kind::Empty`] where `text` is blank, and [`Kind::BadName`] where
    /// the number is larger than [`MOST_NUMBER`](crate::MOST_NUMBER), the
    /// author is blank, or the marker is blank, longer than [`MOST_NAME`],
    /// on more than one line, holds `--`, `<` or `>`, or starts or ends with
    /// `-`.
    pub fn keep_comment(
        &self,
        on: On,
        author: &str,
        marker: &str,
        text: &str,
    ) -> Result<Keeping, Error> {
        if blank(text) {
            return Err(Error::new(Kind::Empty));
        }
        let number = match on {
            On::Issue(number) | On::Pull(number) => numbered(number)?,
        };
        if blank(author) || !marked(marker) {
            return Err(Error::new(Kind::BadName));
        }
        let size = self.api().read_within().page_on(self.forge());
        let tail = match (self.forge(), on) {
            (Forge::GitLab, On::Issue(_)) => {
                format!("/issues/{number}/notes?sort=asc&order_by=created_at&per_page={size}")
            }
            (Forge::GitLab, On::Pull(_)) => format!(
                "/merge_requests/{number}/notes?sort=asc&order_by=created_at&per_page={size}"
            ),
            (Forge::GitHub, _) => format!("/issues/{number}/comments?per_page={size}"),
            (Forge::Forgejo, _) => format!("/issues/{number}/comments"),
        };
        let marker = format!("<!-- {marker} -->");
        Ok(Keeping {
            repository: self.clone(),
            on,
            author: author.to_owned(),
            body: format!("{text}\n\n{marker}"),
            marker,
            list: List::below(self, &tail, comment::page, ""),
            stage: Stage::Listing,
        })
    }
}

#[cfg(test)]
mod tests;
