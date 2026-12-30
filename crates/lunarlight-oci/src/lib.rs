//! Layer 2, engines: the OCI Distribution API as requests and answers, for
//! pulling images and artifacts from a container registry and pushing them
//! to one.
//!
//! Nothing here sends a request. A [`Flow`] asks for each request it needs sent
//! and reads each answer, so the same code runs on any client, in any runtime
//! and against a recording: `lunarlight-http`'s [`run`](lunarlight_http::run)
//! sends each request through an [`Http`](lunarlight_http::Http), and a caller
//! that sends in its own way answers the flow itself.
//!
//! ```
//! use lunarlight_oci::{Platform, Reference, Registry, Session};
//!
//! let reference = Reference::parse("alpine:3.20")?;
//! assert_eq!(reference.to_string(), "docker.io/library/alpine:3.20");
//! let registry = Registry::of(&reference);
//! let mut session = Session::pull(&registry, reference.repository())?;
//! let image = session.image(&reference.target(), Platform::parse("linux/arm64")?)?;
//! // `lunarlight_http::run(image, &client).await` reads the image of the
//! // platform: the index the tag names, then the manifest it lists.
//! # drop(image);
//! # Ok::<(), lunarlight_oci::Error>(())
//! ```
//!
//! What is here:
//!
//! - [`Reference`], an image reference read as Docker reads one, Docker
//!   Hub's defaults filled in, [`repository_written`], whether a name is
//!   one a registry takes, and [`Digest`], the digest of content.
//! - [`Registry`], where a registry is asked, at its origin or under a path
//!   of it, with [`Credentials`], [`Limits`], the [`MediaReading`] a
//!   manifest's `Content-Type` is read by and the [`EntryReading`] an
//!   index's entries are, each strict by default, and how its listings are
//!   paged, by [`PageBy`]; and [`Session`], one repository's requests to
//!   it. A session answers the registry's `WWW-Authenticate` challenge, as
//!   `http` reads it: a `Bearer` challenge with a token from its token
//!   service, anonymous where no credentials were given, and a `Basic` one
//!   with the credentials. A token is asked for again where the registry
//!   refuses it, and, with a [`Clock`](lunarlight_clock::Clock) given to
//!   the registry, [`TOKEN_MARGIN`] before the end its token service gave
//!   it. [`Answering`] chooses a token of the challenge's scope alone, and
//!   a `401` without a challenge this answers or a `403` handed back as the
//!   registry's answer.
//! - The flows a session starts: [`Tags`], every tag of the repository,
//!   page by page by its `Link` or its last tag, or its first page alone,
//!   as a [`Listing`] with the `Date` of its first page; [`Fetch`], a
//!   manifest, as [`Fetched`], with the `Date` it was answered with;
//!   [`Resolve`], the image of a [`Platform`], chosen from an index;
//!   [`Blob`], a blob; [`Exists`], whether the repository holds a blob,
//!   asked with a `HEAD`; [`Upload`], a blob pushed; [`Mount`], a
//!   blob mounted from another repository of the registry, so it is not
//!   pushed again, and [`MountOrUpload`], a blob mounted or, where the
//!   registry begins an upload instead, uploaded to it, as [`Pushed`]
//!   says; and [`Put`], a manifest pushed under a tag.
//! - [`Referrers`], what refers to a manifest: the referrers API's
//!   listing, paged by its `Link`, or, where the registry answers that API
//!   with `404`, the index the referrers tag schema keeps under
//!   `sha256-<hex>`; and beside either the signature cosign keeps under
//!   `sha256-<hex>.sig`, read as the referrer cosign writes where it keeps
//!   one. Each is a [`Descriptor`].
//! - [`Signatures`], the signatures and attestations kept beside an image,
//!   fetched: Sigstore's bundles, cosign's signatures and in-toto
//!   attestations, of its referrers and under cosign's `.sig` and `.att`
//!   tags. Each is a [`Signed`], whose [`SignedForm`] says how
//!   `lunarlight-sigstore` reads it. None is checked here. One listed
//!   without its type is read to be told for what it is, and is never
//!   passed over unseen.
//! - [`Catalog`], which [`Registry::catalog`] starts: every repository the
//!   registry's catalog names, page by page as [`Tags`] reads them, or its
//!   first page alone, with a token of the scope `registry:catalog:*`. A
//!   name that is not written as a repository's is passed over, and
//!   [`PassedOver`] says which.
//! - [`Manifest`], an [`Index`] or an [`Image`] of OCI or of Docker's
//!   second schema, told apart by [`Form`], and [`Artifact`], the manifest
//!   of an artifact to push. [`media`] names the media types.
//!
//! What a registry says is held to what was asked. A digest is computed
//! over the bytes that arrived, never taken from the registry's header,
//! and content asked for by its digest is refused where its bytes have
//! another. A token service is asked only at the registry's own origin or
//! at one it was given, as the registry's credentials go with the request.
//!
//! A blob is followed only to the registry's own origin, with its
//! credential, and to the origins the registry was given, without it. That
//! is done by the client, such as `egress`'s `Egress::following` with its
//! [`Registry::redirects`], which follows a redirect only there and sends
//! no credential along, or by the flow, where the client hands the redirect
//! back. A blob redirected anywhere else is refused as [`Kind::Redirected`].
//!
//! [`Registry::of`] knows where Docker Hub, GitHub's registry, Quay, Microsoft's
//! and Amazon's public one redirect a blob to, each from its vendor's own
//! documentation. [`Registry::redirecting`] adds an origin to those, and
//! [`Registry::redirecting_below`] every host below a domain that is all the
//! registry's own. Amazon documents one host, and a blob it serves from another
//! is refused with that host's name, for the caller to add.
//!
//! # Too many signatures
//!
//! [`Signatures`] refuses an image with more than [`MOST_SIGNATURES`]
//! signatures and attestations, or as many manifests to read for them, or
//! more than [`MOST_SIGNATURES_BYTES`] of them, as [`Kind::TooMany`] and
//! [`Kind::TooLong`]. It never judges by the first of them, since the one that
//! counts may be the last. A referrer listed without its type is one of the
//! manifests read.
//!
//! So whoever may push to the repository can keep an image from being
//! verified, by adding signatures to it. They cannot have one verified that
//! should not be. An operator who meets the refusal:
//!
//! - lists what is there with [`Session::referrers`] and reads the
//!   `sha256-<hex>.sig` and `sha256-<hex>.att` tags;
//! - deletes what they did not put there, in the registry, and takes the
//!   right to push from whoever did;
//! - until then, reads the signature they know by the digest of its
//!   manifest, with [`Session::manifest`] and [`Session::blob`], or copies
//!   the image and that signature to a repository only they push to.
//!
//! # Bounds and secrets
//!
//! Every read is bounded by [`Limits`], and a bound is raised to a number,
//! never removed.
//!
//! A token, a password and a URL a registry signs are held as secrets, so
//! no `Debug` or error shows one. Each is named, so a caller that refuses a
//! secret with no name can send it: a token after the password it was
//! issued for, or as the registry's token, and a URL the registry led to as
//! one.
//!
//! An error says what went wrong by its [`Kind`], with the status or the
//! origin where that is part of it. What a token service answered carries
//! the service's origin, so it is told from what the registry answered.
//!
//! With the `problem` feature, which is off by default, an [`Error`]
//! explains itself as a `lunarlight_problem::Problem`.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod catalog;
mod digest;
mod error;
mod flow;
mod listing;
mod manifest;
pub mod media;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod platform;
#[cfg(feature = "problem")]
mod problem;
mod push;
mod read;
mod reference;
mod referrers;
mod registry;
mod session;
mod signatures;
#[cfg(test)]
mod testing;

pub use catalog::Catalog;
pub use digest::{Algorithm, Digest, MOST_DIGEST};
pub use error::{Error, Kind};
pub use listing::{Listing, MOST_PASSED_OVER, PassedOver};
pub use manifest::{Artifact, Descriptor, Image, Index, MOST_MANIFEST, Manifest};
pub use media::Form;
pub use platform::{MOST_PLATFORM, Platform};
pub use push::{Mount, MountOrUpload, Pushed, Put, Upload};
pub use read::{Blob, Exists, Fetch, Fetched, Resolve, Resolved, Tags};
pub use reference::{DOCKER_HUB, LATEST, MOST_NAME, MOST_REFERENCE, Reference, repository_written};
pub use referrers::{MOST_UNTYPED, Referrers};
pub use registry::{
    Answering, Credentials, DOCKER_HUB_API, DOCKER_HUB_AUTH, DOCKER_HUB_BLOBS, ECR_PUBLIC,
    ECR_PUBLIC_BLOBS, EntryReading, GHCR, GHCR_BLOBS, Limits, MCR, MCR_BLOBS_BELOW, MOST_BLOB,
    MOST_PAGE_BYTES, MOST_REFERRERS, MOST_REPOSITORIES, MOST_TAGS, MOST_TOKEN, PAGE_TAGS, PageBy,
    QUAY, QUAY_BLOBS, Registry,
};
pub use session::{Session, TOKEN_LASTS, TOKEN_MARGIN};
pub use signatures::{MOST_SIGNATURES, MOST_SIGNATURES_BYTES, Signatures, Signed, SignedForm};

// What this crate's own signatures name of the crates below it, handed on
// so that a caller names it without a dependency of its own.
pub use lunarlight_http::{Flow, MediaReading, Step};
pub use lunarlight_version::Tag;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why an
/// image's reference, manifest or registry was refused into its reader's
/// language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
