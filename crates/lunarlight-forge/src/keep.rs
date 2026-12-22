//! A comment or a pull request kept up to date: found by a marker it
//! carries and the account that wrote it, and edited in place, or made
//! where there is none.

use lunarlight_http::{Flow, Method, Request, Response, Step};
use serde_json::{Map, Value};

use crate::Forge;
use crate::account::Account;
use crate::answer::checked;
use crate::comment::{self, Comment};
use crate::error::{Error, Kind};
use crate::issue::blank;
use crate::list::{List, Listed};
use crate::pull::{NewPull, PullEdit, PullRequest};
use crate::repository::{MOST_NAME, Repository, numbered};
use crate::state::Which;

/// What a kept comment is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum On {
    /// The issue of this number.
    Issue(u64),
    /// The pull request of this number, GitLab's merge request.
    Pull(u64),
}

/// What keeping an item came to: a comment, or a pull request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kept<T> {
    /// No item carried the marker, and this one was made.
    Made(T),
    /// This item carried the marker, and was edited to the text.
    Edited(T),
    /// This item carried the marker and held the text already, and was
    /// left as it was.
    Unchanged(T),
}

impl<T> Kept<T> {
    /// The item, as it is now.
    #[must_use]
    pub const fn item(&self) -> &T {
        match self {
            Self::Made(item) | Self::Edited(item) | Self::Unchanged(item) => item,
        }
    }

    /// The item, taken.
    #[must_use]
    pub fn into_item(self) -> T {
        match self {
            Self::Made(item) | Self::Edited(item) | Self::Unchanged(item) => item,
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

/// Where the flow that keeps an item stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// The items are listed.
    Listing,
    /// The item found is edited.
    Editing,
    /// An item is made.
    Making,
}

/// What is kept: a comment on what it is on, or a pull request, opened as
/// this one where none is.
#[derive(Debug, Clone)]
enum What {
    Comment(On),
    Pull(NewPull),
}

/// What the flow reads of an item it looks at.
struct Seen<'a> {
    id: u64,
    author: Option<&'a str>,
    text: &'a str,
    /// Whether the forge wrote it of what was done, as GitLab's system
    /// notes, which name as their author whoever did it.
    system: bool,
    title: Option<&'a str>,
    base: Option<&'a str>,
}

/// What the flow reads of a comment.
fn comment_seen(comment: &Comment) -> Seen<'_> {
    Seen {
        id: comment.id(),
        author: comment.author().map(Account::login),
        text: comment.body(),
        system: comment.system(),
        title: None,
        base: None,
    }
}

/// What the flow reads of a pull request.
fn pull_seen(pull: &PullRequest) -> Seen<'_> {
    Seen {
        id: pull.number(),
        author: pull.author().map(Account::login),
        text: pull.body().unwrap_or_default(),
        system: false,
        title: Some(pull.title()),
        base: pull.base(),
    }
}

/// The flow that keeps an item up to date by a marker it carries: a
/// comment on an issue or a pull request, or a pull request of a branch.
/// The first, in the order the forge lists them, that its author wrote and
/// that carries its marker is edited to its text, or left as it is where it
/// holds it already, and the listing is read no further; where none does,
/// one is made. It finds nothing where the forge has no such issue, pull
/// request or repository, or shows none to the token.
///
/// The marker is written at the end of the text, on a line of its own, as an
/// HTML comment, which the forges show nothing of. Anyone who may comment
/// or open a pull request may write it too, so only an item of the account
/// the flow is told writes it, its login in any ASCII case, is taken for
/// it: a marker in anyone else's is passed over, and their item is never
/// edited.
///
/// Where the listing stops at the most items or pages its limits read, none
/// is made, as the one kept may be past them: that is
/// [`Kind::TooLong`]. A pull request is not made where another of its
/// branch is open, which the forge would refuse: that is
/// [`Kind::Conflict`], and the other is left as it is.
#[derive(Debug)]
pub struct Keeping<T> {
    repository: Repository,
    what: What,
    author: String,
    marker: String,
    body: String,
    list: List<T>,
    stage: Stage,
    seen: for<'a> fn(&'a T) -> Seen<'a>,
    read: fn(Forge, &[u8]) -> Result<T, Error>,
}

impl<T> Keeping<T> {
    /// Whether `seen` is the item kept: never a note GitLab's system
    /// wrote of what was done, which names as its author whoever did it.
    ///
    /// A login is compared in any ASCII case: each forge reads it so, and
    /// may answer it in a case other than the caller wrote, which would
    /// have an item made anew on every run.
    fn holds(&self, seen: &Seen<'_>) -> bool {
        !seen.system
            && seen
                .author
                .is_some_and(|by| by.eq_ignore_ascii_case(&self.author))
            && seen.text.contains(&self.marker)
    }

    /// Whether the item kept holds what it is kept as already: its text,
    /// and a pull request's title and base.
    fn unchanged(&self, seen: &Seen<'_>) -> bool {
        let rest = match &self.what {
            What::Comment(_) => true,
            What::Pull(pull) => {
                seen.title == Some(pull.title.as_str()) && seen.base == Some(pull.base.as_str())
            }
        };
        seen.text == self.body && rest
    }

    /// The request that writes the item: to the one of `id` where it edits
    /// one, and as a new one where it does not.
    fn write(&self, id: Option<u64>) -> Result<Request, Error> {
        let on = match &self.what {
            What::Comment(on) => *on,
            What::Pull(pull) => {
                let mut flow = match id {
                    Some(number) => {
                        let edit = PullEdit::new()
                            .title(&pull.title)
                            .body(&self.body)
                            .base(&pull.base);
                        self.repository.edit_pull(number, &edit)?
                    }
                    None => self.repository.open_pull(&pull.clone().body(&self.body))?,
                };
                return Ok(flow.start());
            }
        };
        let body = Value::Object(Map::from_iter([(
            "body".to_owned(),
            Value::from(self.body.as_str()),
        )]));
        let notes = |number| match on {
            On::Issue(_) => format!("/issues/{number}/notes"),
            On::Pull(_) => format!("/merge_requests/{number}/notes"),
        };
        let number = match on {
            On::Issue(number) | On::Pull(number) => number,
        };
        let (method, tail) = match (self.repository.forge(), id) {
            (Forge::GitLab, Some(id)) => (Method::Put, format!("{}/{id}", notes(number))),
            (Forge::GitLab, None) => (Method::Post, notes(number)),
            (Forge::GitHub | Forge::Forgejo, Some(id)) => {
                (Method::Patch, format!("/issues/comments/{id}"))
            }
            (Forge::GitHub | Forge::Forgejo, None) => {
                (Method::Post, format!("/issues/{number}/comments"))
            }
        };
        Ok(self.repository.send(method, &tail, &body))
    }
}

impl<T: Clone> Keeping<T> {
    /// The step after a page of the listing: the item kept, where one of
    /// the items listed so far is it; else the next page, or once there is
    /// none, the item made.
    fn looked(&mut self, response: Response) -> Result<Step<Option<Kept<T>>>, Error> {
        let step = self.list.answer(response)?;
        let listed = match &step {
            Step::Send(_) => None,
            Step::Done(Some(listed)) => Some(listed),
            Step::Done(None) => return Ok(Step::Done(None)),
        };
        let items = listed.map_or_else(|| self.list.so_far(), Listed::items);
        let found = items.iter().find(|item| self.holds(&(self.seen)(*item)));
        let whole = listed.is_none_or(Listed::whole);
        let none = items.is_empty();
        if let Some(item) = found {
            let seen = (self.seen)(item);
            if self.unchanged(&seen) {
                return Ok(Step::Done(Some(Kept::Unchanged(item.clone()))));
            }
            let request = self.write(Some(seen.id))?;
            self.stage = Stage::Editing;
            return Ok(Step::Send(request));
        }
        if let Step::Send(request) = step {
            return Ok(Step::Send(request));
        }
        if !whole {
            return Err(Error::new(Kind::TooLong));
        }
        if matches!(self.what, What::Pull(_)) && !none {
            return Err(Error::new(Kind::Conflict));
        }
        let request = self.write(None)?;
        self.stage = Stage::Making;
        Ok(Step::Send(request))
    }
}

impl<T: Clone> Flow for Keeping<T> {
    type Output = Option<Kept<T>>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.stage = Stage::Listing;
        self.list.start()
    }

    /// # Errors
    ///
    /// [`Kind::TooLong`] where none is kept within the most items or pages
    /// the listing reads; [`Kind::Conflict`] where a pull request would be
    /// made where another of its branch is open; and where the forge
    /// refuses a page or the item written, or answers what is too long,
    /// not a listing or not the item.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let forge = self.repository.forge();
        match self.stage {
            Stage::Listing => self.looked(response),
            Stage::Editing | Stage::Making => {
                let written = (self.read)(forge, checked(forge, &response)?)?;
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
    /// the only one whose comment it edits. The comments are listed oldest
    /// first.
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
    ) -> Result<Keeping<Comment>, Error> {
        if blank(text) {
            return Err(Error::new(Kind::Empty));
        }
        match on {
            On::Issue(number) | On::Pull(number) => numbered(number)?,
        };
        let marker = held(author, marker)?;
        let size = self.api().read_within().page_on(self.forge());
        let tail = comment::listed(self.forge(), on, size);
        Ok(Keeping {
            repository: self.clone(),
            what: What::Comment(on),
            author: author.to_owned(),
            body: format!("{text}\n\n{marker}"),
            marker,
            list: List::below(self, &tail, comment::page, ""),
            stage: Stage::Listing,
            seen: comment_seen,
            read: comment::read,
        })
    }

    /// The flow that keeps the pull request `marker` names of the branch
    /// `pull` is from up to date with `pull`, its text written with the
    /// marker after it, as the account `author`: the one whose token the
    /// flow is run with, and the only one whose pull request it edits. The
    /// open pull requests of the branch are listed as
    /// [`pulls_from`](Self::pulls_from) lists them; one is edited to the
    /// title, the text and the base of `pull`, or made as `pull`.
    ///
    /// # Errors
    ///
    /// [`Kind::Empty`] where the title, either branch or the text of `pull`
    /// is blank or none, and [`Kind::BadName`] where the author is blank,
    /// the marker is as [`keep_comment`](Self::keep_comment) refuses, or
    /// the head is longer than [`MOST_NAME`].
    pub fn keep_pull(
        &self,
        pull: &NewPull,
        author: &str,
        marker: &str,
    ) -> Result<Keeping<PullRequest>, Error> {
        let text = pull.body.as_deref().unwrap_or_default();
        if [
            pull.title.as_str(),
            pull.head.as_str(),
            pull.base.as_str(),
            text,
        ]
        .into_iter()
        .any(blank)
        {
            return Err(Error::new(Kind::Empty));
        }
        let marker = held(author, marker)?;
        Ok(Keeping {
            repository: self.clone(),
            what: What::Pull(pull.clone()),
            author: author.to_owned(),
            body: format!("{text}\n\n{marker}"),
            marker,
            list: self.pulls_from(Which::Open, &pull.head)?,
            stage: Stage::Listing,
            seen: pull_seen,
            read: crate::pull::written,
        })
    }
}

/// The marker `marker` as it is written, an HTML comment, where `author`
/// and it may be held to.
///
/// # Errors
///
/// [`Kind::BadName`] where `author` is blank, or `marker` is not
/// [`marked`].
fn held(author: &str, marker: &str) -> Result<String, Error> {
    if blank(author) || !marked(marker) {
        return Err(Error::new(Kind::BadName));
    }
    Ok(format!("<!-- {marker} -->"))
}

#[cfg(test)]
mod tests;
