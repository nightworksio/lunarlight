//! A listing read a page at a time, by each page's `Link` to the next, up to
//! the bounds it is read within.

use lunarlight_http::base::origin_of;
use lunarlight_http::{
    Base, Flow, Method, NextPageError, Plain, Request, Response, Stamped, Step, status,
};
use lunarlight_secret::SecretText;

use crate::answer::checked;
use crate::api::{Api, Forge};
use crate::error::{Error, Kind};
use crate::repository::Repository;

/// What reads one page: the items it lists that are asked for, and how many
/// it lists in all, which tells a full page from the last.
pub(crate) type ReadPage<T> = fn(Forge, &[u8]) -> Result<(Vec<T>, usize), Error>;

/// What reads one page of what lies below a path, which it is handed: a
/// tree whose entries a forge names from the directory listed, not from
/// the repository's root.
pub(crate) type ReadBelow<T> = fn(Forge, &str, &[u8]) -> Result<Page<T>, Error>;

/// What reads one page of a listing a poll may read back: every item it
/// lists, each as a poll weighs it, and the item itself where it is asked
/// for. A poll weighs those left out too, as GitHub lists pull requests
/// among issues: a page of them alone would otherwise read as one the poll
/// before had not reached.
pub(crate) type ReadStamped<T> = fn(Forge, &[u8]) -> Result<Vec<Weighed<T>>, Error>;

/// One item a page lists, as a poll weighs it, and the item where it is
/// asked for.
pub(crate) type Weighed<T> = (Stamped, Option<T>);

/// One page as a [`ReadBelow`] reads it.
pub(crate) struct Page<T> {
    /// The items it lists that are asked for.
    pub(crate) items: Vec<T>,
    /// How many it lists in all.
    pub(crate) listed: usize,
    /// Where the listing stands after it.
    pub(crate) end: End,
}

/// Where a listing stands after a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum End {
    /// The next page is found as any listing's is.
    Paged,
    /// The page is all the forge lists: GitHub answers a tree whole, in
    /// one page.
    Last,
    /// The forge listed only part of it and lists no more, as GitHub cuts
    /// a tree short past its own limit.
    Cut,
}

/// How a listing's pages are read.
#[derive(Debug)]
enum Reader<T> {
    /// By a reader of items alone.
    Items(ReadPage<T>),
    /// By a reader of what lies below the path it holds.
    Below(ReadBelow<T>, String),
    /// By a reader that weighs every item as a poll does.
    Stamped(ReadStamped<T>),
}

/// What a listing found: its items in the order the forge listed them, and
/// whether they are all it lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed<T> {
    items: Vec<T>,
    whole: bool,
}

impl<T> Listed<T> {
    /// What was found: `items`, all the forge lists where `whole`.
    pub(crate) const fn new(items: Vec<T>, whole: bool) -> Self {
        Self { items, whole }
    }

    /// The items.
    #[must_use]
    pub fn items(&self) -> &[T] {
        &self.items
    }

    /// The items, taken.
    #[must_use]
    pub fn into_items(self) -> Vec<T> {
        self.items
    }

    /// Whether they are every item the forge lists: not where the listing
    /// stopped at the most items or pages it reads, with more to read.
    #[must_use]
    pub const fn whole(&self) -> bool {
        self.whole
    }
}

/// The flow of a listing: every item, in the order the forge lists them,
/// page by page, or nothing where the forge has no such repository or
/// owner, or shows none to the token.
///
/// The next page is the one the page's `Link` names as `next`, read as RFC
/// 8288 writes it, wherever among its links and in whatever case, and
/// resolved against the page as [`Response::next_page`] resolves it: it is
/// followed only below the API, where the token may go. Where a
/// page has no `Link` at all, as some of Forgejo's listings do not, the
/// next is asked for by its number: on GitHub and GitLab after a full page,
/// and on Forgejo after any page that lists anything, since Forgejo lists
/// no more than its operator allows, which may be fewer than were asked
/// for. A page that lists nothing ends the listing.
#[derive(Debug)]
pub struct List<T> {
    api: Api,
    read: Reader<T>,
    first: String,
    /// The page last asked for: one the forge led to is held as
    /// [`Response::next_page`] gave it, its origin shown and the rest a
    /// secret, since a forge may sign the links it pages with.
    url: SecretText,
    pages: usize,
    found: Vec<T>,
}

impl<T> List<T> {
    /// The listing of `tail` below `repository`, which names its query, each
    /// page read by `read`.
    pub(crate) fn new(repository: &Repository, tail: &str, read: ReadPage<T>) -> Self {
        Self::reading(repository, tail, Reader::Items(read))
    }

    /// The listing of `tail` below `repository`, each page read by `read`,
    /// which weighs every item it lists as a poll does.
    pub(crate) fn stamped(repository: &Repository, tail: &str, read: ReadStamped<T>) -> Self {
        Self::reading(repository, tail, Reader::Stamped(read))
    }

    /// The listing of `tail` below `repository`, each page read by `read`,
    /// which is handed `below`, the path the listing is of.
    pub(crate) fn below(
        repository: &Repository,
        tail: &str,
        read: ReadBelow<T>,
        below: &str,
    ) -> Self {
        Self::reading(repository, tail, Reader::Below(read, below.to_owned()))
    }

    /// The listing whose first page is at `first`, below `api`, each page
    /// read by `read`: what an owner lists, where no repository holds it.
    pub(crate) fn of(api: &Api, first: String, read: ReadPage<T>) -> Self {
        Self::at(api, first, Reader::Items(read))
    }

    /// The listing whose first page is at `first`, below `api`, each page
    /// read by `read`, which is handed `below`, what the listing is of.
    pub(crate) fn of_below(api: &Api, first: String, read: ReadBelow<T>, below: &str) -> Self {
        Self::at(api, first, Reader::Below(read, below.to_owned()))
    }

    fn reading(repository: &Repository, tail: &str, read: Reader<T>) -> Self {
        Self::at(repository.api(), repository.below(tail), read)
    }

    fn at(api: &Api, first: String, read: Reader<T>) -> Self {
        Self {
            api: api.clone(),
            read,
            url: SecretText::plain(first.clone()),
            first,
            pages: 0,
            found: Vec::new(),
        }
    }

    /// The same listing, its first page asking for `name=value` too.
    pub(crate) fn asking(mut self, name: &str, value: &str) -> Self {
        self.first = format!("{}&{name}={value}", self.first);
        self.url = SecretText::plain(self.first.clone());
        self
    }

    /// The forge listing.
    pub(crate) const fn forge(&self) -> Forge {
        self.api.forge()
    }

    /// Whether the page last asked for is the first.
    pub(crate) const fn on_first(&self) -> bool {
        self.pages == 1
    }

    /// How many items a page asks for.
    pub(crate) fn page_size(&self) -> usize {
        self.api.read_within().page_on(self.forge())
    }

    /// A request for the page at `url`.
    fn page(&self, url: SecretText) -> Request {
        self.api.request(Method::Get, url)
    }

    /// The request for `next`, the page after the one last asked for.
    pub(crate) fn follow(&mut self, next: SecretText) -> Request {
        self.pages = self.pages.saturating_add(1);
        self.url.clone_from(&next);
        self.page(next)
    }

    /// The page `response` answered, as its reader reads it, and every item
    /// it lists weighed as a poll does, where its reader weighs them.
    ///
    /// # Errors
    ///
    /// Where the forge refuses the page, or answers one that is too long or
    /// not a listing.
    pub(crate) fn read(&self, response: &Response) -> Result<(Page<T>, Vec<Weighed<T>>), Error> {
        let forge = self.api.forge();
        let body = checked(forge, response)?;
        let paged = |items, listed| Page {
            items,
            listed,
            end: End::Paged,
        };
        Ok(match &self.read {
            Reader::Items(read) => {
                let (items, listed) = read(forge, body)?;
                (paged(items, listed), Vec::new())
            }
            Reader::Below(read, below) => (read(forge, below, body)?, Vec::new()),
            Reader::Stamped(read) => {
                let weighed = read(forge, body)?;
                (paged(Vec::new(), weighed.len()), weighed)
            }
        })
    }

    /// The page after the one `response` answered, which listed `listed`
    /// items in all: none after a page that lists nothing.
    pub(crate) fn next(
        &self,
        response: &Response,
        listed: usize,
    ) -> Result<Option<SecretText>, Error> {
        if listed == 0 {
            return Ok(None);
        }
        let next = response
            .next_page(&self.url.expose())
            .map_err(|refused| match refused {
                NextPageError::Elsewhere(origin) => Error::at(Kind::Elsewhere, origin),
                _ => Error::new(Kind::BadLink),
            })?;
        if let Some(next) = next {
            let url = next.expose();
            let base = self.api.base();
            // The base was read as the caller allowed when it was given:
            // it is read here again only to tell what is below it, which
            // is more than the page's origin that the next page is held to.
            let below = Base::new(base, Plain::Allowed).is_ok_and(|base| base.holds(&url));
            if !below {
                return Err(Error::at(Kind::Elsewhere, origin_of(&url)));
            }
            return Ok(Some(next));
        }
        // The links were read whole to find no next page among them.
        let unlinked = response.links().is_ok_and(|links| links.is_empty());
        let forge = self.api.forge();
        let page = self.api.read_within().page_on(forge);
        let full = match forge {
            Forge::Forgejo => true,
            Forge::GitHub | Forge::GitLab => listed >= page,
        };
        Ok((unlinked && full).then(|| {
            let number = self.pages.saturating_add(1);
            SecretText::plain(format!("{}&page={number}", self.first))
        }))
    }

    /// What was found, `whole` where it is every item the forge lists.
    fn done(&mut self, whole: bool) -> Step<Option<Listed<T>>> {
        let most = self.api.read_within().most_items();
        let whole = whole && self.found.len() <= most;
        let mut items = std::mem::take(&mut self.found);
        items.truncate(most);
        Step::Done(Some(Listed { items, whole }))
    }
}

impl<T> Flow for List<T> {
    type Output = Option<Listed<T>>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.pages = 1;
        self.url = SecretText::plain(self.first.clone());
        self.found.clear();
        self.page(self.url.clone())
    }

    /// # Errors
    ///
    /// Where the forge refuses a page, answers one that is too long or not
    /// a listing, or names a next page that cannot be read or is outside
    /// its API.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        if self.on_first() && response.status == status::NOT_FOUND {
            return Ok(Step::Done(None));
        }
        let (page, weighed) = self.read(&response)?;
        self.found.extend(page.items);
        self.found
            .extend(weighed.into_iter().filter_map(|(_, item)| item));
        let limits = *self.api.read_within();
        let next = match page.end {
            End::Cut => return Ok(self.done(false)),
            End::Last => None,
            End::Paged => self.next(&response, page.listed)?,
        };
        let Some(next) = next else {
            return Ok(self.done(true));
        };
        if self.found.len() >= limits.most_items() || self.pages >= limits.most_pages() {
            return Ok(self.done(false));
        }
        Ok(Step::Send(self.follow(next)))
    }
}

#[cfg(test)]
mod tests;
