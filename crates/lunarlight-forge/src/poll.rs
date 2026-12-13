//! A listing read back by a poll, to where the poll before stopped.
//!
//! A poll keeps a [`Cursor`] of each listing it reads, and reads the
//! listing back through `lunarlight_http`'s [`ReadBack`], as every listing
//! a service polls is read: the first page asked only for what changed
//! since the cursor's validators, then page after page while the last held
//! nothing the poll before had read, up to the most pages the caller
//! reads. What it finds is what the poll before had not read, the cursor
//! the next poll reads with, and whether the read was cut.

use std::collections::BTreeSet;

use lunarlight_http::{After, Cursor, Flow, ReadBack, Request, Response, Stamped, Step, status};

use crate::commit::Commit;
use crate::error::Error;
use crate::issue::Issue;
use crate::list::List;
use crate::pull::PullRequest;
use crate::release::Release;

/// What keeps [`Pollable`] to the items here.
mod sealed {
    /// An item of this crate a poll reads back.
    pub trait Sealed {}
}

/// An item a listing is read back by a poll of: an [`Issue`], a
/// [`PullRequest`], a [`Commit`] or a [`Release`], each of which a poll
/// tells from those it read, the first two by their number and when they
/// last changed, a commit by its sha, and a release by its tag and when it
/// was published.
pub trait Pollable: sealed::Sealed {}

impl sealed::Sealed for Issue {}
impl Pollable for Issue {}
impl sealed::Sealed for PullRequest {}
impl Pollable for PullRequest {}
impl sealed::Sealed for Commit {}
impl Pollable for Commit {}
impl sealed::Sealed for Release {}
impl Pollable for Release {}

impl<T: Pollable> List<T> {
    /// The same listing, read back by a poll to where the poll that left
    /// `cursor` stopped, reading at most `most_pages`, and one where it is
    /// none: in place of the most items and pages of the API's limits,
    /// which bound a listing read whole.
    #[must_use]
    pub fn read_back(self, cursor: Cursor, most_pages: usize) -> Poll<T> {
        Poll {
            list: self,
            read: ReadBack::new(cursor.clone(), most_pages),
            before: cursor,
            most: most_pages,
            found: Vec::new(),
            kept: BTreeSet::new(),
        }
    }
}

/// What a poll of a listing found: the items the poll before had not read,
/// the cursor the next poll reads with, and how the read went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Polled<T> {
    items: Vec<T>,
    cursor: Cursor,
    cut: bool,
    changed: bool,
}

impl<T> Polled<T> {
    /// The items made or changed since the poll before, in the order the
    /// forge listed them, each once.
    #[must_use]
    pub fn items(&self) -> &[T] {
        &self.items
    }

    /// The items, taken.
    #[must_use]
    pub fn into_items(self) -> Vec<T> {
        self.items
    }

    /// The cursor the next poll reads with, which the caller keeps by its
    /// parts.
    #[must_use]
    pub const fn cursor(&self) -> &Cursor {
        &self.cursor
    }

    /// Whether the read stopped before it reached what the poll before had
    /// read, at the most pages it reads: items made or changed between the
    /// two were not read, and the next poll does not read them either.
    #[must_use]
    pub const fn cut(&self) -> bool {
        self.cut
    }

    /// Whether the listing changed since the poll before: not where its
    /// first page answered that nothing did.
    #[must_use]
    pub const fn changed(&self) -> bool {
        self.changed
    }
}

/// The flow of a listing read back by a poll: the items made or changed
/// since the poll that left its cursor, or nothing where the forge has no
/// such repository, or shows none to the token.
///
/// Its first page asks only for what changed since the cursor's
/// validators, and a `304` to it finds nothing, the cursor kept. Each page
/// after is the one the listing names next, as [`List`] finds it, read
/// while the last held nothing the poll before had read. An item the
/// listing leaves out, as GitHub's issues leave out its pull requests, is
/// weighed all the same. A page the forge refuses is refused as the
/// listing refuses it, and the caller polls again with the cursor it had.
///
/// The next cursor remembers as many ids as a page lists: every item but a
/// commit is weighed by its time, and a commit read back by its sha is
/// found among the first page's of the poll before.
#[derive(Debug)]
pub struct Poll<T> {
    list: List<T>,
    before: Cursor,
    most: usize,
    read: ReadBack,
    found: Vec<T>,
    /// The ids of the items found, so that one the forge listed on two
    /// pages, as it moved while they were read, is found once.
    kept: BTreeSet<String>,
}

impl<T> Poll<T> {
    /// What was found.
    fn done(&mut self) -> Step<Option<Polled<T>>> {
        Step::Done(Some(Polled {
            items: std::mem::take(&mut self.found),
            cursor: self.read.cursor(self.list.page_size()),
            cut: self.read.cut(),
            changed: self.read.changed(),
        }))
    }
}

impl<T> Flow for Poll<T> {
    type Output = Option<Polled<T>>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.read = ReadBack::new(self.before.clone(), self.most);
        self.found.clear();
        self.kept.clear();
        self.read.asked(self.list.start())
    }

    /// # Errors
    ///
    /// Where the forge refuses a page, answers one that is too long or not
    /// a listing, or names a next page that cannot be read or is outside
    /// its API.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        if self.list.on_first() {
            if response.status == status::NOT_FOUND {
                return Ok(Step::Done(None));
            }
            if response.status == status::NOT_MODIFIED {
                self.read.page(&response, &[]);
                return Ok(self.done());
            }
        }
        let (page, weighed) = self.list.read(&response)?;
        let stamps: Vec<Stamped> = weighed.iter().map(|(stamp, _)| stamp.clone()).collect();
        let onward = self.read.page(&response, &stamps);
        for (stamp, item) in weighed {
            if let Some(item) = item
                && !self.before.knows(&stamp)
                && self.kept.insert(stamp.id().to_owned())
            {
                self.found.push(item);
            }
        }
        if !onward {
            return Ok(self.done());
        }
        let after = self
            .list
            .next(&response, page.listed)?
            .map_or(After::End, After::Page);
        Ok(match self.read.onward(after) {
            Some(next) => Step::Send(self.list.follow(next)),
            None => self.done(),
        })
    }
}

#[cfg(test)]
mod tests;
