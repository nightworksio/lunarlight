//! A listing a registry answers page by page: the tags of a repository and
//! the repositories of its catalog, which the distribution specification
//! pages the same way and which are read the same way here, and the
//! referrers of a manifest, which it pages by `Link` alone.

use std::collections::BTreeSet;
use std::fmt;

use jiff::Timestamp;
use lunarlight_http::{Method, NextPageError, Request, Response, Step, encode_segment, status};
use lunarlight_secret::SecretText;

use crate::error::{Error, Kind};
use crate::flow::{Asking, led_to};
use crate::read::read_body;
use crate::reference::MOST_NAME;
use crate::registry::{PageBy, Registry};
use crate::session::{Answer, Session};

/// The most pages with no entry a listing follows to the next: a registry
/// that filters a listing may answer a few before one that holds an entry,
/// and one that answers no other has no end.
const MOST_EMPTY_PAGES: usize = 100;

/// The most names of entries passed over that a listing keeps, the first
/// ones: enough to say what is wrong with the registry, and few enough to
/// be shown. The others are counted.
pub const MOST_PASSED_OVER: usize = 100;

/// A listing as the registry answered it: its entries, in its order, the
/// `Date` its first page was answered with, and whether it lists more than
/// was read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listing<T> {
    entries: Vec<T>,
    date: Option<Timestamp>,
    more: bool,
    passed_over: PassedOver,
}

impl<T> Listing<T> {
    /// Its entries, in the order the registry lists them.
    #[must_use]
    pub fn entries(&self) -> &[T] {
        &self.entries
    }

    /// Its entries, owned.
    #[must_use]
    pub fn into_entries(self) -> Vec<T> {
        self.entries
    }

    /// The `Date` the registry answered its first page with, where it gave
    /// one that can be read: when the listing was as it reads, by the
    /// registry's own clock.
    #[must_use]
    pub const fn date(&self) -> Option<Timestamp> {
        self.date
    }

    /// Whether the registry lists more than was read: where its first page
    /// alone was read, and the registry says another follows it, as it
    /// would be paged; or where a listing paged by
    /// [`PageBy::Last`] ends at a page with no entry, which leaves nothing
    /// to ask after, and that page's `Link` names a next page or cannot be
    /// read. Any other listing read whole lists nothing more.
    #[must_use]
    pub const fn more(&self) -> bool {
        self.more
    }

    /// The entries the registry lists that are not among
    /// [`entries`](Self::entries), as none can be asked for by its name.
    /// Only a catalog passes over one; a listing of tags refuses a tag that
    /// is not one.
    #[must_use]
    pub const fn passed_over(&self) -> &PassedOver {
        &self.passed_over
    }

    /// The same listing, of what `read` makes of each entry, each it hands
    /// back the name of passed over.
    pub(crate) fn sorted<U>(self, read: impl Fn(T) -> Result<U, String>) -> Listing<U> {
        let mut entries = Vec::new();
        let mut passed_over = PassedOver::default();
        for entry in self.entries {
            match read(entry) {
                Ok(entry) => entries.push(entry),
                Err(name) => passed_over.add(&name),
            }
        }
        Listing {
            entries,
            date: self.date,
            more: self.more,
            passed_over,
        }
    }
}

/// What a listing passed over: the names the registry gave that are not
/// written as one is, so a caller can say which it left out.
///
/// A name is the registry's own word, whatever it holds: a control
/// character, or a text in any script. Escape it where it is shown, as its
/// `Debug` does.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PassedOver {
    names: Vec<String>,
    count: usize,
}

impl PassedOver {
    /// The first [`MOST_PASSED_OVER`] of the names, in the order the
    /// registry lists them. One longer than [`MOST_NAME`] bytes is cut to
    /// them at the edge of a character, and ends in `…`.
    #[must_use]
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// How many entries were passed over, those whose names are not kept
    /// among them.
    #[must_use]
    pub const fn count(&self) -> usize {
        self.count
    }

    /// `name` counted, and kept where there is room.
    fn add(&mut self, name: &str) {
        self.count = self.count.saturating_add(1);
        if self.names.len() < MOST_PASSED_OVER {
            self.names.push(shortened(name));
        }
    }
}

/// `name`, cut to its first [`MOST_NAME`] bytes at the edge of a character
/// where it is longer, with a `…` that says so.
fn shortened(name: &str) -> String {
    if name.len() <= MOST_NAME {
        return name.to_owned();
    }
    let edge = name.floor_char_boundary(MOST_NAME);
    format!("{}…", name.get(..edge).unwrap_or_default())
}

/// What a listing names: how one page of it is read, and the name each
/// entry is listed by, which tells an entry listed twice and which the page
/// after it is asked for by.
pub(crate) trait Listed: Sized {
    /// The entries a page's `body` names, each checked to be one, as
    /// `registry` reads them.
    fn page(body: &[u8], registry: &Registry) -> Result<Vec<Self>, Error>;

    /// The name it is listed by.
    fn name(&self) -> String;
}

/// A listing, page by page: by each page's `Link` to the next where it
/// gives one, and else by the last entry of a full page, as the
/// distribution specification pages, or by the last entry alone where the
/// registry is paged by [`PageBy::Last`]. It finds nothing where the first
/// page is not found.
///
/// A page with no entry ends it only where it leads nowhere: the
/// specification lets a page hold fewer entries than were asked for, none
/// among them, where its `Link` names the next.
pub(crate) struct Paging<T> {
    asking: Asking,
    /// The URL of the first page, `…?n=<page>`, which the page after an
    /// entry adds `&last=<name>` to, where the listing is paged by its
    /// last entry.
    start: Option<String>,
    /// How many entries a page is asked for, which a full page holds.
    page: usize,
    /// What a page is asked for as.
    accept: &'static str,
    /// The URL of the page it is at, which a `Link` is read against.
    url: String,
    first: bool,
    /// Whether the first page alone is read.
    alone: bool,
    /// The most entries read in all.
    most: usize,
    /// How many pages with no entry were followed to the next.
    empty: usize,
    found: Vec<T>,
    seen: BTreeSet<String>,
    date: Option<Timestamp>,
}

impl<T: fmt::Debug> fmt::Debug for Paging<T> {
    /// All but the URL of the page it is at, which is the one a page's
    /// `Link` led to once there is one, and a registry signs the URLs it
    /// hands out.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Paging")
            .field("asking", &self.asking)
            .field("first", &self.first)
            .field("alone", &self.alone)
            .field("found", &self.found)
            .field("seen", &self.seen)
            .finish_non_exhaustive()
    }
}

impl<T: Listed> Paging<T> {
    /// The listing at `at`, asked for `page` entries a page, which reads
    /// `most` entries in all.
    pub(crate) fn new(session: &Session, at: &str, page: usize, most: usize) -> Self {
        let page = page.max(1);
        let start = format!("{at}?n={page}");
        Self::paged(
            session,
            start.clone(),
            Some(start),
            page,
            most,
            lunarlight_http::media::JSON,
        )
    }

    /// The listing whose first page is at `start`, asked for as `accept`,
    /// which reads `most` entries in all and pages only where a page's
    /// `Link` leads: one whose pages hold no `n` to be full by.
    pub(crate) fn linked(
        session: &Session,
        start: String,
        most: usize,
        accept: &'static str,
    ) -> Self {
        Self::paged(session, start, None, usize::MAX, most, accept)
    }

    fn paged(
        session: &Session,
        url: String,
        start: Option<String>,
        page: usize,
        most: usize,
        accept: &'static str,
    ) -> Self {
        let asking = Asking::new(
            session,
            page_request(session, SecretText::plain(url.clone()), accept),
        );
        Self {
            asking,
            url,
            start,
            page,
            accept,
            first: true,
            alone: false,
            most,
            empty: 0,
            found: Vec::new(),
            seen: BTreeSet::new(),
            date: None,
        }
    }

    /// The same listing, of which the first page alone is read.
    pub(crate) const fn alone(mut self) -> Self {
        self.alone = true;
        self
    }

    /// The request to send first.
    pub(crate) fn start(&self) -> Request {
        self.asking.first()
    }

    /// The listing as it was found, which lists `more` where a page
    /// follows the last one read.
    fn done(&mut self, more: bool) -> Step<Option<Listing<T>>> {
        Step::Done(Some(Listing {
            entries: std::mem::take(&mut self.found),
            date: self.date,
            more,
            passed_over: PassedOver::default(),
        }))
    }

    /// The next request, or every entry once the last page is read.
    ///
    /// # Errors
    ///
    /// Where the registry answers a status that is no listing, a page that
    /// is too long or cannot be read, an entry that is not one or one it
    /// listed before, more entries than are read, more pages with none than
    /// are followed, or a next page at another origin.
    pub(crate) fn answer(
        &mut self,
        session: &mut Session,
        response: Response,
    ) -> Result<Step<Option<Listing<T>>>, Error> {
        let response = match self.asking.answer(session, response)? {
            Answer::Send(request) => return Ok(Step::Send(request)),
            Answer::Final(response) => response,
        };
        if self.first {
            if response.status == status::NOT_FOUND {
                return Ok(Step::Done(None));
            }
            self.date = response.date();
        }
        self.first = false;
        let listed = T::page(read_body(&response)?, session.registry())?;
        let full = listed.len() >= self.page;
        let last = listed.last().map(Listed::name);
        for entry in listed {
            if !self.seen.insert(entry.name()) {
                return Err(Error::new(Kind::Repeated));
            }
            self.found.push(entry);
        }
        if self.found.len() > self.most {
            return Err(Error::new(Kind::TooMany));
        }
        let by_last = |start: &str, last: &str| {
            SecretText::plain(format!("{start}&last={}", encode_segment(last)))
        };
        let next = match (&self.start, session.registry().paged_by(), &last) {
            (Some(start), PageBy::Last, Some(last)) => {
                (full || says_more(&self.url, &response)).then(|| by_last(start, last))
            }
            // Nothing to ask after: what the page says of more is said on.
            (Some(_), PageBy::Last, None) => {
                let more = says_more(&self.url, &response);
                return Ok(self.done(more));
            }
            (start, _, last) => match (linked(&self.url, &response)?, start, last) {
                (Some(next), ..) => Some(next),
                (None, Some(start), Some(last)) if full => Some(by_last(start, last)),
                (None, ..) => None,
            },
        };
        // A page with no entry that leads to itself would be answered the
        // same again, so nothing follows it.
        let next = next.filter(|next| last.is_some() || next.expose().as_str() != self.url);
        let Some(next) = next else {
            return Ok(self.done(false));
        };
        if self.alone {
            return Ok(self.done(true));
        }
        if last.is_none() {
            self.empty = self.empty.saturating_add(1);
            if self.empty > MOST_EMPTY_PAGES {
                return Err(Error::new(Kind::TooMany));
            }
        }
        self.url = next.expose().to_string();
        self.asking = Asking::new(session, page_request(session, next, self.accept));
        Ok(Step::Send(self.asking.first()))
    }
}

/// A request for one page of a listing at `url`, asked for as `accept`,
/// and read within the registry's limits of a page.
fn page_request(session: &Session, url: SecretText, accept: &str) -> Request {
    let most = session.registry().read_within().most_page_bytes();
    session
        .request(Method::Get, url)
        .accepting(accept)
        .at_most(most)
}

/// The next page `response`'s `Link` names, resolved against `url`, the page
/// it answered, as [`Response::next_page`] resolves it, where it names one
/// at the page's origin: the first page is at the registry's, and so is
/// every page after it. Its secret is named as every URL a registry led to
/// is.
///
/// # Errors
///
/// [`Kind::BadLink`] where its links are not written as RFC 8288 says, and
/// [`Kind::Elsewhere`] where the next page is at another origin.
fn linked(url: &str, response: &Response) -> Result<Option<SecretText>, Error> {
    let next = response.next_page(url).map_err(|refused| match refused {
        NextPageError::Elsewhere(origin) => Error::at(Kind::Elsewhere, origin),
        _ => Error::new(Kind::BadLink),
    })?;
    Ok(next.map(|next| led_to(&next.expose())))
}

/// Whether `response`'s `Link` may name a next page, wherever it is: what a
/// listing paged by its last entry alone reads of it.
///
/// The distribution specification lets a page hold fewer entries than were
/// asked for only where there are no more, or where it carries a `Link`.
/// So a short page with a `Link` that cannot be read may be followed by
/// more, and to end there would leave them out unsaid. The page after its
/// last entry is asked for by `last`, which needs nothing of the `Link`: a
/// listing that has ended answers it with no entry, and one that has not
/// goes on.
fn says_more(url: &str, response: &Response) -> bool {
    !matches!(response.next_page(url), Ok(None))
}

#[cfg(test)]
mod tests;
