//! A listing read back by a poll, a page at a time, to where the poll
//! before stopped.
//!
//! A poll that reads only the first page of a listing misses whatever was
//! made or changed past it since the poll before: a busy repository's runs,
//! a dependency update that opened forty pull requests, a release train
//! that pushed many tags. Nothing would say so. So a poll keeps a
//! [`Cursor`] of each listing it reads: the validators the server last
//! answered with, when the newest item it listed was made or last changed
//! (its mark), and the ids it has seen. The next poll asks for the first
//! page with the validators, and an answer that nothing changed ends it.
//! Otherwise it reads the next page while the last it read holds nothing
//! the poll before had read, up to the most pages it reads.
//!
//! An item is one the poll before had read where it was made or last
//! changed before the mark, or at the mark itself with an id seen: a
//! service that writes whole seconds stamps two items made in one second
//! alike, and the one made after the read would otherwise pass for read.
//! So the cursor keeps the id of every item at its mark. An id alone does
//! not say an item was read, since an item keeps its id when it changes,
//! so the id decides otherwise only where the item or the cursor has no
//! time to compare: a listing that writes no time, as a forge's tags have
//! none. Every item a page lists is weighed, not only those the caller
//! keeps: an item the caller filters out is never seen, and a page of them
//! would read as one the poll before had not reached.
//!
//! The read stops at the most pages it reads, so a cursor left untouched
//! for weeks does not page through a whole history in one poll; a read
//! that stops there, or at a next page the caller does not follow, before
//! it reached what the poll before had read, is cut, and says so. What it
//! read is sound all the same, so the cursor still moves: kept as it was,
//! it would read the same pages at every poll and never get past them. A
//! later page that is no success cuts the read too, and there the cursor
//! stays as it was, since the next poll may read what that page held. A
//! cursor that has read nothing yet reads the first page alone, unless it
//! reads the listing whole: with nothing to reach, a first poll would
//! otherwise read every page it may.
//!
//! A read stopped by an item the poll before had read holds a listing
//! ordered by time, newest first: only there does an item read say that
//! those listed after it were read too, and only there does a first page
//! that nothing changed on say that nothing changed past it. A listing
//! ordered otherwise is read [whole](ReadBack::whole): a forge's tags,
//! listed by name, where a tag made today sorts behind tags read long ago,
//! or a listing held to what changed since the mark, as a request asks with
//! a `since` at it, that the server lists by when each item was made. Such
//! a read asks for every page up to the most pages, whatever a page holds,
//! and is cut where it stops before the listing's end.
//!
//! [`ReadBack`] is the read of one poll, held as values: the caller asks
//! for each page, hands it each answer with the items it lists, and names
//! the page after it where the read goes on; it sends nothing itself, so it
//! fits inside any [`Flow`](crate::Flow). It tells the caller which items
//! are [fresh](ReadBack::fresh) to this poll, and makes what the poll
//! found [`Polled`]: those items, the next cursor, and how the read went.
//!
//! ```
//! use lunarlight_http::{After, Cursor, Headers, ReadBack, Response, Stamped};
//!
//! let cursor = Cursor::new(Default::default(), "2026-01-02T00:00:00Z".parse().ok(), Vec::new());
//! let mut read = ReadBack::new(cursor, 4);
//! let page = |items: &str| Response::new(200, Headers::new(), items);
//! // The first page lists only what is newer than the mark, so the next is read.
//! let first = [Stamped::written("b", "2026-01-04T00:00:00Z")];
//! assert!(read.page(&page("…"), &first));
//! assert_eq!(read.onward(After::Page("?page=2")), Some("?page=2"));
//! // The second holds an item the poll before had read, so the read stops there.
//! let second = [Stamped::written("a", "2026-01-01T00:00:00Z")];
//! assert!(!read.page(&page("…"), &second));
//! assert!(!read.cut());
//! let next = read.cursor(500);
//! assert_eq!(next.seen(), ["b", "a"]);
//! assert_eq!(next.mark(), "2026-01-04T00:00:00Z".parse().ok());
//! ```

use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::fmt;

use jiff::Timestamp;

use crate::request::{Request, conditions};
use crate::response::Response;
use crate::status;

/// What a request asks only for a change since, and what an answer gives
/// to ask that with: its `ETag` and its `Last-Modified`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Validators {
    etag: Option<String>,
    last_modified: Option<String>,
}

impl Validators {
    /// None: a request asked with them asks for its answer whatever it is.
    #[must_use]
    pub const fn none() -> Self {
        Self {
            etag: None,
            last_modified: None,
        }
    }

    /// `etag` and `last_modified`, each where an earlier answer gave it, as
    /// the caller kept them, and where a request can carry it back, as
    /// [`of`](Self::of) keeps them: a cursor made again from what a caller
    /// stored asks as the one it was stored from did.
    #[must_use]
    pub fn given(etag: Option<&str>, last_modified: Option<&str>) -> Self {
        let [(_, etag), (_, last_modified)] = conditions(etag, last_modified);
        Self {
            etag: etag.map(ToOwned::to_owned),
            last_modified: last_modified.map(ToOwned::to_owned),
        }
    }

    /// The validators `response` carries, each where a request can carry it
    /// back: a server that answers an `ETag` past ASCII, as RFC 9110's
    /// grammar of one lets it, would otherwise make every request asked
    /// with it one that no client sends, where without it the request asks
    /// for the answer whatever it is.
    #[must_use]
    pub fn of(response: &Response) -> Self {
        let header = |name| Some(response.headers.get(name)?.expose().to_string());
        let (etag, last_modified) = (header("etag"), header("last-modified"));
        Self::given(etag.as_deref(), last_modified.as_deref())
    }

    /// The `ETag`, where there is one.
    #[must_use]
    pub fn etag(&self) -> Option<&str> {
        self.etag.as_deref()
    }

    /// The `Last-Modified`, where there is one.
    #[must_use]
    pub fn last_modified(&self) -> Option<&str> {
        self.last_modified.as_deref()
    }

    /// `request`, asking only for what changed since these.
    #[must_use]
    pub fn asked(&self, request: Request) -> Request {
        request.conditional(self.etag(), self.last_modified())
    }

    /// Whether `response`, the answer to a request [`asked`](Self::asked)
    /// with these, says that nothing changed since them: a `304`, where
    /// there is one of them to ask with.
    ///
    /// A server may answer `304` to a request that carried none. It says
    /// nothing there: whoever holds nothing would take an empty copy, or an
    /// old one, for the answer. So it is no success then, and a caller
    /// refuses it as it refuses any other.
    #[must_use]
    pub const fn unchanged(&self, response: &Response) -> bool {
        (self.etag.is_some() || self.last_modified.is_some())
            && response.status == status::NOT_MODIFIED
    }
}

/// One item a page of a listing lists, as a poll weighs it: its id, and
/// when it was made or last changed, where the page says.
///
/// Its `Debug` shows its time and not its id, as a [`Cursor`]'s shows no
/// id: a feed's entry with no identifier is told apart by its link, and a
/// private feed's link carries its credential.
#[derive(Clone, PartialEq, Eq)]
pub struct Stamped {
    id: String,
    at: Option<Timestamp>,
}

impl Stamped {
    /// The item `id`, made or last changed `at`, where the page says.
    #[must_use]
    pub fn new(id: impl Into<String>, at: Option<Timestamp>) -> Self {
        Self { id: id.into(), at }
    }

    /// The item `id`, made or last changed when `at` says, read as an RFC
    /// 3339 timestamp, as an API writes one: no time where it names none,
    /// so an item whose time cannot be read is weighed by its id.
    #[must_use]
    pub fn written(id: impl Into<String>, at: &str) -> Self {
        Self::new(id, at.parse().ok())
    }

    /// Its id.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// When it was made or last changed, where the page says.
    #[must_use]
    pub const fn at(&self) -> Option<Timestamp> {
        self.at
    }
}

/// How far a poll read a listing: the validators the server last answered
/// with, when the newest item it listed was made or last changed, and the
/// ids it has seen, the newest first.
///
/// The default has read nothing. A caller keeps one for each listing it
/// polls, by the parts it is made of, and makes it again with
/// [`new`](Self::new).
///
/// Its `Debug` shows how many ids it has seen, and not the ids: an id is
/// whatever tells an item apart, which a feed's entry with no identifier
/// is told apart by its link, and a private feed's link carries its
/// credential.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Cursor {
    validators: Validators,
    mark: Option<Timestamp>,
    seen: Vec<String>,
}

impl Cursor {
    /// The cursor of `validators`, `mark`, when the newest item read was
    /// made or last changed, and `seen`, the ids seen, newest first.
    #[must_use]
    pub const fn new(validators: Validators, mark: Option<Timestamp>, seen: Vec<String>) -> Self {
        Self {
            validators,
            mark,
            seen,
        }
    }

    /// The validators the server last answered with.
    #[must_use]
    pub const fn validators(&self) -> &Validators {
        &self.validators
    }

    /// When the newest item the poll read was made or last changed, where
    /// an item said.
    #[must_use]
    pub const fn mark(&self) -> Option<Timestamp> {
        self.mark
    }

    /// The ids seen, the newest first.
    #[must_use]
    pub fn seen(&self) -> &[String] {
        &self.seen
    }

    /// `request` for the first page, asking only for what changed since the
    /// poll before.
    #[must_use]
    pub fn asked(&self, request: Request) -> Request {
        self.validators.asked(request)
    }

    /// Whether the poll before had read `item`: it was made or last changed
    /// before the mark, or at the mark with an id seen, as an item made in
    /// the second of the last one read is stamped alike where a service
    /// writes whole seconds; or, where the item or the cursor has no time
    /// to compare, its id is one seen.
    ///
    /// An item changed after the mark is new whatever its id, as a poll
    /// answers what changed: a caller that announces an item once for each
    /// of its states keeps its own record of what it announced.
    #[must_use]
    pub fn knows(&self, item: &Stamped) -> bool {
        let seen = || self.seen.contains(&item.id);
        match (item.at, self.mark) {
            (Some(at), Some(mark)) => match at.cmp(&mark) {
                Ordering::Less => true,
                Ordering::Equal => seen(),
                Ordering::Greater => false,
            },
            _ => seen(),
        }
    }

    /// Whether a poll reads past the first page: not where the cursor has
    /// read nothing to reach.
    #[must_use]
    pub const fn reads_back(&self) -> bool {
        self.mark.is_some() || !self.seen.is_empty()
    }
}

impl fmt::Debug for Stamped {
    /// Its time, and not its id.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Stamped")
            .field("at", &self.at)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for Cursor {
    /// Its validators and its mark, and how many ids it has seen in place
    /// of the ids.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Cursor")
            .field("validators", &self.validators)
            .field("mark", &self.mark)
            .field("seen", &self.seen.len())
            .finish()
    }
}

/// The page after one a listing read, as that page names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum After<T> {
    /// There is one, which the caller asks for by this.
    Page(T),
    /// There is one, which the caller does not follow, as it leads
    /// somewhere the caller does not ask.
    Unfollowed,
    /// There is none: the listing ends.
    End,
}

/// What the first page of a read answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum First {
    /// It is not read yet.
    Unread,
    /// Nothing changed since the poll before.
    Unchanged,
    /// No success, so it lists nothing.
    Refused,
    /// The listing.
    Listed,
}

/// Where a read stops reading on, short of the most pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Until {
    /// At a page that holds an item the poll before had read.
    Reached,
    /// At the listing's end, whatever the cursor read: the read is whole.
    End,
}

/// The read of a listing by one poll, a page at a time, held as values.
///
/// The caller asks for the first page as [`asked`](Self::asked) writes it,
/// and hands each answer to [`page`](Self::page) with every item it lists.
/// Where that says to read on, the caller names the page after it to
/// [`onward`](Self::onward), which hands back what to ask for next or
/// nothing where the read stops. Once it stops, [`cursor`](Self::cursor)
/// is the cursor the next poll reads with.
///
/// Its `Debug` shows how many ids it holds, and not the ids, as a
/// [`Cursor`]'s does.
#[derive(Clone, PartialEq, Eq)]
pub struct ReadBack {
    before: Cursor,
    /// What the first page is asked only for a change since: none where the
    /// read is whole, unless the caller says so.
    asked: Validators,
    most: usize,
    pages: usize,
    first: First,
    validators: Validators,
    newest: Option<Timestamp>,
    /// The ids of the items stamped with the newest time, which the next
    /// cursor keeps whatever it remembers.
    at_newest: Vec<String>,
    ids: Vec<String>,
    held: BTreeSet<String>,
    /// The ids of the items found fresh to this poll.
    found: BTreeSet<String>,
    onward: bool,
    /// Where it stops reading on.
    until: Until,
    cut: bool,
    /// Whether a later page was no success, which leaves what lies past it
    /// unread.
    failed: bool,
}

impl ReadBack {
    /// The read of a listing after the poll that left `before`, reading at
    /// most `most_pages`, the first among them: one where it is none.
    #[must_use]
    pub fn new(before: Cursor, most_pages: usize) -> Self {
        Self {
            asked: before.validators.clone(),
            before,
            most: most_pages.max(1),
            pages: 0,
            first: First::Unread,
            validators: Validators::none(),
            newest: None,
            at_newest: Vec::new(),
            ids: Vec::new(),
            held: BTreeSet::new(),
            found: BTreeSet::new(),
            onward: false,
            until: Until::Reached,
            cut: false,
            failed: false,
        }
    }

    /// The read of a listing in whatever order it is listed, after the poll
    /// that left `before`: every page, up to `most_pages`, the first among
    /// them and one where it is none, whatever a page holds.
    ///
    /// Where a listing is not ordered by time, newest first, an item the
    /// poll before had read says nothing of those listed after it, and a
    /// first page that nothing changed on says nothing of the pages after
    /// it. So the read goes on to the listing's end, and is cut where the
    /// most pages stop it before, and [`asked`](Self::asked) writes the
    /// first request with no validators. A listing held to what changed
    /// since the mark that is ordered by time after all costs at most a
    /// page more so, and an item at the mark's time listed past one at it
    /// that was read is found. A first poll reads every page it may as
    /// well: the next poll finds what is fresh on each by the ids this one
    /// read there, and would otherwise find every item past the first page
    /// fresh.
    ///
    /// The next cursor keeps the first page's validators all the same, as
    /// they are harmless to a read that never asks with them, and one that
    /// is [`conditional`](Self::conditional) does.
    #[must_use]
    pub fn whole(before: Cursor, most_pages: usize) -> Self {
        Self {
            until: Until::End,
            asked: Validators::none(),
            ..Self::new(before, most_pages)
        }
    }

    /// The same read, asking for the first page only where it changed since
    /// the poll before, as a read that is not whole asks: for a listing read
    /// whole whose first page says all the same whether anything changed, as
    /// one held to what changed since the mark says where it is ordered by
    /// time.
    #[must_use]
    pub fn conditional(self) -> Self {
        Self {
            asked: self.before.validators.clone(),
            ..self
        }
    }

    /// `request` for the first page, asking only for what changed since the
    /// poll before, or as it is where the read is whole and not
    /// [`conditional`](Self::conditional).
    #[must_use]
    pub fn asked(&self, request: Request) -> Request {
        self.asked.asked(request)
    }

    /// Whether `response`, the answer to the request for the first page,
    /// says that nothing changed since the poll before, as
    /// [`Validators::unchanged`] says of those the page was asked with: not
    /// where it was asked with none, nor of a later page.
    #[must_use]
    pub fn unchanged(&self, response: &Response) -> bool {
        self.first == First::Unread && self.asked.unchanged(response)
    }

    /// Weighs the page `response` answered, which lists `items`, and says
    /// whether to read the page after it: where the poll before read
    /// something, while no item the page lists is one it had read, or,
    /// where the read is whole, whatever the page lists.
    ///
    /// A first page that answers that nothing [changed](Self::unchanged)
    /// ends the read, the cursor kept as it was. A page that is no success ends it too, its
    /// items passed over, for the caller to read as it reads any refusal;
    /// a later one cuts it, as what lies past it is left unread.
    pub fn page(&mut self, response: &Response, items: &[Stamped]) -> bool {
        let first = self.first == First::Unread;
        let unchanged = self.unchanged(response);
        self.pages = self.pages.saturating_add(1);
        self.onward = false;
        if unchanged {
            self.first = First::Unchanged;
            return false;
        }
        if !response.succeeded() {
            if first {
                self.first = First::Refused;
            } else {
                self.failed = true;
                self.cut = true;
            }
            return false;
        }
        if first {
            self.first = First::Listed;
            self.validators = Validators::of(response);
        }
        for item in items {
            self.date(item);
            // An item that moved from one page to the next while they were
            // read is listed twice, and kept once.
            if self.held.insert(item.id.clone()) {
                self.ids.push(item.id.clone());
            }
        }
        self.onward = match self.until {
            Until::Reached => {
                self.before.reads_back() && !items.iter().any(|item| self.before.knows(item))
            }
            Until::End => true,
        };
        self.onward
    }

    /// Whether `item`, which a page this read weighed lists, is fresh to
    /// this poll: one the poll before had not read, and the first time
    /// this read is asked of it. An item that moved from one page to the
    /// next while they were read is listed twice, and is fresh once.
    pub fn fresh(&mut self, item: &Stamped) -> bool {
        !self.before.knows(item) && self.found.insert(item.id.clone())
    }

    /// Whether a page this read weighed listed an item of the id `id`.
    #[must_use]
    pub fn listed(&self, id: &str) -> bool {
        self.held.contains(id)
    }

    /// Cuts the read, where the caller finds that nothing proves it reached
    /// what the poll before had read, though a page held an item it had:
    /// a commit found that names a parent the read neither listed nor had
    /// read before, as a merge of commits dated before the head read names
    /// one, where a forge lists commits by their dates.
    pub const fn cut_short(&mut self) {
        self.cut = true;
    }

    /// Keeps `item`'s time where it is the newest read, and its id where it
    /// is stamped with the newest time.
    fn date(&mut self, item: &Stamped) {
        let Some(at) = item.at else {
            return;
        };
        let later = self
            .newest
            .map_or(Ordering::Greater, |newest| at.cmp(&newest));
        if later == Ordering::Greater {
            self.newest = Some(at);
            self.at_newest.clear();
        }
        if later != Ordering::Less {
            self.at_newest.push(item.id.clone());
        }
    }

    /// What to ask for after the page last weighed, where the read goes on:
    /// `after`'s page while fewer than the most pages are read. Nothing
    /// where the last page said not to read on, where the listing ends, or
    /// where the read is cut, at the most pages or at a page the caller
    /// does not follow.
    pub fn onward<T>(&mut self, after: After<T>) -> Option<T> {
        if !std::mem::take(&mut self.onward) {
            return None;
        }
        match after {
            After::End => None,
            After::Page(page) if self.pages < self.most => Some(page),
            After::Page(_) | After::Unfollowed => {
                self.cut = true;
                None
            }
        }
    }

    /// How many pages were weighed.
    #[must_use]
    pub const fn pages(&self) -> usize {
        self.pages
    }

    /// Whether the listing changed since the poll before: its first page
    /// is no answer that nothing did.
    #[must_use]
    pub const fn changed(&self) -> bool {
        !matches!(self.first, First::Unchanged)
    }

    /// Whether it stopped before it reached what the poll before had read:
    /// at the most pages it reads, or at a next page the caller does not
    /// follow, while the last page it read held nothing the poll before had
    /// read, or before the listing's end where it is whole;
    /// at a later page that was no success; or where the caller
    /// [cut it short](Self::cut_short).
    #[must_use]
    pub const fn cut(&self) -> bool {
        self.cut
    }

    /// When the newest item the pages read list was made or last changed,
    /// where one says.
    #[must_use]
    pub const fn newest(&self) -> Option<Timestamp> {
        self.newest
    }

    /// The cursor the next poll reads with, remembering the newest
    /// `remembered` ids, enough to cover any one poll: the validators of
    /// the first page, the newest item's time, or the mark before where no
    /// item said one, and the ids of the items at that time, then each id
    /// listed, in the order the pages listed them, then those seen before,
    /// each once. The ids at the newest time are kept even past
    /// `remembered`, since an item made later in that time is told from
    /// them by its id alone.
    ///
    /// A read whole of a listing whose items have no time tells what is
    /// fresh by the ids alone, so there `remembered` must cover the most
    /// pages times the items a page lists: an id dropped past it is found
    /// again.
    ///
    /// Where the listing did not change, or its first page was no listing,
    /// the cursor as it was. So too where a later page was no success: the
    /// items on it and past it are unread, and the next poll reaches them
    /// only by a cursor that does not pass them. The first page's
    /// validators would answer that nothing changed, the newest time would
    /// say they were read, and the ids read would stop the next read at the
    /// pages this one read, before the one that failed. The next poll reads
    /// those pages again, and gets on as far as the service lets it.
    #[must_use]
    pub fn cursor(&self, remembered: usize) -> Cursor {
        if self.first != First::Listed || self.failed {
            return self.before.clone();
        }
        let mut kept = BTreeSet::new();
        let mut seen = Vec::new();
        once_each(&mut kept, &mut seen, &self.at_newest);
        let bound = remembered.max(seen.len());
        once_each(
            &mut kept,
            &mut seen,
            self.ids.iter().chain(&self.before.seen),
        );
        seen.truncate(bound);
        Cursor {
            validators: self.validators.clone(),
            mark: self.newest.or(self.before.mark),
            seen,
        }
    }

    /// What the poll found: `items`, the next cursor, remembering the
    /// newest `remembered` ids as [`cursor`](Self::cursor) does, and how
    /// the read went.
    #[must_use]
    pub fn polled<T>(&self, items: Vec<T>, remembered: usize) -> Polled<T> {
        Polled {
            items,
            cursor: self.cursor(remembered),
            cut: self.cut,
            changed: self.changed(),
        }
    }
}

/// What a poll of a listing found: the items the flow that read it hands
/// back, the cursor the next poll reads with, and how the read went, as a
/// [`ReadBack`] makes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Polled<T> {
    items: Vec<T>,
    cursor: Cursor,
    cut: bool,
    changed: bool,
}

impl<T> Polled<T> {
    /// The items, as the flow that made it chose them: those the poll
    /// before had not read, each once, or every item the pages listed,
    /// as that flow says.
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
    /// read, as [`ReadBack::cut`] says: items made or changed between the
    /// two were not read, and the next poll does not read them either,
    /// unless a later page was no success, which keeps the cursor.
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

impl fmt::Debug for ReadBack {
    /// How far it read, and how many ids it holds in place of the ids.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReadBack")
            .field("before", &self.before)
            .field("most", &self.most)
            .field("pages", &self.pages)
            .field("first", &self.first)
            .field("validators", &self.validators)
            .field("newest", &self.newest)
            .field("at_newest", &self.at_newest.len())
            .field("listed", &self.ids.len())
            .field("found", &self.found.len())
            .field("onward", &self.onward)
            .field("until", &self.until)
            .field("cut", &self.cut)
            .field("failed", &self.failed)
            .finish_non_exhaustive()
    }
}

/// Each of `ids` not `kept` yet, added to `seen` in turn and kept.
fn once_each<'a>(
    kept: &mut BTreeSet<&'a str>,
    seen: &mut Vec<String>,
    ids: impl IntoIterator<Item = &'a String>,
) {
    for id in ids {
        if kept.insert(id) {
            seen.push(id.clone());
        }
    }
}

#[cfg(test)]
mod tests;
