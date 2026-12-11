//! A listing a registry answers page by page: the tags of a repository and
//! the repositories of its catalog, which the distribution specification
//! pages the same way and which are read the same way here.

use std::collections::BTreeSet;
use std::fmt;

use lunarlight_http::base::{led, origin_of};
use lunarlight_http::{Method, Request, Response, Step, encode_segment, status};
use lunarlight_secret::SecretText;

use crate::error::{Error, Kind};
use crate::flow::{Asking, joined};
use crate::read::read_body;
use crate::registry::{MOST_PAGE_BYTES, Registry};
use crate::session::{Answer, Session};

/// What a listing names: how one page of it is read, and the name each
/// entry is listed by, which tells an entry listed twice and which the page
/// after it is asked for by.
pub(crate) trait Listed: Sized {
    /// The entries a page's `body` names, each checked to be one.
    fn page(body: &[u8]) -> Result<Vec<Self>, Error>;

    /// The name it is listed by.
    fn name(&self) -> String;
}

/// A listing, page by page: by each page's `Link` to the next where it
/// gives one, and else by the last entry of a full page, as the
/// distribution specification pages. It finds nothing where the first page
/// is not found.
pub(crate) struct Paging<T> {
    asking: Asking,
    /// The URL of the first page, `…?n=<page>`, which the page after an
    /// entry adds `&last=<name>` to.
    start: String,
    /// The URL of the page it is at, which a `Link` is read against.
    url: String,
    first: bool,
    /// The most entries read in all.
    most: usize,
    found: Vec<T>,
    seen: BTreeSet<String>,
}

impl<T: fmt::Debug> fmt::Debug for Paging<T> {
    /// All but the URL of the page it is at, which is the one a page's
    /// `Link` led to once there is one, and a registry signs the URLs it
    /// hands out.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Paging")
            .field("asking", &self.asking)
            .field("first", &self.first)
            .field("found", &self.found)
            .field("seen", &self.seen)
            .finish_non_exhaustive()
    }
}

impl<T: Listed> Paging<T> {
    /// The listing whose first page is at `start`, which reads `most`
    /// entries in all.
    pub(crate) fn new(session: &Session, start: String, most: usize) -> Self {
        let asking = Asking::new(session, page(session, SecretText::plain(start.clone())));
        Self {
            asking,
            url: start.clone(),
            start,
            first: true,
            most,
            found: Vec::new(),
            seen: BTreeSet::new(),
        }
    }

    /// The request to send first.
    pub(crate) fn start(&self) -> Request {
        self.asking.first()
    }

    /// The next request, or every entry once the last page is read.
    ///
    /// # Errors
    ///
    /// Where the registry answers a status that is no listing, a page that
    /// is too long or cannot be read, an entry that is not one or one it
    /// listed before, more entries than are read, or a next page at another
    /// origin.
    pub(crate) fn answer(
        &mut self,
        session: &mut Session,
        response: Response,
    ) -> Result<Step<Option<Vec<T>>>, Error> {
        let response = match self.asking.answer(session, response)? {
            Answer::Send(request) => return Ok(Step::Send(request)),
            Answer::Final(response) => response,
        };
        if self.first && response.status == status::NOT_FOUND {
            return Ok(Step::Done(None));
        }
        self.first = false;
        let listed = T::page(read_body(&response)?)?;
        let full = listed.len() >= session.registry().read_within().most_page();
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
        let Some(last) = last else {
            return Ok(Step::Done(Some(std::mem::take(&mut self.found))));
        };
        let next = match linked(&self.url, session.registry(), &response)? {
            Some(next) => next,
            None if full => {
                SecretText::plain(format!("{}&last={}", self.start, encode_segment(&last)))
            }
            None => return Ok(Step::Done(Some(std::mem::take(&mut self.found)))),
        };
        self.url = next.expose().to_string();
        self.asking = Asking::new(session, page(session, next));
        Ok(Step::Send(self.asking.first()))
    }
}

/// A request for one page of a listing at `url`.
fn page(session: &Session, url: SecretText) -> Request {
    session
        .request(Method::Get, url)
        .accepting(lunarlight_http::media::JSON)
        .at_most(MOST_PAGE_BYTES)
}

/// The next page `response`'s `Link` names, read against `url`, the page it
/// answered, where it names one at `registry`'s origin.
///
/// # Errors
///
/// [`Kind::BadLink`] where its links are not written as RFC 8288 says, or
/// the next is no URL, and [`Kind::Elsewhere`] where it is at another
/// origin.
fn linked(
    url: &str,
    registry: &Registry,
    response: &Response,
) -> Result<Option<SecretText>, Error> {
    let links = response.links().map_err(|_| Error::new(Kind::BadLink))?;
    let Some(link) = links.iter().find(|link| link.is("next")) else {
        return Ok(None);
    };
    let next = joined(url, &link.target().expose()).ok_or_else(|| Error::new(Kind::BadLink))?;
    let origin = origin_of(next.as_str());
    if origin.as_deref() != Some(registry.base()) {
        return Err(Error::at(Kind::Elsewhere, origin));
    }
    Ok(Some(led(next.as_str())))
}
