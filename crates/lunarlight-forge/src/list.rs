//! A listing read a page at a time, by each page's `Link` to the next, or
//! by the cursor a GraphQL connection's page ends at, up to the bounds it
//! is read within.

use std::fmt;

use lunarlight_http::base::origin_of;
use lunarlight_http::{
    After, Base, Flow, Method, NextPageError, Plain, Request, Response, Stamped, Step, status,
};
use lunarlight_secret::SecretText;
use lunarlight_withheld::without_credentials;
use serde::Deserialize;
use serde_json::Value;

use crate::answer::{Counted, checked, json};
use crate::api::{Api, Forge, Limits, sized};
use crate::error::{Error, Kind};
use crate::graphql;
use crate::repository::{MOST_NUMBER, Repository};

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

/// What reads one page of a listing a poll may read back, as a
/// [`ReadStamped`] does, of what lies below a path, which it is handed: a
/// package's versions, which name neither the package nor its kind.
pub(crate) type ReadStampedBelow<T> = fn(Forge, &str, &[u8]) -> Result<Vec<Weighed<T>>, Error>;

/// One item a page lists, as a poll weighs it, and the item where it is
/// asked for.
pub(crate) type Weighed<T> = (Stamped, Option<T>);

/// What reads one page of a GraphQL connection: every item it lists, each
/// as a poll weighs it, and the cursor the next page begins after; or
/// nothing where the forge has no such listing, or shows none to the token.
pub(crate) type ReadGraph<T> = fn(Forge, &Response) -> Result<Option<Graphed<T>>, Error>;

/// One page of a GraphQL connection, as a [`ReadGraph`] reads it.
pub(crate) struct Graphed<T> {
    /// Every item it lists, weighed, with the item.
    pub(crate) weighed: Vec<Weighed<T>>,
    /// The cursor the next page begins after, where the connection says
    /// there is a next page.
    pub(crate) after: Option<String>,
    /// How many the whole connection holds, where the page says, as its
    /// `totalCount` does where the query asks for it.
    pub(crate) total: Option<u64>,
}

/// One page as a listing reads it: the page, and every item it lists
/// weighed as a poll does, where its reader weighs them.
pub(crate) type Read<T> = (Page<T>, Vec<Weighed<T>>);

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
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum End {
    /// The next page is found as any listing's is.
    Paged,
    /// The next page begins after this cursor, as a GraphQL connection
    /// pages.
    After(String),
    /// The page is all the forge lists: GitHub answers a tree whole, in
    /// one page.
    Last,
    /// The forge listed only part of it and lists no more, as GitHub cuts
    /// a tree short past its own limit.
    Cut,
    /// The listing holds this many items, as each page of a tree Forgejo
    /// pages says: the page at which its pages have listed that many is
    /// the last, and the next is found as any listing's is until then, so
    /// that no page past the last is asked for only to list nothing.
    Holds(u64),
}

impl End {
    /// Where a listing whose pages have listed `listed` items in all
    /// stands after a page that ends at this: a count of what it holds is
    /// its last page once that many are listed, and paged until then.
    pub(crate) fn at(self, listed: usize) -> Self {
        match self {
            Self::Holds(total) if u64::try_from(listed).is_ok_and(|listed| listed >= total) => {
                Self::Last
            }
            Self::Holds(_) => Self::Paged,
            end => end,
        }
    }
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
    /// By a reader that weighs every item as a poll does, of what lies
    /// below the path it holds.
    StampedBelow(ReadStampedBelow<T>, String),
    /// By a reader of a GraphQL connection's pages, each asked by `query`
    /// with `variables`, and with the cursor the page before ended at as
    /// their `after`.
    Graph {
        read: ReadGraph<T>,
        query: &'static str,
        variables: Value,
    },
    /// By the reader of the connection at the path `at` of the data of a
    /// query a caller wrote, each page asked by `query` with `variables`,
    /// as [`Reader::Graph`] asks one, and each node taken by `node`.
    #[cfg(feature = "graphql")]
    Connection {
        query: String,
        variables: Value,
        at: Vec<String>,
        node: fn(Value) -> T,
    },
}

/// The page after one a listing read, as it is asked for.
pub(crate) enum Next {
    /// The page at this URL, below the API.
    At(SecretText),
    /// The page of a GraphQL connection after this cursor.
    After(String),
}

impl fmt::Debug for Next {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::At(url) => f
                .debug_tuple("At")
                .field(&url.without_credentials())
                .finish(),
            Self::After(cursor) => f.debug_tuple("After").field(cursor).finish(),
        }
    }
}

/// What a listing found: its items in the order the forge listed them,
/// whether they are all it lists, and how many it lists, where the forge
/// said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed<T> {
    items: Vec<T>,
    whole: bool,
    total: Option<u64>,
}

impl<T> Listed<T> {
    /// What was found: `items`, all the forge lists where `whole`.
    pub(crate) const fn new(items: Vec<T>, whole: bool) -> Self {
        Self::counted(items, whole, None)
    }

    /// What was found: `items`, all the forge lists where `whole`, of
    /// `total` where the forge said how many it lists.
    pub(crate) const fn counted(items: Vec<T>, whole: bool, total: Option<u64>) -> Self {
        Self {
            items,
            whole,
            total,
        }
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
    /// stopped at the most items or pages it reads, with more to read, nor
    /// where the forge counts more than its pages listed, as where a proxy
    /// drops the `Link` to the next, or lists no more than some number of a
    /// kind and the pages reach it.
    #[must_use]
    pub const fn whole(&self) -> bool {
        self.whole
    }

    /// How many items the forge said the listing holds, as its first page
    /// said: GitHub's `total_count` of a listing that counts them, such as
    /// a search, GitLab's `X-Total` of any listing it pages by number,
    /// Forgejo's `X-Total-Count` or `total_count`, and a GraphQL connection's `totalCount` where its query asks for it.
    /// None where the forge did not say, as GitLab does not of a listing
    /// past ten thousand items. It may differ from the items read: they
    /// may stop at the most items or pages read, and a forge counts what
    /// it lists, which a listing may leave some of out, as GitHub's issues
    /// leave out its pull requests.
    #[must_use]
    pub const fn total(&self) -> Option<u64> {
        self.total
    }
}

/// The flow of a listing: every item, in the order the forge lists them,
/// page by page, or nothing where the forge has no such repository or
/// owner, or shows none to the token.
///
/// A listing a forge offers through its GraphQL API alone, as GitLab's
/// vulnerabilities, is asked a page at a time by the cursor the page before
/// ended at, and ends at a page that says there is no next; one whose
/// answer names no such project or connection finds nothing. Every other
/// listing is paged as follows.
///
/// The next page is the one the page's `Link` names as `next`, read as RFC
/// 8288 writes it, wherever among its links and in whatever case, and
/// resolved against the page as [`Response::next_page`] resolves it: it is
/// followed only below the API, where the token may go, and one anywhere
/// else is refused, or ends the listing as one not whole where the limits
/// [stop there](crate::Limits::stop_outside). Where a
/// page has no `Link` at all, as some of Forgejo's listings do not, the
/// next is asked for by its number: on GitHub and GitLab after a full page,
/// and on Forgejo after any page that lists anything, since Forgejo lists
/// no more than its operator allows, which may be fewer than were asked
/// for. A page that lists nothing ends the listing, and so does one at
/// which the pages have listed as many as each says the listing holds, as
/// a tree Forgejo pages says.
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
    /// How many the listing holds, as its first page said.
    total: Option<u64>,
    /// How many items the pages read list, those left out among them.
    listed: usize,
    /// The most items the forge lists, however many there are.
    ends_at: Option<usize>,
    /// The status, beside `404`, the forge answers a first page with where
    /// what it lists is not there.
    absent: Option<u16>,
    /// Whether the caller says it is listed the newest made first, where
    /// the forge does not say.
    newest_first: bool,
}

impl<T: fmt::Debug> fmt::Debug for List<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("List")
            .field("api", &self.api)
            .field("read", &self.read)
            .field("first", &without_credentials(&self.first))
            .field("url", &self.url.without_credentials())
            .field("pages", &self.pages)
            .field("found", &self.found)
            .field("total", &self.total)
            .field("listed", &self.listed)
            .field("ends_at", &self.ends_at)
            .field("absent", &self.absent)
            .field("newest_first", &self.newest_first)
            .finish()
    }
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
    #[cfg(feature = "pulls")]
    pub(crate) fn of_below(api: &Api, first: String, read: ReadBelow<T>, below: &str) -> Self {
        Self::at(api, first, Reader::Below(read, below.to_owned()))
    }

    /// The listing whose first page is at `first`, below `api`, each page
    /// read by `read`, which weighs every item it lists as a poll does.
    pub(crate) fn of_stamped(api: &Api, first: String, read: ReadStamped<T>) -> Self {
        Self::at(api, first, Reader::Stamped(read))
    }

    /// The listing whose first page is at `first`, below `api`, each page
    /// read by `read`, which weighs every item it lists as a poll does and
    /// is handed `below`, what the listing is of.
    pub(crate) fn of_stamped_below(
        api: &Api,
        first: String,
        read: ReadStampedBelow<T>,
        below: &str,
    ) -> Self {
        Self::at(api, first, Reader::StampedBelow(read, below.to_owned()))
    }

    /// The listing of a connection of `api`'s GraphQL API, each page asked
    /// by `query` with `variables` and the cursor the page before ended at
    /// as their `after`, and read by `read`.
    pub(crate) fn graphed(
        api: &Api,
        query: &'static str,
        variables: Value,
        read: ReadGraph<T>,
    ) -> Self {
        let first = graphql::endpoint(api);
        Self::at(
            api,
            first,
            Reader::Graph {
                read,
                query,
                variables,
            },
        )
    }

    /// The listing of the connection at the path `at` of the data a caller's
    /// `query` answers, each page asked with `variables` and the cursor
    /// the page before ended at as their `after`.
    #[cfg(feature = "graphql")]
    pub(crate) fn connection(
        api: &Api,
        query: &str,
        variables: Value,
        at: Vec<String>,
        node: fn(Value) -> T,
    ) -> Self {
        let read = Reader::Connection {
            query: query.to_owned(),
            variables,
            at,
            node,
        };
        Self::at(api, graphql::endpoint(api), read)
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
            total: None,
            listed: 0,
            ends_at: None,
            absent: None,
            newest_first: false,
        }
    }

    /// The same listing, a first page answered with `status` read as one
    /// that is not there, as a `404` is.
    pub(crate) const fn absent_as(mut self, status: Option<u16>) -> Self {
        self.absent = status;
        self
    }

    /// The same listing, of which the forge lists at most `most` items,
    /// however many there are.
    pub(crate) const fn ending_at(mut self, most: usize) -> Self {
        self.ends_at = Some(most);
        self
    }

    /// The same listing, said to be the newest made first.
    pub(crate) const fn said_newest_first(mut self) -> Self {
        self.newest_first = true;
        self
    }

    /// Whether the caller says it is listed the newest made first.
    pub(crate) const fn is_newest_first(&self) -> bool {
        self.newest_first
    }

    /// Whether `status` answers a first page of what is not there.
    fn gone(&self, status: u16) -> bool {
        self.on_first() && (status == status::NOT_FOUND || Some(status) == self.absent)
    }

    /// The same listing, its first page asking for `name=value` too.
    pub(crate) fn asking(mut self, name: &str, value: &str) -> Self {
        self.first = format!("{}&{name}={value}", self.first);
        self.url = SecretText::plain(self.first.clone());
        self
    }

    /// The same listing, its first page asking for `name=value` in place of
    /// what it asked `name` for.
    pub(crate) fn asking_anew(mut self, name: &str, value: &str) -> Self {
        let (path, query) = self.first.split_once('?').unwrap_or((&self.first, ""));
        let kept: Vec<&str> = query
            .split('&')
            .filter(|pair| pair.split_once('=').is_some_and(|(asked, _)| asked != name))
            .collect();
        self.first = format!("{path}?{}", kept.join("&"));
        self.asking(name, value)
    }

    /// The same listing, its GraphQL query asked with `value` as its
    /// variable `name`, where the query names that variable: a listing
    /// whose query does not, or that is no GraphQL connection, is the same
    /// listing.
    pub(crate) fn varied(mut self, name: &str, value: Value) -> Self {
        if let Reader::Graph { variables, .. } = &mut self.read
            && let Some(asked) = variables.as_object_mut()
            && let Some(held) = asked.get_mut(name)
        {
            *held = value;
        }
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

    /// The limits the listing is read within.
    pub(crate) const fn limits(&self) -> Limits {
        *self.api.read_within()
    }

    /// How many items the first page asks for, read from its URL, so that a
    /// full page is told by the number that was asked for whatever listing
    /// asks for one of its own; none where the URL names none.
    fn asked(&self) -> Option<usize> {
        let (_, query) = self.first.split_once('?')?;
        let named = sized(self.forge());
        query
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .find(|(name, _)| *name == named)
            .and_then(|(_, size)| size.parse().ok())
    }

    /// How many items a page lists at most: as many as it asks for, which a
    /// GraphQL connection asks in its variables.
    pub(crate) fn page_size(&self) -> usize {
        self.asked()
            .unwrap_or_else(|| self.api.read_within().page_on(self.forge()))
    }

    /// The request for the page at `url`, or, of a GraphQL connection, for
    /// the page after the cursor `after`, the first where it is none.
    fn page(&mut self, url: SecretText, after: Option<String>) -> Request {
        match &mut self.read {
            Reader::Graph {
                query, variables, ..
            } => {
                if let Some(asked) = variables.as_object_mut() {
                    asked.insert("after".to_owned(), after.map_or(Value::Null, Value::String));
                }
                graphql::request(&self.api, query, variables)
            }
            #[cfg(feature = "graphql")]
            Reader::Connection {
                query, variables, ..
            } => {
                if let Some(asked) = variables.as_object_mut() {
                    asked.insert("after".to_owned(), after.map_or(Value::Null, Value::String));
                }
                graphql::request(&self.api, query, variables).repeatable()
            }
            _ => self.api.request(Method::Get, url),
        }
    }

    /// The request for `next`, the page after the one last asked for.
    pub(crate) fn follow(&mut self, next: Next) -> Request {
        self.pages = self.pages.saturating_add(1);
        match next {
            Next::At(url) => {
                self.url.clone_from(&url);
                self.page(url, None)
            }
            Next::After(cursor) => self.page(self.url.clone(), Some(cursor)),
        }
    }

    /// The page `response` answered, as its reader reads it, and every item
    /// it lists weighed as a poll does, where its reader weighs them, how
    /// many the listing holds kept where the first page says; or
    /// nothing where the forge has no such listing, or shows none to the
    /// token: a first page not there, or a first GraphQL answer that names
    /// no such project or connection, or says what it asks of is not there.
    ///
    /// # Errors
    ///
    /// Where the forge refuses the page, or answers one that is too long or
    /// not a listing, or a GraphQL answer that lists other errors;
    /// [`Kind::Missing`] where a later GraphQL answer names no such project
    /// or connection, or says what it asks of is not there, so that the pages read before it are not taken for
    /// the whole listing, nor thrown away as if there were none.
    pub(crate) fn read(&mut self, response: &Response) -> Result<Option<Read<T>>, Error> {
        let forge = self.api.forge();
        let paged = |items, listed| Page {
            items,
            listed,
            end: End::Paged,
        };
        let mut total = None;
        let read = match &self.read {
            Reader::Graph { read, .. } => match read(forge, response)? {
                Some(graphed) => {
                    total = graphed.total;
                    let page = Page {
                        items: Vec::new(),
                        listed: graphed.weighed.len(),
                        end: graphed.after.map_or(End::Last, End::After),
                    };
                    Some((page, graphed.weighed))
                }
                None if self.on_first() => None,
                None => return Err(Error::new(Kind::Missing)),
            },
            #[cfg(feature = "graphql")]
            Reader::Connection { at, node, .. } => {
                match crate::query::connection(forge, response, at)? {
                    Some(page) => {
                        total = page.total;
                        let end = page.after.map_or(End::Last, End::After);
                        let listed = page.nodes.len();
                        Some((
                            Page {
                                items: page.nodes.into_iter().map(*node).collect(),
                                listed,
                                end,
                            },
                            Vec::new(),
                        ))
                    }
                    None if self.on_first() => None,
                    None => return Err(Error::new(Kind::Missing)),
                }
            }
            _ if self.gone(response.status) => None,
            Reader::Items(read) => {
                let (items, listed) = read(forge, checked(forge, response)?)?;
                Some((paged(items, listed), Vec::new()))
            }
            Reader::Below(read, below) => {
                Some((read(forge, below, checked(forge, response)?)?, Vec::new()))
            }
            Reader::Stamped(read) => {
                let weighed = read(forge, checked(forge, response)?)?;
                Some((paged(Vec::new(), weighed.len()), weighed))
            }
            Reader::StampedBelow(read, below) => {
                let weighed = read(forge, below, checked(forge, response)?)?;
                Some((paged(Vec::new(), weighed.len()), weighed))
            }
        };
        if self.on_first() {
            self.listed = 0;
            let paged_by_number = !self.of_graph();
            self.total =
                total.or_else(|| paged_by_number.then(|| counted(forge, response)).flatten());
        }
        if let Some((page, _)) = &read {
            self.listed = self.listed.saturating_add(page.listed);
        }
        Ok(read)
    }

    /// How many the listing holds, as its first page said.
    pub(crate) const fn total(&self) -> Option<u64> {
        self.total
    }

    /// Whether the forge says or is known to hold more than the `listed`
    /// items its pages listed, at the page that leads to no next.
    pub(crate) fn holds_more(&self, listed: usize) -> bool {
        let counted = self
            .total
            .is_some_and(|total| u64::try_from(listed).is_ok_and(|listed| listed < total));
        counted || self.ends_at.is_some_and(|most| listed >= most)
    }

    /// Where the listing goes after the page `response` answered, which its
    /// reader read to `end` and `listed` items in all: on to the page after
    /// it; to its end; or nowhere it can follow, where the forge listed
    /// only part of it and lists no more, as [`holds_more`](Self::holds_more)
    /// says too, or where its next page is outside the API and the limits
    /// [stop there](crate::Limits::stop_outside).
    ///
    /// # Errors
    ///
    /// Where the page names a next page that cannot be read, or one outside
    /// its API where the limits do not stop there.
    pub(crate) fn after(
        &self,
        response: &Response,
        end: End,
        listed: usize,
    ) -> Result<After<Next>, Error> {
        let after = match end.at(self.listed) {
            End::Cut => After::Unfollowed,
            End::Last => After::End,
            End::After(cursor) => After::Page(Next::After(cursor)),
            End::Paged | End::Holds(_) => match self.next(response, listed)? {
                After::Page(url) => After::Page(Next::At(url)),
                After::End => After::End,
                After::Unfollowed => After::Unfollowed,
            },
        };
        Ok(match after {
            After::End if self.holds_more(self.listed) => After::Unfollowed,
            after => after,
        })
    }

    /// The page after the one `response` answered, which listed `listed`
    /// items in all: none after a page that lists nothing, and one not
    /// followed where it is outside the API and the limits stop there.
    fn next(&self, response: &Response, listed: usize) -> Result<After<SecretText>, Error> {
        if listed == 0 {
            return Ok(After::End);
        }
        let outside = |origin| {
            if self.api.read_within().stops_outside() {
                Ok(After::Unfollowed)
            } else {
                Err(Error::at(Kind::Elsewhere, origin))
            }
        };
        let next = match response.next_page(&self.url.expose()) {
            Ok(next) => next,
            Err(NextPageError::Elsewhere(origin)) => return outside(origin),
            Err(_) => return Err(Error::new(Kind::BadLink)),
        };
        if let Some(next) = next {
            let url = next.expose();
            let base = self.api.base();
            // The base was read as the caller allowed when it was given:
            // it is read here again only to tell what is below it, which
            // is more than the page's origin that the next page is held to.
            let below = Base::new(base, Plain::Allowed).is_ok_and(|base| base.holds(&url));
            if !below {
                return outside(origin_of(&url));
            }
            return Ok(After::Page(next));
        }
        // The links were read whole to find no next page among them.
        let unlinked = response.links().is_ok_and(|links| links.is_empty());
        Ok(if unlinked && self.full(listed) {
            let number = self.pages.saturating_add(1);
            After::Page(SecretText::plain(format!("{}&page={number}", self.first)))
        } else {
            After::End
        })
    }

    /// Whether a page that lists `listed` items in all may have a page
    /// after it, where no `Link` says: on GitHub and GitLab a full page,
    /// which is any that lists anything where none was asked for a size,
    /// and on Forgejo any page that lists anything, as Forgejo lists no
    /// more than its operator allows, which may be fewer than were asked
    /// for.
    pub(crate) fn full(&self, listed: usize) -> bool {
        let full = match self.forge() {
            Forge::Forgejo => None,
            Forge::GitHub | Forge::GitLab => self.asked(),
        };
        listed >= full.unwrap_or(1)
    }

    /// Whether the listing is of a GraphQL connection, which is asked by
    /// the cursor each page ends at and has no numbered pages.
    pub(crate) const fn of_graph(&self) -> bool {
        #[cfg(feature = "graphql")]
        if matches!(self.read, Reader::Connection { .. }) {
            return true;
        }
        matches!(self.read, Reader::Graph { .. })
    }

    /// The request for the page numbered `number`, the first where it is
    /// one, asked by its number as a page with no `Link` is, and the
    /// listing held at that page: what the page's answer is read as, as
    /// [`read`](Self::read) reads it, a first page not there finding
    /// nothing.
    pub(crate) fn numbered(&mut self, number: usize) -> Request {
        self.pages = number;
        let url = if number <= 1 {
            self.first.clone()
        } else {
            format!("{}&page={number}", self.first)
        };
        self.url = SecretText::plain(url);
        self.page(self.url.clone(), None)
    }

    /// The items the pages read so far list, for a flow that looks at each
    /// page as it comes and stops at what it looks for, without reading the
    /// rest.
    pub(crate) fn so_far(&self) -> &[T] {
        &self.found
    }

    /// What was found, `whole` where it is every item the forge lists.
    fn done(&mut self, whole: bool) -> Step<Option<Listed<T>>> {
        let most = self.api.read_within().most_items();
        let whole = whole && self.found.len() <= most;
        let mut items = std::mem::take(&mut self.found);
        items.truncate(most);
        Step::Done(Some(Listed::counted(items, whole, self.total)))
    }
}

impl<T> Flow for List<T> {
    type Output = Option<Listed<T>>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.pages = 1;
        self.url = SecretText::plain(self.first.clone());
        self.found.clear();
        self.total = None;
        self.page(self.url.clone(), None)
    }

    /// # Errors
    ///
    /// Where the forge refuses a page, answers one that is too long or not
    /// a listing, or names a next page that cannot be read or is outside
    /// its API; where a GraphQL answer lists errors, which
    /// [`Kind::Declined`] says; and [`Kind::Malformed`] where it says there
    /// is a next page but names no cursor for it.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let Some((page, weighed)) = self.read(&response)? else {
            return Ok(Step::Done(None));
        };
        self.found.extend(page.items);
        self.found
            .extend(weighed.into_iter().filter_map(|(_, item)| item));
        let next = match self.after(&response, page.end, page.listed)? {
            After::Page(next) => next,
            After::End => return Ok(self.done(true)),
            After::Unfollowed => return Ok(self.done(false)),
        };
        let limits = *self.api.read_within();
        if self.found.len() >= limits.most_items() || self.pages >= limits.most_pages() {
            return Ok(self.done(false));
        }
        Ok(Step::Send(self.follow(next)))
    }
}

/// How many items a listing paged by number holds, where `response`, its
/// first page, says: by GitLab's `X-Total`, Forgejo's `X-Total-Count`, or the
/// `total_count` of a page that is an object, as GitHub's is and some of
/// Forgejo's.
fn counted(forge: Forge, response: &Response) -> Option<u64> {
    let named = match forge {
        Forge::GitHub => None,
        Forge::GitLab => Some("x-total"),
        Forge::Forgejo => Some("x-total-count"),
    };
    named
        .and_then(|name| total_in(response, name))
        .or_else(|| total_count(response))
}

/// The count of a page whose body says it beside what it lists.
#[derive(Deserialize)]
struct Totalled {
    total_count: Option<Counted>,
}

/// The `total_count` of the object `response`'s body is, where it is one
/// that says it. A body that does not read is refused by the page's own
/// reader.
fn total_count(response: &Response) -> Option<u64> {
    let body = response.body.as_deref()?;
    if !body.trim_ascii_start().starts_with(b"{") {
        return None;
    }
    let read: Totalled = json(body).ok()?;
    read.total_count.map(|Counted(total)| total)
}

/// How many items the header `name` of `response` says a listing holds: a
/// whole number of none or more, no larger than [`MOST_NUMBER`], written in
/// decimal digits alone. GitLab leaves its own out, or empty, of a listing
/// past ten thousand items, which it does not count.
fn total_in(response: &Response, name: &str) -> Option<u64> {
    let written = response.headers.get(name)?.expose();
    let digits = written.as_str();
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok().filter(|total| *total <= MOST_NUMBER)
}

#[cfg(test)]
mod tests;
