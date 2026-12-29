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
//! A caller that keeps a record of its own of what it has announced, by an
//! identity of its own, reads a poll [`every`](Poll::every) way: it hands
//! back each item the pages it read listed, [`Judged`] fresh or not by the
//! cursor, as often as they listed it, and the caller sorts them by its
//! record. It reads the same pages, and leaves the same cursor, as the
//! poll that hands back the fresh ones alone.
//!
//! A listing of commits is by their dates, which their authors' clocks
//! wrote: a merge of commits dated before the head the poll before read
//! lists them past that head, on a page the read may stop before. So a
//! read of commits is cut where a commit it found names a parent it
//! neither listed nor had read before, as nothing then proves it reached
//! what the poll before had read. A parent older than the ids a cursor
//! remembers cuts it too, though nothing may be missing.
//!
//! An owner's activity is weighed by its id alone, as a commit is by its
//! sha: a thing that happened never changes, and GitHub lists an event up
//! to hours after it happened, so one listed late carries a time before
//! what the poll before read, and would pass for read by its time. It is
//! found where it is listed on a page the read reaches; past that page it
//! is not, and nothing says so.
//!
//! A security alert is weighed by its number and when it last changed. A
//! poll asks GitHub for a tool's alerts by when each last changed, newest
//! first, which GitHub lists them by where it is asked, so the read stops
//! at an alert the poll before had read as a read of issues does. GitLab
//! lists its vulnerabilities by when each was detected, and its GraphQL API
//! asks no other order and nothing changed since, so a vulnerability
//! detected long ago and resolved since sits past those the poll before
//! had read: the listing is read whole, as Forgejo's issues are, and asked
//! with no validators, which a query sent by `POST` carries none of.
//!
//! A tag is weighed by its name alone, as the `tag` module says: GitLab's
//! tags are asked last changed first and Forgejo's are listed newest
//! first, so a read stops at a name the poll before read; GitHub lists
//! them by name, so its listing is read whole, with no validators, and
//! the next cursor remembers every name the read may list, the most pages
//! times a page's tags, as a read whole of items with no time tells what
//! is fresh by the names alone. Asked for its
//! [`tags_newest_first`](crate::Repository::tags_newest_first), it lists
//! them by when each one's commit was committed, and the read stops at a
//! name as the others' do: a tag of an old commit is past the page it stops
//! at, and not found.
//!
//! GitHub does not say in what order it lists an owner's packages or a
//! package's versions, so a poll reads either whole. A caller that takes
//! them to be the newest first says so, by
//! [`newest_first`](List::newest_first), and a poll then stops at the page
//! that reaches what the poll before had read, and asks its first page with
//! the cursor's validators.

use std::convert::identity;

use lunarlight_http::{
    Cursor, Flow, Polled, ReadBack, Request, Response, Stamped, Step, Validators,
};

use crate::activity::Activity;
use crate::alert::Alert;
use crate::api::Forge;
use crate::commit::Commit;
use crate::error::Error;
use crate::issue::Issue;
use crate::list::List;
use crate::pull::PullRequest;
use crate::release::Release;
use crate::tag::Tag;

/// What keeps [`Pollable`] to the items here.
pub(crate) mod sealed {
    use jiff::Timestamp;

    use crate::api::Forge;
    use crate::list::List;

    /// An item of this crate a poll reads back.
    pub trait Sealed: Sized {
        /// The listing of these as a poll reads it: by when each last
        /// changed, newest first, where the forge lists them otherwise
        /// unless it is asked so.
        fn by_change(list: List<Self>) -> List<Self> {
            list
        }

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

        /// Whether these are weighed by their ids alone, with no time: a
        /// read of them whole tells what is fresh by the ids it remembers,
        /// so the next cursor remembers every id it may list, the most
        /// pages times a page's items, as http's `ReadBack::cursor` says,
        /// or each poll would find every item past the first page fresh.
        fn untimed() -> bool {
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
/// [`PullRequest`], a [`Commit`], a [`Release`], a [`Tag`], an owner's
/// [`Activity`] or a security [`Alert`], each of which a poll tells from
/// those it read, the first two by their number and when they last
/// changed, a commit by its sha, a release by its tag and when it was
/// published, a tag by its name, an activity by its id, and an alert by
/// its number and when it last changed.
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
impl sealed::Sealed for Activity {}
impl Pollable for Activity {}
impl sealed::Sealed for Tag {
    /// On GitLab, asked by when each last changed, newest first.
    fn by_change(list: List<Self>) -> List<Self> {
        if list.forge() == Forge::GitLab {
            list.asking("order_by", "updated").asking("sort", "desc")
        } else {
            list
        }
    }

    /// On GitHub, which lists tags by their names.
    fn by_made(forge: Forge) -> bool {
        forge == Forge::GitHub
    }

    /// A tag is weighed by its name.
    fn untimed() -> bool {
        true
    }
}
impl Pollable for Tag {}
impl sealed::Sealed for Alert {
    /// On GitHub, asked by when each last changed, newest first: GitHub
    /// lists a tool's alerts by when each was raised unless it is asked
    /// so.
    fn by_change(list: List<Self>) -> List<Self> {
        if list.forge() == Forge::GitHub {
            list.asking("sort", "updated").asking("direction", "desc")
        } else {
            list
        }
    }

    /// On GitLab, which lists vulnerabilities by when each was detected.
    fn by_made(forge: Forge) -> bool {
        forge == Forge::GitLab
    }
}
impl Pollable for Alert {}

impl<T: Pollable> List<T> {
    /// The same listing, read back by a poll to where the poll that left
    /// `cursor` stopped, reading at most `most_pages`, and one where it is
    /// none: in place of the most items and pages of the API's limits,
    /// which bound a listing read whole. A listing of issues is asked for
    /// those changed since the cursor's mark alone, and read to its end,
    /// as Forgejo's issues are at a first poll, with no mark to ask since,
    /// and GitLab's vulnerabilities at every poll, and GitHub's packages and
    /// their versions unless the caller says they are
    /// [`newest_first`](List::newest_first). GitHub's alerts are asked by
    /// when each last changed.
    #[must_use]
    pub fn read_back(self, cursor: Cursor, most_pages: usize) -> Poll<T> {
        let list = T::by_change(self);
        // A query is sent by `POST`, which is asked with no validators.
        let cursor = if list.of_graph() {
            Cursor::new(Validators::default(), cursor.mark(), cursor.seen().to_vec())
        } else {
            cursor
        };
        let by_made = T::by_made(list.forge()) && !list.is_newest_first();
        let (list, since) = match cursor.mark() {
            Some(mark) => T::since(list, mark),
            None => (list, false),
        };
        let whole = since || by_made;
        let reading = match (by_made, since) {
            (true, _) => Reading::Whole,
            (false, true) => Reading::Since,
            (false, false) => Reading::Back,
        };
        let page = list.page_size();
        let remembered = if whole && T::untimed() {
            most_pages.saturating_mul(page)
        } else {
            page
        };
        Poll {
            list,
            remembered,
            read: reading.after(&cursor, most_pages),
            before: cursor,
            most: most_pages,
            reading,
            found: Vec::new(),
        }
    }
}

/// An item a page of a poll's listing listed, and whether it is fresh: one
/// the poll before had not read, as the cursor it read with knows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Judged<T> {
    item: T,
    fresh: bool,
}

impl<T> Judged<T> {
    /// The item.
    #[must_use]
    pub const fn item(&self) -> &T {
        &self.item
    }

    /// The item, taken.
    #[must_use]
    pub fn into_item(self) -> T {
        self.item
    }

    /// Whether the poll before had not read it, as its cursor knows: made
    /// or changed past the cursor's mark, or at it with an id the cursor
    /// had not seen.
    #[must_use]
    pub const fn fresh(&self) -> bool {
        self.fresh
    }
}

/// How far a poll reads its listing.
#[derive(Debug, Clone, Copy)]
enum Reading {
    /// To what the poll before had read, by when each item last changed.
    Back,
    /// Whole, as it is held to what changed since the cursor's mark: by when
    /// each item last changed, so where its first page did not change,
    /// nothing past it did.
    Since,
    /// Whole, as it is by when each item was made, as Forgejo lists issues:
    /// its first page says nothing of those past it, and is asked with no
    /// validators.
    Whole,
}

impl Reading {
    /// The read of the listing after the poll that left `before`, reading at
    /// most `most` pages.
    fn after(self, before: &Cursor, most: usize) -> ReadBack {
        let before = before.clone();
        match self {
            Self::Back => ReadBack::new(before, most),
            Self::Since => ReadBack::whole(before, most).conditional(),
            Self::Whole => ReadBack::whole(before, most),
        }
    }
}

/// The flow of a listing read back by a poll: the items made or changed
/// since the poll that left its cursor, in the order the forge listed
/// them, or nothing where the forge has no such repository, or shows none
/// to the token.
///
/// Its first page asks only for what changed since the cursor's
/// validators, and a `304` to it finds nothing, the cursor kept, but
/// where the cursor holds none, a `304` is refused, as nobody asked for it; a
/// Forgejo listing of issues and GitLab's vulnerabilities are asked with
/// none, as the module doc says.
/// Each page after is the one the listing names next, as [`List`] finds
/// it, read while the last held nothing the poll before had read, or, for
/// issues held to what changed since the mark, for Forgejo's at a first
/// poll and for GitLab's vulnerabilities, to the listing's end, as a read
/// whole goes. An item the listing
/// leaves out, as GitHub's issues leave out its pull requests, is weighed
/// all the same. A read of commits is cut where a commit found names a
/// parent the read neither listed nor had read before. A page the
/// forge refuses is refused as the listing refuses it, and the caller
/// polls again with the cursor it had.
///
/// The next cursor remembers as many ids as a page lists: every item but a
/// commit, a tag and an activity is weighed by its time, and one read back
/// by its id alone is found among the first page's of the poll before. A
/// read of GitHub's tags, whole and by their names alone, remembers every
/// name it may list.
#[derive(Debug)]
pub struct Poll<T> {
    list: List<T>,
    before: Cursor,
    most: usize,
    reading: Reading,
    read: ReadBack,
    found: Vec<Judged<T>>,
    /// How many ids the next cursor remembers.
    remembered: usize,
}

/// The flow of a listing read back by a poll that hands back every item
/// the pages it read listed, each [`Judged`] fresh or not, as
/// [`Poll::every`] makes it.
///
/// It reads the pages the [`Poll`] it was made from reads, and leaves the
/// same cursor, cut where that is. What it finds is http's [`Polled`] of
/// those items: in the order the forge listed them, an item the forge
/// listed on two pages, as it moved while they were read, as often as it
/// listed it, each judged by the cursor alone, so a caller that tells them
/// apart by an identity of its own keeps whichever it likes. An item the
/// listing leaves out, as GitHub's issues leave out its pull requests, is
/// weighed and not handed back. Nothing where the forge has no such
/// repository, or shows none to the token.
#[derive(Debug)]
pub struct Every<T>(Poll<T>);

impl<T: Pollable> Poll<T> {
    /// The same poll, handing back every item the pages it read listed,
    /// each judged fresh or not by the cursor, for a caller that sorts
    /// them by a record of its own, as [`Every`] says.
    #[must_use]
    pub fn every(self) -> Every<T> {
        Every(self)
    }

    /// What was found, each item as `hand` makes it: cut where a fresh item
    /// follows one the read neither listed nor had read before, as nothing
    /// proves it reached what the poll before had read. A first poll has
    /// nothing to reach.
    fn done<U>(&mut self, hand: fn(Judged<T>) -> U) -> Step<Option<Polled<U>>> {
        let unread = |id: &String| {
            !self.read.listed(id) && !self.before.knows(&Stamped::new(id.as_str(), None))
        };
        let mut follows = Vec::new();
        for judged in self.found.iter().filter(|judged| judged.fresh) {
            judged.item.follows(&mut follows);
        }
        if self.before.reads_back() && follows.iter().any(unread) {
            self.read.cut_short();
        }
        let found = std::mem::take(&mut self.found).into_iter().map(hand);
        let found = found.collect();
        Step::Done(Some(self.read.polled(found, self.remembered)))
    }

    /// The request for the first page, the read begun again.
    fn begin(&mut self) -> Request {
        self.read = self.reading.after(&self.before, self.most);
        self.found.clear();
        let first = self.list.start();
        self.read.asked(first)
    }

    /// What `response` comes to: each item it lists kept where it is
    /// fresh, or kept judged where `every` item is, and then the next page
    /// asked for, or what was found, each item as `hand` makes it.
    ///
    /// # Errors
    ///
    /// Where the forge refuses a page, answers one that is too long or not
    /// a listing, or names a next page that cannot be read or is outside
    /// its API.
    fn step<U>(
        &mut self,
        response: &Response,
        every: bool,
        hand: fn(Judged<T>) -> U,
    ) -> Result<Step<Option<Polled<U>>>, Error> {
        if self.read.unchanged(response) {
            self.read.page(response, &[]);
            return Ok(self.done(hand));
        }
        let Some((page, weighed)) = self.list.read(response)? else {
            return Ok(Step::Done(None));
        };
        let stamps: Vec<_> = weighed.iter().map(|(stamp, _)| stamp.clone()).collect();
        let onward = self.read.page(response, &stamps);
        for (stamp, item) in weighed {
            let Some(item) = item else {
                continue;
            };
            if every {
                // Judged by the cursor alone, each time it is listed.
                let fresh = !self.before.knows(&stamp);
                self.found.push(Judged { item, fresh });
            } else if self.read.fresh(&stamp) {
                // An item the forge listed on two pages, as it moved while
                // they were read, is found once.
                self.found.push(Judged { item, fresh: true });
            }
        }
        if !onward {
            return Ok(self.done(hand));
        }
        let after = self.list.after(response, page.end, page.listed)?;
        Ok(match self.read.onward(after) {
            Some(next) => Step::Send(self.list.follow(next)),
            None => self.done(hand),
        })
    }
}

impl<T: Pollable> Flow for Poll<T> {
    type Output = Option<Polled<T>>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.begin()
    }

    /// # Errors
    ///
    /// Where the forge refuses a page, answers one that is too long or not
    /// a listing, or names a next page that cannot be read or is outside
    /// its API.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        self.step(&response, false, Judged::into_item)
    }
}

impl<T: Pollable> Flow for Every<T> {
    type Output = Option<Polled<Judged<T>>>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.0.begin()
    }

    /// # Errors
    ///
    /// As [`Poll`]'s.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        self.0.step(&response, true, identity)
    }
}

#[cfg(test)]
mod tests;
