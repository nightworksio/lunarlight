//! crates.io: a crate's versions page by page, and an owner's crates.

use jiff::Timestamp;
use lunarlight_http::encode_segment;
use lunarlight_version::Scheme;
use serde::Deserialize;

use crate::answer::{json, moment};
use crate::error::{Error, Kind};
use crate::hub::Listing;
use crate::release::{Page, Release};

/// The path `name`'s versions are listed at, which a listing's next page
/// names a query of.
pub(crate) fn versions_path(name: &str) -> String {
    format!("/crates/{}/versions", encode_segment(name))
}

/// The path of the first page of `name`'s versions, `page` to a page, the
/// most recently published first.
pub(crate) fn path(name: &str, page: usize) -> String {
    format!("{}?per_page={page}&sort=date", versions_path(name))
}

/// The page crates.io shows `version` of `name` on.
pub(crate) fn page(name: &str, version: &str) -> String {
    format!(
        "https://crates.io/crates/{name}/{}",
        encode_segment(version)
    )
}

/// Where a listing's next page is, and how many the whole listing holds, as
/// crates.io says them.
#[derive(Deserialize, Default)]
struct Meta {
    next_page: Option<String>,
    total: Option<u64>,
}

#[derive(Deserialize)]
struct Versions {
    versions: Vec<Version>,
    #[serde(default)]
    meta: Meta,
}

#[derive(Deserialize)]
struct Version {
    num: String,
    #[serde(deserialize_with = "moment")]
    created_at: Timestamp,
    yanked: bool,
}

/// The query of the page after the one `meta` closes, where it names one:
/// crates.io writes it as a query on the path the page was asked at.
///
/// # Errors
///
/// [`Kind::Malformed`] where it names one that is not a query.
fn next(meta: Meta) -> Result<Option<String>, Error> {
    match meta.next_page {
        Some(query) if !query.starts_with('?') => Err(Error::new(Kind::Malformed)),
        next => Ok(next),
    }
}

/// Each version of a page of a crate's that is not yanked, and the query
/// of the page after it, where there is one. The listing is ordered by when
/// each version was made, a yanked one among them, so a yanked version says
/// how far back the page reaches as any other does.
///
/// # Errors
///
/// [`Kind::Malformed`] where the body is no such page.
pub(crate) fn found(body: &[u8]) -> Result<Page, Error> {
    let page: Versions = json(body)?;
    let oldest = page.versions.iter().map(|version| version.created_at).min();
    let listed = page.versions.len();
    let found = page
        .versions
        .into_iter()
        .filter(|version| !version.yanked)
        .map(|version| Release::new(version.num, Scheme::SemVer, Some(version.created_at)))
        .collect();
    Ok(Page {
        found,
        listed,
        counted: page.meta.total,
        oldest,
        next: next(page.meta)?,
    })
}

#[derive(Deserialize)]
struct Owned {
    user: Option<Id>,
    team: Option<Id>,
}

#[derive(Deserialize)]
struct Id {
    id: u64,
}

/// The id crates.io gives the user or the team its answer names.
///
/// # Errors
///
/// [`Kind::Malformed`] where it names neither.
pub(crate) fn owner_id(body: &[u8]) -> Result<u64, Error> {
    let owned: Owned = json(body)?;
    owned
        .user
        .or(owned.team)
        .map(|owner| owner.id)
        .ok_or_else(|| Error::new(Kind::Malformed))
}

#[derive(Deserialize)]
struct Crates {
    crates: Vec<Named>,
    #[serde(default)]
    meta: Meta,
}

#[derive(Deserialize)]
struct Named {
    name: String,
}

/// The crates a page of an owner's listing names, how many the owner has
/// where it says, and as the next page the query it is asked by, where there
/// is one.
///
/// # Errors
///
/// [`Kind::Malformed`] where the body is no such page.
pub(crate) fn crates(body: &[u8]) -> Result<Listing, Error> {
    let page: Crates = json(body)?;
    let names = page.crates.into_iter().map(|named| (named.name, None));
    Ok(Listing {
        named: names.collect(),
        counted: page.meta.total,
        next: next(page.meta)?,
    })
}

#[cfg(test)]
mod tests;
