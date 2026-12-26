//! The registry's catalog: every repository it names, page by page.

use std::fmt;

use lunarlight_http::{Flow, Request, Response, Step};
use serde::Deserialize;

use crate::error::Error;
use crate::listing::{Listed, Listing, Paging};
use crate::reference::repository_written;
use crate::registry::Registry;
use crate::session::Session;

impl Registry {
    /// The flow that lists every repository the registry's catalog names,
    /// page by page: by each page's `Link` to the next where it gives one,
    /// and else by the last repository of a full page, as the distribution
    /// specification pages it, or as the registry's [`PageBy`](crate::PageBy)
    /// says. Its token is asked for the scope `registry:catalog:*`. It finds
    /// nothing where the registry serves no catalog, as many public ones do
    /// not.
    ///
    /// A name that is not written as a repository's, as
    /// [`repository_written`] reads one, cannot be asked for, so it is
    /// passed over: one registry holds the repositories of many, and one
    /// name among them is no reason to list none.
    /// [`Listing::passed_over`] says which.
    #[must_use]
    pub fn catalog(&self) -> Catalog {
        let session = Session::of_catalog(self);
        let page = self.read_within().most_page();
        let paging = Self::catalog_paging(&session, page);
        Catalog { session, paging }
    }

    /// The paging of the catalog, `page` repositories a page.
    fn catalog_paging(session: &Session, page: usize) -> Paging<Named> {
        let registry = session.registry();
        let at = format!("{}/v2/_catalog", registry.base());
        Paging::new(
            session,
            &at,
            page,
            registry.read_within().most_repositories(),
        )
    }
}

/// The flow of [`Registry::catalog`]: every repository, in the order the
/// registry lists them, with the `Date` of its first page.
pub struct Catalog {
    session: Session,
    paging: Paging<Named>,
}

impl Catalog {
    /// The same flow, reading the first page of the catalog alone, asked
    /// for `n` repositories, and at least one: what a probe of whether a
    /// registry serves a catalog asks, and no more. Its
    /// [`Listing::more`] says whether the registry lists more.
    #[must_use]
    pub fn first_page(self, n: usize) -> Self {
        let paging = Registry::catalog_paging(&self.session, n).alone();
        Self { paging, ..self }
    }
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

/// A name the catalog lists, whether or not it is written as a
/// repository's. The page after a name is asked for by it, and a name is
/// listed once, whichever it is.
#[derive(Debug)]
struct Named(String);

impl Named {
    /// The repository it names, or the name back where it is not written as
    /// one.
    fn repository(self) -> Result<String, String> {
        if repository_written(&self.0) {
            Ok(self.0)
        } else {
            Err(self.0)
        }
    }
}

impl Listed for Named {
    fn page(body: &[u8], _: &Registry) -> Result<Vec<Self>, Error> {
        let page: Page = crate::read::json(body)?;
        let names = page.repositories.unwrap_or_default();
        Ok(names.into_iter().map(Self).collect())
    }

    fn name(&self) -> String {
        self.0.clone()
    }
}

impl Flow for Catalog {
    type Output = Option<Listing<String>>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.paging.start()
    }

    /// # Errors
    ///
    /// Where the registry answers a status that is no listing, a page that
    /// is too long or not a catalog, a name it listed before, more names
    /// than are read, those passed over among them, or a next page at
    /// another origin.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        Ok(match self.paging.answer(&mut self.session, response)? {
            Step::Send(request) => Step::Send(request),
            Step::Done(found) => Step::Done(found.map(|listing| listing.sorted(Named::repository))),
        })
    }
}

#[cfg(test)]
mod tests;
