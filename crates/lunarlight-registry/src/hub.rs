//! Docker Hub: a repository's tags page by page, the most recently updated
//! first or by name, a namespace's repositories, and the exchange of an account's
//! token for one of its own.

use jiff::Timestamp;
use lunarlight_http::encode_segment;
use lunarlight_version::Scheme;
use serde::Deserialize;

use crate::answer::{json, moment_if_any};
use crate::error::{Error, Kind};
use crate::name::OFFICIAL;
use crate::release::{Page, Release};

/// How Docker Hub orders a repository's tags, and so which of them its
/// first page holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum TagOrder {
    /// The most recently updated first, as a push updates a tag: the order
    /// that can be read back to a moment.
    #[default]
    LastUpdated,
    /// By name, in the order Docker Hub answers for it, which begins with
    /// the last name. It says nothing of when a tag was pushed.
    Name,
}

// `TagOrder::named`, the order whose name is the one asked for.
lunarlight_named::named!(TagOrder);

impl TagOrder {
    /// Every order.
    pub const ALL: [Self; 2] = [Self::LastUpdated, Self::Name];

    /// Its name, as Docker Hub's `ordering` takes it: `last_updated` or
    /// `name`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::LastUpdated => "last_updated",
            Self::Name => "name",
        }
    }
}

/// `name`'s namespace and repository.
fn split(name: &str) -> (&str, &str) {
    name.split_once('/').unwrap_or((OFFICIAL, name))
}

/// The path of the first page of `name`'s tags, `page` to a page, in
/// `order`.
pub(crate) fn path(name: &str, page: usize, order: TagOrder) -> String {
    let (namespace, repository) = split(name);
    format!(
        "/namespaces/{}/repositories/{}/tags?page_size={page}&ordering={}",
        encode_segment(namespace),
        encode_segment(repository),
        order.name()
    )
}

/// The page Docker Hub shows `tag` of `name` on: an official image's under
/// `_`, any other's under `r`.
pub(crate) fn page(name: &str, tag: &str) -> String {
    let tag = encode_segment(tag);
    match split(name) {
        (OFFICIAL, image) => format!("https://hub.docker.com/_/{image}/tags?name={tag}"),
        _ => format!("https://hub.docker.com/r/{name}/tags?name={tag}"),
    }
}

#[derive(Deserialize)]
struct Tags {
    count: Option<u64>,
    results: Vec<Tag>,
    next: Option<String>,
}

#[derive(Deserialize)]
struct Tag {
    name: String,
    #[serde(
        default,
        rename = "tag_last_pushed",
        deserialize_with = "moment_if_any"
    )]
    pushed: Option<Timestamp>,
    #[serde(default, rename = "last_updated", deserialize_with = "moment_if_any")]
    updated: Option<Timestamp>,
}

/// Each tag of a page of a repository's, with when it was last pushed, or
/// else last updated, where Docker Hub says; and the URL of the page after
/// it, where there is one.
///
/// A listing ordered by when each tag was last updated reaches as far back
/// as that time alone says: a tag pushed long ago and updated since is
/// listed among the first, before tags pushed after it. One ordered by name
/// reaches back to no moment.
///
/// # Errors
///
/// [`Kind::Malformed`] where the body is no such page.
pub(crate) fn found(body: &[u8], order: TagOrder) -> Result<Page, Error> {
    let page: Tags = json(body)?;
    let oldest = match order {
        TagOrder::LastUpdated => page.results.iter().filter_map(|tag| tag.updated).min(),
        TagOrder::Name => None,
    };
    let listed = page.results.len();
    let found = page
        .results
        .into_iter()
        .map(|tag| {
            let pushed = tag.pushed.or(tag.updated);
            Release::new(tag.name, Scheme::Tag, pushed)
        })
        .collect();
    Ok(Page {
        found,
        listed,
        counted: page.count,
        oldest,
        next: page.next,
    })
}

/// What Docker Hub answers an exchange with.
#[derive(Deserialize)]
struct Exchanged {
    access_token: Option<String>,
}

/// The token Docker Hub answered an exchange with.
///
/// # Errors
///
/// [`Kind::Malformed`] where the body is no such answer, and
/// [`Kind::NoToken`] where it holds no token.
pub(crate) fn exchanged(body: &[u8]) -> Result<String, Error> {
    let answer: Exchanged = json(body)?;
    answer
        .access_token
        .filter(|token| !token.is_empty())
        .ok_or_else(|| Error::new(Kind::NoToken))
}

/// A page of a namespace's listing.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Listing {
    /// The packages it names, each with whether it is private where the
    /// listing says.
    pub(crate) named: Vec<(String, Option<bool>)>,
    /// How many the namespace holds on every page, where the listing says.
    pub(crate) counted: Option<u64>,
    /// The URL of the page after it, where there is one.
    pub(crate) next: Option<String>,
}

/// The path of the first page of `namespace`'s repositories, `page` to a
/// page.
pub(crate) fn repositories_path(namespace: &str, page: usize) -> String {
    format!(
        "/namespaces/{}/repositories?page_size={page}",
        encode_segment(namespace)
    )
}

#[derive(Deserialize)]
struct Repositories {
    count: Option<u64>,
    results: Vec<Repository>,
    next: Option<String>,
}

#[derive(Deserialize)]
struct Repository {
    name: String,
    namespace: String,
    is_private: Option<bool>,
}

/// The repositories a page of a namespace's listing names, each as
/// `namespace/name` with whether it is private where Docker Hub says, how
/// many it counts on every page, and the URL of the page after it, where
/// there is one.
///
/// # Errors
///
/// [`Kind::Malformed`] where the body is no such page.
pub(crate) fn repositories(body: &[u8]) -> Result<Listing, Error> {
    let page: Repositories = json(body)?;
    let named = page
        .results
        .into_iter()
        .map(|repository| {
            (
                format!("{}/{}", repository.namespace, repository.name),
                repository.is_private,
            )
        })
        .collect();
    Ok(Listing {
        named,
        counted: page.count,
        next: page.next,
    })
}

#[cfg(test)]
mod tests;
