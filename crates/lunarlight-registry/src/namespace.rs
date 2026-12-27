//! A namespace of a registry's packages, listed: an npm scope, a Packagist
//! vendor, a crates.io owner or a Docker Hub namespace.

use std::collections::BTreeSet;
use std::mem;

use lunarlight_http::{
    Credential, Flow, Request, Response, Step, Validators, encode_segment, media, status,
};

use crate::answer::checked;
use crate::api::Api;
use crate::conditional::{Conditional, Held};
use crate::elsewhere::Elsewhere;
use crate::error::{Error, Kind};
use crate::hub::Listing;
use crate::name::{self, Namespace as Named};
use crate::packagist::VendorListing;
use crate::registry::Registry;
use crate::release::{Answered, holds_more};
use crate::{crates_io, hub, npm};

/// One package a namespace's listing names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    name: String,
    private: Option<bool>,
}

impl Listed {
    /// The package's name, as the registry names it, which
    /// [`Api::package`] takes.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Whether only those given access may see it, where the listing says:
    /// Docker Hub's does.
    #[must_use]
    pub const fn private(&self) -> Option<bool> {
        self.private
    }
}

/// The packages of a namespace, in the order the registry listed them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packages {
    listed: Vec<Listed>,
    counted: Option<u64>,
    whole: bool,
    elsewhere: Option<Elsewhere>,
    validators: Validators,
}

impl Packages {
    /// Every package listed, each once.
    #[must_use]
    pub fn packages(&self) -> &[Listed] {
        &self.listed
    }

    /// How many packages the registry says the namespace holds, where its
    /// first page says: Docker Hub's and crates.io's do. It is the registry's count, which
    /// may be more than is listed here, and more than the registry lists: a
    /// request without an account is refused every page of Docker Hub's past
    /// the first hundred repositories.
    #[must_use]
    pub const fn counted(&self) -> Option<u64> {
        self.counted
    }

    /// Whether every package the listing names was read: not where the
    /// registry counts more than its pages name. A package it does
    /// not name is gone from the namespace only where this is so.
    #[must_use]
    pub const fn whole(&self) -> bool {
        self.whole
    }

    /// The next page outside the API that ended the listing, where one did:
    /// the packages from there on were not read.
    #[must_use]
    pub const fn elsewhere(&self) -> Option<&Elsewhere> {
        self.elsewhere.as_ref()
    }

    /// The `ETag` the registry answered the listing with, where it lists the
    /// namespace in one answer, which the next listing asks with.
    #[must_use]
    pub fn etag(&self) -> Option<&str> {
        self.validators.etag()
    }

    /// The `Last-Modified` the registry answered the listing with, where it
    /// lists the namespace in one answer.
    #[must_use]
    pub fn last_modified(&self) -> Option<&str> {
        self.validators.last_modified()
    }
}

/// Where a listing stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// Docker Hub's token asked for in exchange for the account's.
    Exchange,
    /// crates.io asked for the id of the owner.
    Owner,
    /// The first page asked for.
    First,
    /// A page after the first asked for.
    Next,
}

/// The flow of [`Api::namespace`]: the namespace's packages, as
/// [`Packages`], or that the registry has no such namespace.
///
/// npm lists the packages an organization owns, and those of its scope are
/// taken, and others too where [`unscoped`](Self::unscoped) says. A
/// crates.io owner is found by its login, and then its crates listed.
/// Docker Hub lists a namespace's repositories, with whether each is
/// private.
///
/// A Packagist vendor is listed by packagist.org, which is sent no
/// credential, where the API is [Packagist's public one](Api::public); by
/// the Composer repository's own `packages.json`, which names its available
/// packages, where it is [at another base](Api::at), as Private
/// Packagist's; and wherever and however the caller says instead, through
/// [`Api::vendors_listed_at`].
///
/// A listing that names a package of another vendor or namespace, or a
/// name that is no package's, is refused: it is not a listing of what was
/// asked. [`Error::named`] says which it named.
#[derive(Debug, Clone)]
pub struct Namespace {
    api: Api,
    named: Named,
    unscoped: bool,
    alone: bool,
    asked_with: Validators,
    stage: Stage,
    exchanged: Option<Credential>,
    /// The URL the listing began at, which the number of a Docker Hub page
    /// is added to.
    first: String,
    /// How many pages were read.
    pages: usize,
    counted: Option<u64>,
    /// How many names the pages read list.
    names: usize,
    found: Vec<Listed>,
    answered_with: Validators,
}

impl Namespace {
    pub(crate) const fn new(api: Api, named: Named) -> Self {
        Self {
            api,
            named,
            unscoped: false,
            alone: false,
            asked_with: Validators::none(),
            stage: Stage::First,
            exchanged: None,
            first: String::new(),
            pages: 0,
            counted: None,
            names: 0,
            found: Vec::new(),
            answered_with: Validators::none(),
        }
    }

    /// The same flow, taking also the packages an npm organization owns
    /// outside its scope. It changes nothing on another registry, whose
    /// namespace is all its listing names.
    #[must_use]
    pub const fn unscoped(mut self) -> Self {
        self.unscoped = true;
        self
    }

    /// The same flow, reading the first page of the listing alone, which
    /// holds as many packages as
    /// [`Limits::most_page`](crate::Limits::most_page) says at most. It
    /// finds how many the namespace [holds](Packages::counted) where the
    /// registry lists no further page to who asks, and
    /// [`Packages::whole`] says whether that page is all of it.
    #[must_use]
    pub const fn first_page(mut self) -> Self {
        self.alone = true;
        self
    }

    /// This flow, asking the registry for the listing only where it changed
    /// since `etag` and `last_modified`, where it lists the namespace in one
    /// answer, as npm and Packagist do; it finds
    /// [`Revisited::Unchanged`](crate::Revisited::Unchanged) where it did
    /// not. A listing of pages is asked for whole. Say first what else the
    /// flow asks.
    #[must_use]
    pub fn conditional(
        mut self,
        etag: Option<&str>,
        last_modified: Option<&str>,
    ) -> Conditional<Self> {
        if matches!(self.api.registry(), Registry::Npm | Registry::Packagist) {
            self.asked_with = Validators::given(etag, last_modified);
        }
        Conditional::new(self)
    }

    /// A request for `url`, carrying what the API carries.
    fn get(&self, url: &str) -> Request {
        self.api.get(url, media::JSON, self.exchanged.as_ref())
    }

    /// The request that starts the listing, once any token is exchanged.
    fn begin(&mut self) -> Request {
        let base = self.api.base();
        let (url, stage) = match &self.named {
            Named::User(login) => (
                format!("{base}/users/{}", encode_segment(login)),
                Stage::Owner,
            ),
            Named::Team(team) => (
                format!("{base}/teams/{}", encode_segment(team)),
                Stage::Owner,
            ),
            Named::Scope(scope) => (format!("{base}{}", npm::org_path(scope)), Stage::First),
            Named::Vendor(vendor) => {
                let (listing, at) = self.api.vendors();
                (format!("{at}{}", listing.path(vendor)), Stage::First)
            }
            Named::Hub(namespace) => {
                let page = self.api.read_within().most_page();
                (
                    format!("{base}{}", hub::repositories_path(namespace, page)),
                    Stage::First,
                )
            }
        };
        self.stage = stage;
        let request = self.get(&url);
        self.first = url;
        self.asked_with.asked(request)
    }

    /// Whether `name`, which the listing names, is taken: of the namespace,
    /// or on npm outside its scope where that is asked. Where the registry
    /// lists only the namespace, a name outside it is refused.
    fn takes(&self, name: &str) -> Result<bool, Error> {
        let held = self.named.holds(name);
        match &self.named {
            Named::Scope(_) => Ok(held || (self.unscoped && !name.starts_with('@'))),
            Named::Vendor(_) if self.api.vendors().0 == VendorListing::Repository => Ok(held),
            _ if held => Ok(true),
            _ => Err(Error::outside(name)),
        }
    }

    /// The packages one page names, and the URL of the page after it where
    /// the registry names one.
    fn page(&self, body: &[u8]) -> Result<Listing, Error> {
        let plain = |names: Vec<String>| Listing {
            named: names.into_iter().map(|name| (name, None)).collect(),
            ..Listing::default()
        };
        Ok(match &self.named {
            Named::Scope(_) => plain(npm::org_packages(body)?),
            Named::Vendor(_) => plain(self.api.vendors().0.packages(body)?),
            Named::User(_) | Named::Team(_) => {
                let page = crates_io::crates(body)?;
                let next = page
                    .next
                    .map(|query| format!("{}/crates{query}", self.api.base()));
                Listing { next, ..page }
            }
            Named::Hub(_) => hub::repositories(body)?,
        })
    }

    /// What follows `response`, a page of the listing.
    fn read(&mut self, response: &Response) -> Result<Step<Answered<Packages>>, Error> {
        let page = self.page(checked(response)?)?;
        self.pages = self.pages.saturating_add(1);
        self.counted = self.counted.or(page.counted);
        self.names = self.names.saturating_add(page.named.len());
        let next = page.next.filter(|_| !page.named.is_empty());
        for (name, private) in page.named {
            if !self.takes(&name)? {
                continue;
            }
            if name::package(self.api.registry(), &name).as_deref() != Ok(name.as_str()) {
                return Err(Error::outside(&name));
            }
            self.found.push(Listed { name, private });
        }
        if self.found.len() > self.api.read_within().most_listed() {
            return Err(Error::new(Kind::TooMany));
        }
        let Some(next) = next else {
            let whole = !holds_more(self.counted, self.names);
            return Ok(self.done(whole, None));
        };
        if self.alone {
            return Ok(self.done(false, None));
        }
        match self.api.following(next, &self.first, self.pages) {
            Ok(url) => {
                self.stage = Stage::Next;
                Ok(Step::Send(self.get(&url)))
            }
            Err(elsewhere) => Ok(self.done(false, Some(elsewhere))),
        }
    }

    /// The packages found, each once, the flow done: `whole` at the
    /// listing's end, and else before its next page, which may be
    /// `elsewhere`.
    fn done(&mut self, whole: bool, elsewhere: Option<Elsewhere>) -> Step<Answered<Packages>> {
        let mut seen = BTreeSet::new();
        let mut packages = mem::take(&mut self.found);
        packages.retain(|listed| seen.insert(listed.name.to_ascii_lowercase()));
        Step::Done(Answered::Found(Packages {
            listed: packages,
            counted: self.counted,
            whole,
            elsewhere,
            validators: mem::take(&mut self.answered_with),
        }))
    }
}

impl Held for Namespace {
    /// A registry whose listing is asked with validators answers it at once.
    fn unchanged(&self, response: &Response) -> bool {
        self.asked_with.unchanged(response)
    }
}

impl Flow for Namespace {
    type Output = Answered<Packages>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.exchanged = None;
        self.pages = 0;
        self.counted = None;
        self.names = 0;
        self.found.clear();
        self.answered_with = Validators::none();
        match self.api.exchange() {
            Some(exchange) => {
                self.stage = Stage::Exchange;
                exchange
            }
            None => self.begin(),
        }
    }

    /// # Errors
    ///
    /// Where the registry refuses, as [`Kind`] tells, answers a body that
    /// is too long or no listing, names a package outside the namespace or
    /// more than are read; and where Docker Hub refuses the account's token
    /// or answers no token of its own.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        match self.stage {
            Stage::Exchange => {
                self.exchanged = Some(self.api.exchanged(&response)?);
                Ok(Step::Send(self.begin()))
            }
            Stage::Owner | Stage::First if response.status == status::NOT_FOUND => {
                Ok(Step::Done(Answered::Missing))
            }
            Stage::Owner => {
                let id = crates_io::owner_id(checked(&response)?)?;
                let key = match self.named {
                    Named::Team(_) => "team_id",
                    _ => "user_id",
                };
                let page = self.api.read_within().most_page();
                let url = format!("{}/crates?{key}={id}&per_page={page}", self.api.base());
                self.stage = Stage::First;
                Ok(Step::Send(self.get(&url)))
            }
            Stage::First => {
                self.answered_with = Validators::of(&response);
                self.read(&response)
            }
            Stage::Next => self.read(&response),
        }
    }
}

#[cfg(test)]
mod tests;
