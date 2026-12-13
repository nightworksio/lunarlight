//! A listing read back by a poll, to where the poll before stopped.
//!
//! A poll keeps a [`Cursor`] of each listing it reads, and reads the
//! listing back through `lunarlight_http`'s [`ReadBack`], as every listing
//! a service polls is read: the first page asked only for what changed
//! since the cursor's validators, then page after page while the last held
//! nothing the poll before had read, up to the most pages the caller
//! reads. What it finds is what the poll before had not read, the cursor
//! the next poll reads with, and whether the read was cut, as http's
//! [`Polled`] holds it.
//!
//! A listing of issues is asked for what changed since the cursor's mark
//! alone, as each forge can ask, and read [whole](ReadBack::whole):
//! Forgejo lists issues by when each was made, not by when it last
//! changed, so an issue made long ago and changed since is listed past
//! ones the poll before had read. GitHub and GitLab list them by when each
//! last changed, where the read whole costs at most a page more. A first
//! poll of Forgejo's issues has no mark to ask since, and is read whole
//! all the same: its first page holds the issues made last, not those
//! changed last, so the mark it left would be the newest change on that
//! page and not in the repository, and the next poll would find as fresh
//! an issue that changed before the first.
//!
//! A first page that did not change says nothing past it did only where
//! the listing is by when each item last changed, newest first. So a
//! listing of issues held to what changed since the mark is asked for with
//! the cursor's validators on GitHub and GitLab, whose answer that nothing
//! changed ends the poll, and a listing of Forgejo's issues with none, at
//! a first poll too: where more than a page changed at the mark or since,
//! an issue made long ago and changed since sits past a first page that
//! did not change.
//!
//! A listing of commits is by their dates, which their authors' clocks
//! wrote: a merge of commits dated before the head the poll before read
//! lists them past that head, on a page the read may stop before. So a
//! read of commits is cut where a commit it found names a parent it
//! neither listed nor had read before, as nothing then proves it reached
//! what the poll before had read. A parent older than the ids a cursor
//! remembers cuts it too, though nothing may be missing.

use lunarlight_http::{
    After, Cursor, Flow, Polled, ReadBack, Request, Response, Stamped, Step, status,
};

use crate::api::Forge;
use crate::commit::Commit;
use crate::error::Error;
use crate::issue::Issue;
use crate::list::List;
use crate::pull::PullRequest;
use crate::release::Release;

/// What keeps [`Pollable`] to the items here.
mod sealed {
    use jiff::Timestamp;

    use crate::api::Forge;
    use crate::list::List;

    /// An item of this crate a poll reads back.
    pub trait Sealed: Sized {
        /// The listing of these a poll reads after one that read up to
        /// `mark`, and whether it is held to what changed since then: as it
        /// is, and not, where the forge has no way to ask.
        fn since(list: List<Self>, mark: Timestamp) -> (List<Self>, bool) {
            let _ = mark;
            (list, false)
        }

        /// Whether `forge` lists these by when each was made, where a poll
        /// weighs them by when each last changed: there one made long ago
        /// and changed since is listed past those the poll before had read,
        /// so the listing is read whole, and a first page that did not
        /// change says nothing of the pages past it, so it is asked with no
        /// validators.
        fn by_made(_forge: Forge) -> bool {
            false
        }

        /// Adds to `ids` those of the items this one follows, each of which
        /// a read that found it lists or had read before, where it reached
        /// what the poll before had read: a commit's parents, and none of
        /// any other item.
        fn follows(&self, _ids: &mut Vec<String>) {}
    }
}

/// An item a listing is read back by a poll of: an [`Issue`], a
/// [`PullRequest`], a [`Commit`] or a [`Release`], each of which a poll
/// tells from those it read, the first two by their number and when they
/// last changed, a commit by its sha, and a release by its tag and when it
/// was published.
pub trait Pollable: sealed::Sealed {}

impl sealed::Sealed for Issue {
    /// The issues changed since `mark`, as [`List::since`] asks for them.
    fn since(list: List<Self>, mark: jiff::Timestamp) -> (List<Self>, bool) {
        (list.since(mark), true)
    }

    /// On Forgejo, which lists issues by when each was made.
    fn by_made(forge: Forge) -> bool {
        forge == Forge::Forgejo
    }
}
impl Pollable for Issue {}
impl sealed::Sealed for PullRequest {}
impl Pollable for PullRequest {}
impl sealed::Sealed for Commit {
    /// Its parents.
    fn follows(&self, ids: &mut Vec<String>) {
        ids.extend_from_slice(self.parents());
    }
}
impl Pollable for Commit {}
impl sealed::Sealed for Release {}
impl Pollable for Release {}

impl<T: Pollable> List<T> {
    /// The same listing, read back by a poll to where the poll that left
    /// `cursor` stopped, reading at most `most_pages`, and one where it is
    /// none: in place of the most items and pages of the API's limits,
    /// which bound a listing read whole. A listing of issues is asked for
    /// those changed since the cursor's mark alone, and read to its end,
    /// as Forgejo's issues are at a first poll, with no mark to ask since.
    #[must_use]
    pub fn read_back(self, cursor: Cursor, most_pages: usize) -> Poll<T> {
        let by_made = T::by_made(self.forge());
        let (list, since) = match cursor.mark() {
            Some(mark) => T::since(self, mark),
            None => (self, false),
        };
        let whole = since || by_made;
        Poll {
            list,
            read: reading(&cursor, most_pages, whole),
            before: cursor,
            most: most_pages,
            whole,
            conditional: !by_made,
            found: Vec::new(),
        }
    }
}

/// The read of a listing after the poll that left `before`, reading at
/// most `most` pages, and every page where it is read `whole`.
fn reading(before: &Cursor, most: usize, whole: bool) -> ReadBack {
    if whole {
        ReadBack::whole(before.clone(), most)
    } else {
        ReadBack::new(before.clone(), most)
    }
}

/// The flow of a listing read back by a poll: the items made or changed
/// since the poll that left its cursor, in the order the forge listed
/// them, or nothing where the forge has no such repository, or shows none
/// to the token.
///
/// Its first page asks only for what changed since the cursor's
/// validators, and a `304` to it finds nothing, the cursor kept; a
/// Forgejo listing of issues is asked with none, as the module doc says.
/// Each page after is the one the listing names next, as [`List`] finds
/// it, read while the last held nothing the poll before had read, or, for
/// issues held to what changed since the mark and for Forgejo's at a first
/// poll, to the listing's end, as a read whole goes. An item the listing
/// leaves out, as GitHub's issues leave out its pull requests, is weighed
/// all the same. A read of commits is cut where a commit found names a
/// parent the read neither listed nor had read before. A page the
/// forge refuses is refused as the listing refuses it, and the caller
/// polls again with the cursor it had.
///
/// The next cursor remembers as many ids as a page lists: every item but a
/// commit is weighed by its time, and a commit read back by its sha is
/// found among the first page's of the poll before.
#[derive(Debug)]
pub struct Poll<T> {
    list: List<T>,
    before: Cursor,
    most: usize,
    /// Whether the listing is read whole: where it is held to what changed
    /// since the cursor's mark, or listed by when each was made.
    whole: bool,
    /// Whether the first page is asked with the cursor's validators: not
    /// where the listing is by when each was made, as Forgejo lists issues.
    conditional: bool,
    read: ReadBack,
    found: Vec<T>,
}

impl<T: Pollable> Poll<T> {
    /// What was found: cut where an item found follows one the read
    /// neither listed nor had read before, as nothing proves it reached
    /// what the poll before had read. A first poll has nothing to reach.
    fn done(&mut self) -> Step<Option<Polled<T>>> {
        let unread = |id: &String| {
            !self.read.listed(id) && !self.before.knows(&Stamped::new(id.as_str(), None))
        };
        let mut follows = Vec::new();
        for item in &self.found {
            item.follows(&mut follows);
        }
        if self.before.reads_back() && follows.iter().any(unread) {
            self.read.cut_short();
        }
        let found = std::mem::take(&mut self.found);
        Step::Done(Some(self.read.polled(found, self.list.page_size())))
    }
}

impl<T: Pollable> Flow for Poll<T> {
    type Output = Option<Polled<T>>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.read = reading(&self.before, self.most, self.whole);
        self.found.clear();
        // A read whole asks with no validators of its own, and a listing
        // of issues by when each last changed is asked with them all the
        // same: where its first page did not change, nothing past it did.
        let first = self.list.start();
        if self.conditional {
            self.before.asked(first)
        } else {
            first
        }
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
        let stamps: Vec<_> = weighed.iter().map(|(stamp, _)| stamp.clone()).collect();
        let onward = self.read.page(&response, &stamps);
        for (stamp, item) in weighed {
            // An item the forge listed on two pages, as it moved while they
            // were read, is found once.
            if let Some(item) = item
                && self.read.fresh(&stamp)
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
