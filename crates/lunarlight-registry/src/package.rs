//! One package on a registry, and the flow that reads its versions.

use std::mem;

use jiff::Timestamp;
use lunarlight_http::{Credential, Flow, Request, Response, Step, Validators, media, status};

use crate::answer::checked;
use crate::api::Api;
use crate::conditional::{Conditional, Held};
use crate::error::{Error, Kind};
use crate::hub::TagOrder;
use crate::registry::Registry;
use crate::release::{Answered, Page, Read, Release, Releases, holds_more};
use crate::{crates_io, hub, npm, packagist, pypi};

/// One package on a registry, named as the registry names it.
#[derive(Debug, Clone)]
pub struct Package {
    api: Api,
    name: String,
}

impl Package {
    pub(crate) const fn new(api: Api, name: String) -> Self {
        Self { api, name }
    }

    /// The registry.
    #[must_use]
    pub const fn registry(&self) -> Registry {
        self.api.registry()
    }

    /// The API it is asked of.
    #[must_use]
    pub const fn api(&self) -> &Api {
        &self.api
    }

    /// The package's name, as the registry names it: an official Docker
    /// image's with `library/` before it.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The page the registry's own site shows `version` of the package on,
    /// where the API is the registry's public one: a mirror's packages are
    /// shown nowhere this knows of.
    #[must_use]
    pub fn page(&self, version: &str) -> Option<String> {
        if !self.api.is_public() {
            return None;
        }
        let name = &self.name;
        Some(match self.registry() {
            Registry::Npm => npm::page(name, version),
            Registry::CratesIo => crates_io::page(name, version),
            Registry::Packagist => packagist::page(name, version),
            Registry::PyPi => pypi::page(name, version),
            Registry::DockerHub => hub::page(name, version),
        })
    }

    /// The flow that reads the package's newest versions: every version npm,
    /// Packagist and a Python index list, which each answers at once, and
    /// the first page of crates.io's versions, the most recently published
    /// first, or of Docker Hub's tags, the most recently updated first or as
    /// [`tags_by`](Versions::tags_by) says, or the pages back to a moment where
    /// [`since`](Versions::since) names one.
    #[must_use]
    pub fn versions(&self) -> Versions {
        Versions::new(self.clone(), false)
    }

    /// The flow that reads the package's development versions, its
    /// branches, as `dev-main` and `2.x-dev`, which Composer 2 serves apart
    /// from its tagged versions.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on any registry but Packagist.
    pub fn dev_versions(&self) -> Result<Versions, Error> {
        if self.registry() != Registry::Packagist {
            return Err(Error::new(Kind::Unsupported));
        }
        Ok(Versions::new(self.clone(), true))
    }
}

/// Where a reading of the versions stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// Docker Hub's token asked for in exchange for the account's.
    Exchange,
    /// The first request sent.
    First,
    /// A page after the first asked for.
    Next,
}

/// The flow of [`Package::versions`] and [`Package::dev_versions`]: the
/// versions, as [`Releases`], or that the registry has no such package.
///
/// Where the API holds a Docker Hub account, its token is first exchanged
/// for one of Docker Hub's own, which every request then carries. Its
/// `Debug` shows neither.
#[derive(Debug, Clone)]
pub struct Versions {
    package: Package,
    dev: bool,
    since: Option<Timestamp>,
    order: TagOrder,
    asked_with: Validators,
    stage: Stage,
    exchanged: Option<Credential>,
    found: Vec<Release>,
    /// How many versions the pages read list, those left out among them.
    listed: usize,
    /// How many the registry lists in all, as its first page says.
    counted: Option<u64>,
    pages: usize,
    read: Read,
}

impl Versions {
    fn new(package: Package, dev: bool) -> Self {
        Self {
            package,
            dev,
            since: None,
            order: TagOrder::LastUpdated,
            asked_with: Validators::none(),
            stage: Stage::First,
            exchanged: None,
            found: Vec::new(),
            listed: 0,
            counted: None,
            pages: 0,
            read: Read::default(),
        }
    }

    /// The same flow, reading the versions back to `at`, where the registry
    /// lists them page by page, the most recent first: from the first page
    /// on, until one reaches `at` by the time the listing is ordered by, the
    /// listing ends, or [`Limits::most_pages`](crate::Limits::most_pages)
    /// pages are read. Without it, the first page is read alone.
    /// [`Releases::reached`] says whether every version published since
    /// `at` was read, and [`Releases::elsewhere`] where a next page outside
    /// the API ended the reading before that.
    #[must_use]
    pub const fn since(mut self, at: Timestamp) -> Self {
        self.since = Some(at);
        self
    }

    /// The same flow, asking Docker Hub for the tags in `order`, the most
    /// recently updated first where nothing says. It changes nothing on
    /// another registry.
    ///
    /// Tags ordered by name have no moment to be read back to: with
    /// [`since`](Self::since) their pages are read until the listing ends
    /// or as many are read as the limits say,
    /// [`Releases::reached`] is never so, and [`Releases::whole`] says
    /// whether they were all read.
    #[must_use]
    pub const fn tags_by(mut self, order: TagOrder) -> Self {
        self.order = order;
        self
    }

    /// This flow, asking the registry for the versions only where they
    /// changed since `etag` and `last_modified`, each where an earlier
    /// reading's [`Releases`] gave it; it finds
    /// [`Revisited::Unchanged`](crate::Revisited::Unchanged) where they did
    /// not. Say first what else the flow asks.
    #[must_use]
    pub fn conditional(
        mut self,
        etag: Option<&str>,
        last_modified: Option<&str>,
    ) -> Conditional<Self> {
        self.asked_with = Validators::given(etag, last_modified);
        Conditional::new(self)
    }

    /// What a request accepts: a Python index's JSON or HTML, and JSON
    /// elsewhere.
    fn accepted(&self) -> &'static str {
        match self.package.registry() {
            Registry::PyPi => pypi::ACCEPTED,
            _ => media::JSON,
        }
    }

    /// A request for `url`, carrying what the API carries.
    fn get(&self, url: &str) -> Request {
        self.package
            .api
            .get(url, self.accepted(), self.exchanged.as_ref())
    }

    /// The URL of the first page of the versions.
    fn first_url(&self) -> String {
        let name = &self.package.name;
        let page = self.package.api.read_within().most_page();
        let path = match self.package.registry() {
            Registry::Npm => npm::path(name),
            Registry::CratesIo => crates_io::path(name, page),
            Registry::Packagist => packagist::path(name, self.dev),
            Registry::PyPi => pypi::path(name),
            Registry::DockerHub => hub::path(name, page, self.order),
        };
        format!("{}{path}", self.package.api.base())
    }

    /// The first request for the versions, asked with the validators.
    fn first(&self) -> Request {
        self.asked_with.asked(self.get(&self.first_url()))
    }

    /// The versions one page holds, how far back it reaches, and the URL of
    /// the page after it where the registry names one.
    fn page(&self, response: &Response) -> Result<Page, Error> {
        let body = checked(response)?;
        let name = &self.package.name;
        Ok(match self.package.registry() {
            Registry::Npm => Page::whole(npm::found(body)?),
            Registry::Packagist => Page::whole(packagist::found(name, body)?),
            Registry::PyPi => Page::whole(pypi::found(name, response, body)?),
            Registry::DockerHub => hub::found(body, self.order)?,
            Registry::CratesIo => {
                let page = crates_io::found(body)?;
                let next = page.next.map(|query| {
                    let path = crates_io::versions_path(name);
                    format!("{}{path}{query}", self.package.api.base())
                });
                Page { next, ..page }
            }
        })
    }

    /// What follows `response`, an answer with versions.
    fn read(&mut self, response: &Response) -> Result<Step<Answered<Releases>>, Error> {
        let Page {
            found,
            listed,
            counted,
            oldest,
            next,
        } = self.page(response)?;
        self.pages = self.pages.saturating_add(1);
        self.read.reached |= self
            .since
            .zip(oldest)
            .is_some_and(|(since, oldest)| oldest <= since);
        self.found.extend(found);
        self.listed = self.listed.saturating_add(listed);
        self.counted = self.counted.or(counted);
        if self.found.len() > self.package.api.read_within().most_versions() {
            return Err(Error::new(Kind::TooMany));
        }
        let Some(next) = next else {
            self.read.whole = !holds_more(self.counted, self.listed);
            return Ok(self.done());
        };
        let back = self.since.is_some()
            && !self.read.reached
            && self.pages < self.package.api.read_within().most_pages();
        if !back {
            return Ok(self.done());
        }
        let first = self.first_url();
        match self.package.api.following(next, &first, self.pages) {
            Ok(url) => {
                self.stage = Stage::Next;
                Ok(Step::Send(self.get(&url)))
            }
            Err(elsewhere) => {
                self.read.elsewhere = Some(elsewhere);
                Ok(self.done())
            }
        }
    }

    /// The versions found, the flow done.
    fn done(&mut self) -> Step<Answered<Releases>> {
        let found = mem::take(&mut self.found);
        Step::Done(Answered::Found(Releases::new(
            found,
            mem::take(&mut self.read),
        )))
    }
}

impl Held for Versions {
    fn unchanged(&self, response: &Response) -> bool {
        self.stage == Stage::First && self.asked_with.unchanged(response)
    }
}

impl Flow for Versions {
    type Output = Answered<Releases>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.exchanged = None;
        self.found.clear();
        self.listed = 0;
        self.counted = None;
        self.pages = 0;
        self.read = Read::default();
        if let Some(exchange) = self.package.api.exchange() {
            self.stage = Stage::Exchange;
            return exchange;
        }
        self.stage = Stage::First;
        self.first()
    }

    /// # Errors
    ///
    /// Where the registry refuses, as [`Kind`] tells, answers a body that
    /// is too long or not its versions, or lists more versions than are
    /// read; and where Docker Hub refuses the account's token or answers no
    /// token of its own.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        match self.stage {
            Stage::Exchange => {
                self.exchanged = Some(self.package.api.exchanged(&response)?);
                self.stage = Stage::First;
                Ok(Step::Send(self.first()))
            }
            Stage::First if response.status == status::NOT_FOUND => {
                Ok(Step::Done(Answered::Missing))
            }
            Stage::First => {
                self.read.validators = Validators::of(&response);
                self.read(&response)
            }
            Stage::Next => self.read(&response),
        }
    }
}

#[cfg(test)]
mod tests;
