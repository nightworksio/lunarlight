//! The registry's catalog: every repository it names, page by page.

use std::collections::BTreeSet;
use std::fmt;

use lunarlight_http::{Flow, Request, Response, Step, encode_segment, status};
use lunarlight_secret::SecretText;
use serde::Deserialize;

use crate::error::{Error, Kind};
use crate::flow::Asking;
use crate::read::{linked, page, read_body};
use crate::reference::repository_written;
use crate::registry::Registry;
use crate::session::{Answer, Session};

impl Registry {
    /// The flow that lists every repository the registry's catalog names,
    /// page by page: by each page's `Link` to the next where it gives one,
    /// and else by the last repository of a full page, as the distribution
    /// specification pages it. Its token is asked for the scope
    /// `registry:catalog:*`. It finds nothing where the registry serves no
    /// catalog, as many public ones do not.
    #[must_use]
    pub fn catalog(&self) -> Catalog {
        let session = Session::of_catalog(self);
        let url = format!(
            "{}/v2/_catalog?n={}",
            self.base(),
            self.read_within().most_page()
        );
        let asking = Asking::new(&session, page(&session, SecretText::plain(url.clone())));
        Catalog {
            session,
            asking,
            url,
            first: true,
            found: Vec::new(),
            seen: BTreeSet::new(),
        }
    }
}

/// The flow of [`Registry::catalog`]: every repository, in the order the
/// registry lists them.
pub struct Catalog {
    session: Session,
    asking: Asking,
    url: String,
    first: bool,
    found: Vec<String>,
    seen: BTreeSet<String>,
}

impl fmt::Debug for Catalog {
    /// All but the URL of the page it is at, which is the one a page's
    /// `Link` led to once there is one, and a registry signs the URLs it
    /// hands out.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Catalog")
            .field("session", &self.session)
            .field("asking", &self.asking)
            .field("first", &self.first)
            .field("found", &self.found)
            .finish_non_exhaustive()
    }
}

/// One page of the catalog, as it is written.
#[derive(Deserialize)]
struct Listed {
    repositories: Option<Vec<String>>,
}

impl Catalog {
    /// The repositories one page names.
    fn listed(response: &Response) -> Result<Vec<String>, Error> {
        let listed: Listed = lunarlight_json::strict::from_slice(read_body(response)?)
            .map_err(|_| Error::new(Kind::Malformed))?;
        let repositories = listed.repositories.unwrap_or_default();
        if !repositories.iter().all(|name| repository_written(name)) {
            return Err(Error::new(Kind::BadRepository));
        }
        Ok(repositories)
    }
}

impl Flow for Catalog {
    type Output = Option<Vec<String>>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.asking.first()
    }

    /// # Errors
    ///
    /// Where the registry answers a status that is no listing, a page that
    /// is too long or not a catalog, a repository that is not written as
    /// one or one it listed before, more repositories than are read, or a
    /// next page at another origin.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let response = match self.asking.answer(&mut self.session, response)? {
            Answer::Send(request) => return Ok(Step::Send(request)),
            Answer::Final(response) => response,
        };
        if self.first && response.status == status::NOT_FOUND {
            return Ok(Step::Done(None));
        }
        self.first = false;
        let listed = Self::listed(&response)?;
        let limits = self.session.registry().read_within();
        let full = listed.len() >= limits.most_page();
        let last = listed.last().cloned();
        for repository in listed {
            if !self.seen.insert(repository.clone()) {
                return Err(Error::new(Kind::Repeated));
            }
            self.found.push(repository);
        }
        if self.found.len() > limits.most_repositories() {
            return Err(Error::new(Kind::TooMany));
        }
        let Some(last) = last else {
            return Ok(Step::Done(Some(std::mem::take(&mut self.found))));
        };
        let next = match linked(&self.url, self.session.registry(), &response)? {
            Some(next) => next,
            None if full => SecretText::plain(format!(
                "{}/v2/_catalog?n={}&last={}",
                self.session.registry().base(),
                limits.most_page(),
                encode_segment(&last)
            )),
            None => return Ok(Step::Done(Some(std::mem::take(&mut self.found)))),
        };
        self.url = next.expose().to_string();
        self.asking = Asking::new(&self.session, page(&self.session, next));
        Ok(Step::Send(self.asking.first()))
    }
}

#[cfg(test)]
mod tests;
