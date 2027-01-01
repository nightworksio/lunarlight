//! A feed read back by a poll, to where the poll before stopped.
//!
//! A reader that follows a feed polls it, and wants what it had not read
//! before. So a poll keeps a [`Cursor`] of the feed and reads it back
//! through `lunarlight_http`'s [`ReadBack`], as every listing a service
//! polls is read: the feed's address asked only for what changed since the
//! cursor's validators, then, where the feed is paged as RFC 5005 pages
//! one, its next page while the last held no entry the poll before had
//! read, up to the most pages the caller reads.
//!
//! An entry is weighed by what tells it apart, its identifier or else its
//! link as written, and never by its times: a feed's times are written by
//! its author, and a post is often published with the time its draft was
//! begun, before the newest one read. An entry with neither is known by
//! nothing, and is found at every poll, as how to tell it apart is the
//! caller's.
//!
//! What a poll finds is [`Found`]: `lunarlight_http`'s [`Polled`], the
//! entries the poll before had not read, in the order the pages wrote
//! them, each once, the next cursor, and how the read went; beside it what
//! the feed's first page says of itself, its [`Head`], and when the server
//! answered it, by its `Date`. A reader names what it tells of the entries
//! by the feed's title, and dates a first poll, whose cursor has no time,
//! by the server's clock and not its own. The cursor's `Debug` shows how
//! many ids it has seen and not the ids, which are a private feed's links
//! as often as not.

use std::fmt;

use jiff::Timestamp;
use lunarlight_http::base::{LED, has_login, led};
use lunarlight_http::{
    After, Cursor, Flow, HttpError, Method, Polled, ReadBack, Request, Response, Stamped, Step,
    UnansweredKind,
};
use lunarlight_said::Message;
use lunarlight_secret::SecretText;
use lunarlight_url::Url;

use crate::error::{Error, Kind};
use crate::feed::{Entry, Head};
use crate::messages;
use crate::options::Options;
use crate::read::read;

/// The media types a poll asks a feed's address for, the feed's own first.
pub const ACCEPT: &str = "application/atom+xml, application/rss+xml, application/feed+json, \
     application/xml;q=0.9, text/xml;q=0.9, application/json;q=0.9, */*;q=0.8";

/// Why a poll of a feed found nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PollError {
    /// A page is no feed read here, as the [`Error`] says.
    Unread(Error),
    /// The server answered a page with no success, of this status. The first
    /// page's answer that nothing changed is none where the cursor holds
    /// validators to ask with, and is one, a `304`, where it holds none.
    Refused(u16),
    /// Nothing answered the request for a page, as the client says.
    Unanswered(UnansweredKind),
}

impl PollError {
    /// The error's kind, in `snake_case`: the [`Kind`] of a page that is no
    /// feed, or `refused` or `unanswered`, as a vector expects it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Unread(error) => error.reason().name(),
            Self::Refused(_) => "refused",
            Self::Unanswered(_) => "unanswered",
        }
    }
}

impl PollError {
    fn message(&self) -> Message<'_> {
        match self {
            Self::Unread(error) => messages::poll_unread(error),
            Self::Refused(status) => messages::poll_refused(*status),
            Self::Unanswered(kind) => messages::poll_unanswered(&format!("{kind:?}")).into_owned(),
        }
    }
}

lunarlight_said::says!(PollError);

impl std::error::Error for PollError {}

impl From<HttpError> for PollError {
    fn from(error: HttpError) -> Self {
        Self::Unanswered(error.unanswered())
    }
}

/// What a poll of a feed found: the entries the poll before had not read,
/// with the next cursor and how the read went, as [`Polled`] holds them;
/// what the feed's first page says of itself; and when the server answered
/// that page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    polled: Polled<Entry>,
    head: Option<Head>,
    date: Option<Timestamp>,
    unreadable: usize,
}

impl Found {
    /// The entries the poll before had not read, the next cursor and how
    /// the read went.
    #[must_use]
    pub const fn polled(&self) -> &Polled<Entry> {
        &self.polled
    }

    /// The same, taken.
    #[must_use]
    pub fn into_polled(self) -> Polled<Entry> {
        self.polled
    }

    /// What the feed's first page says of itself: its format, its title and
    /// its link. Nothing where the server answered that nothing changed,
    /// which sends no feed.
    #[must_use]
    pub const fn head(&self) -> Option<&Head> {
        self.head.as_ref()
    }

    /// When the server answered the first page, as its `Date` names it, an
    /// answer that nothing changed as well: nothing where it names none, or
    /// none that reads as an HTTP date.
    #[must_use]
    pub const fn date(&self) -> Option<Timestamp> {
        self.date
    }

    /// How many entries of the pages read nest too deep and are passed over,
    /// as [`Feed::unreadable`](crate::Feed::unreadable) counts a page's. The
    /// cursor remembers none of them, so each poll counts those it reads.
    #[must_use]
    pub const fn unreadable(&self) -> usize {
        self.unreadable
    }
}

/// The flow of a poll of a feed: the entries it holds that the poll which
/// left its cursor had not read, and whether the read was cut, at the most
/// pages it reads or at a next page on another host, which is not
/// followed; and what its first page says of the feed, and when it was
/// answered, as [`Found`] holds them.
///
/// Its first request asks the feed's address only for what changed since
/// the cursor's validators, and a `304` finds nothing, the cursor kept;
/// where it holds none, a `304` is refused.
/// Each page after is the one the last names [next](crate::Feed::next),
/// followed only at the address's own origin: a next page elsewhere ends
/// the read, cut, as a credential the caller sends with the address is not
/// to follow it. Each page is read within the options, its relative links
/// against its own address. A page the server refuses, or that is no feed,
/// is refused, and the caller polls again with the cursor it had.
///
/// The next cursor remembers twice as many ids as the read listed: its
/// own, and as many of those read before, for an entry that leaves the
/// feed and comes back, as a feed of what is read most writes them. It
/// never remembers fewer than the cursor before held, up to twice the most
/// entries the options let a page hold: a feed that answers no entries
/// once, or fewer than it held, would otherwise forget what it had seen,
/// and each entry it then lists again would be found again. The bound
/// keeps a cursor the caller made larger than any read leaves from being
/// carried on whole, as each entry a page lists is looked up in it.
pub struct Poll {
    address: SecretText,
    options: Options,
    before: Cursor,
    most: usize,
    read: ReadBack,
    /// The page last asked for.
    page: SecretText,
    listed: usize,
    found: Vec<Entry>,
    /// What the first page says of the feed, once it is read.
    head: Option<Head>,
    /// When the first page was answered.
    date: Option<Timestamp>,
    /// How many entries of the pages read are passed over.
    unreadable: usize,
}

impl Poll {
    /// The poll of the feed at `address` after the poll that left `cursor`,
    /// reading at most `most_pages`, and one where it is none, within the
    /// default [`Options`].
    #[must_use]
    pub fn new(address: impl Into<SecretText>, cursor: Cursor, most_pages: usize) -> Self {
        let address = address.into();
        Self {
            page: address.clone(),
            address,
            options: Options::new(),
            read: ReadBack::new(cursor.clone(), most_pages),
            before: cursor,
            most: most_pages,
            listed: 0,
            found: Vec::new(),
            head: None,
            date: None,
            unreadable: 0,
        }
    }

    /// The same poll, each page read within `options`, whose own address is
    /// passed over for the page's.
    #[must_use]
    pub fn options(self, options: Options) -> Self {
        Self { options, ..self }
    }

    /// The request for the page at `url`, read no further than the options
    /// let a feed be.
    fn asking(&self, url: SecretText) -> Request {
        Request::new(Method::Get, url)
            .accepting(ACCEPT)
            .at_most(self.options.limits.most_bytes())
    }

    /// Where the read goes after a page whose next page is `next`.
    fn after(&self, next: Option<&str>) -> After<SecretText> {
        let Some(next) = next else {
            return After::End;
        };
        let origin = |url: &str| Url::parse(url.trim()).ok().map(|url| url.origin());
        // A login is sent on as a credential of its own, so a page with one
        // is followed to no origin.
        match (origin(next), origin(&self.address.expose())) {
            (Some(there), Some(here)) if there.same_origin(&here) && !has_login(next) => {
                After::Page(led(next, LED))
            }
            _ => After::Unfollowed,
        }
    }

    /// What was found.
    fn done(&mut self) -> Step<Found> {
        let found = std::mem::take(&mut self.found);
        Step::Done(Found {
            polled: self.read.polled(found, self.remembered()),
            head: self.head.take(),
            date: self.date,
            unreadable: self.unreadable,
        })
    }
}

impl Poll {
    /// How many ids the next cursor remembers: twice as many as the read
    /// listed, and no fewer than the cursor before held, up to twice the
    /// most entries a page may hold.
    fn remembered(&self) -> usize {
        let held = self
            .before
            .seen()
            .len()
            .min(self.options.entries.saturating_mul(2));
        self.listed.saturating_mul(2).max(held)
    }
}

impl fmt::Debug for Poll {
    /// How far it read, and not its address, which may carry the feed's
    /// credential, or the ids its cursor has seen.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Poll")
            .field("most", &self.most)
            .field("pages", &self.read.pages())
            .field("found", &self.found.len())
            .finish_non_exhaustive()
    }
}

/// What tells `entry` apart from the feed's others, from one read of the
/// feed to the next: its identifier, or else its link as the feed writes
/// it, which is the same text from one read to the next wherever the page
/// it is on was fetched from.
fn identity(entry: &Entry) -> Option<&str> {
    entry.id().or_else(|| entry.written_link())
}

impl Flow for Poll {
    type Output = Found;
    type Error = PollError;

    fn start(&mut self) -> Request {
        self.read = ReadBack::new(self.before.clone(), self.most);
        self.page = self.address.clone();
        self.listed = 0;
        self.found.clear();
        self.head = None;
        self.date = None;
        self.unreadable = 0;
        self.read.asked(self.asking(self.address.clone()))
    }

    /// # Errors
    ///
    /// [`PollError::Refused`] where the server answers a page with no
    /// success, and [`PollError::Unread`] where a page is no feed read
    /// within the options, or is longer than they let one be.
    fn answer(&mut self, response: Response) -> Result<Step<Found>, PollError> {
        let first = self.read.pages() == 0;
        if first {
            self.date = response.date();
        }
        if self.read.unchanged(&response) {
            self.read.page(&response, &[]);
            return Ok(self.done());
        }
        if !response.succeeded() {
            return Err(PollError::Refused(response.status));
        }
        let Some(body) = &response.body else {
            // The limit that held: the client's where it read less than the
            // request asked, as an egress policy does, and the options'
            // where it read more.
            let most = response.most.min(self.options.limits.most_bytes());
            return Err(PollError::Unread(Error::new(
                Kind::TooLarge { limit: most },
                "",
                0,
            )));
        };
        let options = self.options.clone().address(self.page.clone());
        let feed = read(body, &options).map_err(PollError::Unread)?;
        if first {
            self.head = Some(feed.head());
        }
        self.unreadable = self.unreadable.saturating_add(feed.unreadable());
        let next = feed.next().map(ToOwned::to_owned);
        let stamps: Vec<Stamped> = feed
            .entries()
            .iter()
            .filter_map(identity)
            .map(|id| Stamped::new(id, None))
            .collect();
        self.listed = self.listed.saturating_add(stamps.len());
        let onward = self.read.page(&response, &stamps);
        for entry in feed.into_entries() {
            let fresh = match identity(&entry) {
                // An entry written on two pages, as it moved while they were
                // read, is found once.
                Some(id) => self.read.fresh(&Stamped::new(id, None)),
                None => true,
            };
            if fresh {
                self.found.push(entry);
            }
        }
        if !onward {
            return Ok(self.done());
        }
        match self.read.onward(self.after(next.as_deref())) {
            Some(next) => {
                self.page.clone_from(&next);
                Ok(Step::Send(self.asking(next)))
            }
            None => Ok(self.done()),
        }
    }
}

#[cfg(test)]
mod tests;
