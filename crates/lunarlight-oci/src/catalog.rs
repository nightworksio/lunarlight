//! The registry's catalog: every repository it names, page by page.

use std::fmt;

use lunarlight_http::{Flow, Request, Response, Step};
use serde::Deserialize;

use crate::error::{Error, Kind};
use crate::listing::{Listed, Paging};
use crate::reference::repository_written;
use crate::registry::Registry;
use crate::session::Session;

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
        let limits = self.read_within();
        let start = format!("{}/v2/_catalog?n={}", self.base(), limits.most_page());
        let paging = Paging::new(&session, start, limits.most_repositories());
        Catalog { session, paging }
    }
}

/// The flow of [`Registry::catalog`]: every repository, in the order the
/// registry lists them.
pub struct Catalog {
    session: Session,
    paging: Paging<String>,
}

impl fmt::Debug for Catalog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Catalog")
            .field("session", &self.session)
            .field("paging", &self.paging)
            .finish()
    }
}

/// One page of the catalog, as it is written.
#[derive(Deserialize)]
struct Page {
    repositories: Option<Vec<String>>,
}

/// A repository the catalog names.
impl Listed for String {
    fn page(body: &[u8]) -> Result<Vec<Self>, Error> {
        let page: Page =
            lunarlight_json::strict::from_slice(body).map_err(|_| Error::new(Kind::Malformed))?;
        let repositories = page.repositories.unwrap_or_default();
        if !repositories.iter().all(|name| repository_written(name)) {
            return Err(Error::new(Kind::BadRepository));
        }
        Ok(repositories)
    }

    fn name(&self) -> String {
        self.clone()
    }
}

impl Flow for Catalog {
    type Output = Option<Vec<String>>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.paging.start()
    }

    /// # Errors
    ///
    /// Where the registry answers a status that is no listing, a page that
    /// is too long or not a catalog, a repository that is not written as
    /// one or one it listed before, more repositories than are read, or a
    /// next page at another origin.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        self.paging.answer(&mut self.session, response)
    }
}

#[cfg(test)]
mod tests;
