//! Docker Hub: a repository's tags page by page, the most recently pushed
//! first, a namespace's repositories, and the exchange of an account's
//! token for one of its own.

use jiff::Timestamp;
use lunarlight_http::encode_segment;
use lunarlight_version::Scheme;
use serde::Deserialize;

use crate::answer::{json, moment_if_any};
use crate::error::{Error, Kind};
use crate::name::OFFICIAL;
use crate::release::{Page, Release};

/// `name`'s namespace and repository.
fn split(name: &str) -> (&str, &str) {
    name.split_once('/').unwrap_or((OFFICIAL, name))
}

/// The path of the first page of `name`'s tags, `page` to a page, the most
/// recently pushed first.
pub(crate) fn path(name: &str, page: usize) -> String {
    let (namespace, repository) = split(name);
    format!(
        "/namespaces/{}/repositories/{}/tags?page_size={page}&ordering=last_updated",
        encode_segment(namespace),
        encode_segment(repository)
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
/// The listing is ordered by when each tag was last updated, so that time
/// alone says how far back the page reaches. A tag pushed long ago and
/// updated since is listed among the first, before tags pushed after it.
///
/// # Errors
///
/// [`Kind::Malformed`] where the body is no such page.
pub(crate) fn found(body: &[u8]) -> Result<Page, Error> {
    let page: Tags = json(body)?;
    let oldest = page.results.iter().filter_map(|tag| tag.updated).min();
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

/// The packages a page of a namespace's listing names, each with whether
/// it is private where the listing says, and the URL of the page after it,
/// where there is one.
pub(crate) type Listing = (Vec<(String, Option<bool>)>, Option<String>);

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
/// `namespace/name` with whether it is private where Docker Hub says, and
/// the URL of the page after it, where there is one.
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
    Ok((named, page.next))
}

#[cfg(test)]
mod tests;
