//! Layer 2, engines: package registries as requests and answers, for the
//! versions of a package on npm, crates.io, Packagist, a Python index and
//! Docker Hub, and the packages of a namespace on the four that list one.
//!
//! Nothing here sends a request. A [`Flow`] asks for each request it needs sent
//! and reads each answer, so the same code runs on any client, in any runtime
//! and against a recording: `lunarlight-http`'s [`run`](lunarlight_http::run)
//! sends each request through an [`Http`](lunarlight_http::Http), and a caller
//! that sends in its own way answers the flow itself.
//!
//! ```
//! use lunarlight_registry::{Api, Flow, Registry};
//!
//! let api = Api::public(Registry::CratesIo).identified("my-bot (help@my-bot.example)");
//! let mut versions = api.package("jiff")?.versions();
//! let first = versions.start();
//! assert_eq!(
//!     first.url.expose().as_str(),
//!     "https://crates.io/api/v1/crates/jiff/versions?per_page=100&sort=date"
//! );
//! // `lunarlight_http::run(versions, &client).await` reads them, and
//! // `Releases::highest(false)` is the highest stable one.
//! # Ok::<(), lunarlight_registry::Error>(())
//! ```
//!
//! What is here:
//!
//! - [`Api`], a [`Registry`]'s API at its public instance or at a mirror's
//!   or a private registry's base, with the credential its requests carry,
//!   each registry's own way, who they say asks, and the [`Limits`] its
//!   answers are read within; and [`Package`], one package on it, named as
//!   the registry names one.
//! - [`Versions`], the flow that reads a package's newest versions into
//!   [`Releases`]: each [`Release`] with when it was published and its
//!   version read in the registry's [`Scheme`](lunarlight_version::Scheme)
//!   by `lunarlight-version`, so that a pre-release is told and the highest
//!   version found by the order its scheme gives. It finds them, or that the
//!   registry has no such package, as [`Answered`] says.
//! - [`Namespace`], the flow that lists the packages of an npm scope, a
//!   Packagist vendor, a crates.io owner or a Docker Hub namespace into
//!   [`Packages`], or its first page alone, which on Docker Hub says how
//!   many the namespace holds.
//! - [`Conditional`], either of them asked with the validators of what the
//!   caller holds, which alone finds that nothing changed, as [`Revisited`]
//!   says.
//!
//! Each registry is asked as it documents:
//!
//! - npm: the packument, whose versions are the keys of its `versions` and
//!   whose times are in its `time`; a version unpublished keeps its time
//!   and leaves `versions`, and is not found. A token is a bearer token.
//! - crates.io: a crate's versions by date, page by page, by its
//!   `meta.next_page`, and a yanked version is not found. crates.io's
//!   crawler policy asks each request to name the program that sends it
//!   and how to reach whoever runs it, so a request to it is not written
//!   until [`Api::identified`] says who asks; it takes no token.
//! - Packagist: Composer 2's metadata, `/p2/vendor/name.json`, and the
//!   development branches apart at `~dev`, through
//!   [`Package::dev_versions`]. Its entries are minified, each giving only
//!   what differs from the one before, and a key given as `__unset` is
//!   gone: they are expanded as Composer expands them, for the version and
//!   its time alone, so an answer of many megabytes is never copied once
//!   for each version. A Private Packagist token is HTTP Basic, with the
//!   user `token`. A vendor's packages are listed by packagist.org for the
//!   public API, and by a repository's own `packages.json` at any other
//!   base; [`Api::vendors_listed_at`] names another place and another
//!   [`VendorListing`], so a listing moves to no host unsaid.
//! - A Python index: a project's page of the Simple API, asked for as PEP
//!   691's JSON first and PEP 503's HTML after, and read as the media type
//!   it answers with. One that answers `application/json`, which says
//!   nothing of what it is, is read where the page itself says it is of the
//!   API's first version and of the project asked for. A file is of the
//!   version its name writes after the project's; a version is published
//!   when its first file that is not yanked was uploaded, where the index
//!   says (PEP 700, in JSON alone), and one whose every file is yanked is
//!   not found. A page of another major version of the API is refused (PEP
//!   629). A private index takes its token as HTTP Basic, with its
//!   account's username.
//! - Docker Hub: a repository's tags, the most recently updated first, or by
//!   name where [`Versions::tags_by`] says, page by page; an official image
//!   named alone is in `library/`. An account's personal access token is
//!   exchanged with its username for a token of Docker Hub's own, in a
//!   sealed body, before the first request.
//!
//! An answer is read within [`Limits`]: its bytes, as many as each
//! registry's largest answers take and no more, before it is parsed; the
//! versions of a package and the packages of a namespace; and the pages
//! read back, to the moment [`Versions::since`] names where the registry
//! pages.
//!
//! A next page is followed only below the API it was asked of, where the
//! credential may go. A page anywhere else is asked for by no request: it
//! ends the listing, and what was read is found with [`Elsewhere`] saying
//! where the rest is, and `whole` that it is not all of it.
//!
//! A mirror that hands on Docker Hub's own links is read to its end where
//! [`Api::pages_by_number`] asks for each page by its number, below the
//! mirror's own base.
//!
//! Every JSON answer is read through `json`'s strict reader, so a struct is
//! read from an object alone.
//!
//! A credential is held as a secret, so no `Debug` or error shows one, and
//! a refusal keeps what the registry said with anything that reads as a
//! credential withheld. An error says what went wrong by its [`Kind`], and
//! [`Error::named`] which package a listing was refused for.
//!
//! With the `problem` feature, which is off by default, an [`Error`]
//! explains itself as a `lunarlight_problem::Problem`.
//!
//! The answers are shared with any other implementation in
//! `vectors/registry/`.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod answer;
mod api;
mod conditional;
mod crates_io;
mod elsewhere;
mod error;
mod hub;
mod limits;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod name;
mod namespace;
mod npm;
mod package;
mod packagist;
#[cfg(feature = "problem")]
mod problem;
mod pypi;
mod registry;
mod release;
#[cfg(test)]
mod testing;

pub use answer::MOST_SAID;
pub use api::{AGENT, Api};
pub use conditional::{Conditional, Revisited};
pub use elsewhere::Elsewhere;
pub use error::{Error, Kind};
pub use hub::TagOrder;
pub use limits::{
    Limits, MOST_LISTED, MOST_METADATA_BYTES, MOST_PACKUMENT_BYTES, MOST_PAGE, MOST_PAGE_BYTES,
    MOST_PAGES, MOST_PROJECT_BYTES, MOST_TOKEN_BYTES, MOST_VERSIONS,
};
pub use name::{MOST_NAME, OFFICIAL, normalized_project};
pub use namespace::{Listed, Namespace, Packages};
pub use package::{Package, Versions};
pub use packagist::VendorListing;
pub use registry::{
    CRATES_IO_API, HUB_API, NPM_API, PACKAGIST_API, PACKAGIST_LISTING_API, PYPI_API, Registry,
};
pub use release::{Answered, Release, Releases};

// What this crate's own signatures name of the crates below it, handed on
// so that a caller names it without a dependency of its own.
pub use lunarlight_http::{Flow, Step};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why a
/// registry was not asked, or its answer was refused, into its reader's
/// language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
