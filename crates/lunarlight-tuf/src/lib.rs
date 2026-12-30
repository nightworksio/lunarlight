//! Layer 3, edges: the targets of a TUF repository, fetched and renewed
//! over an [`Http`](lunarlight_http::Http) and a
//! [`Kv`](lunarlight_store::Kv) the caller hands in.
//!
//! What a program trusts changes while it runs somewhere: a key is stolen
//! and replaced, an authority is added. The Update Framework (TUF, version
//! 1.0) is how Sigstore and others hand such files out, so that neither the
//! server that carries them nor one stolen key can have a client take an
//! old or a foreign one.
//!
//! ```
//! use jiff::Timestamp;
//! use lunarlight_crypto::Verifier;
//! use lunarlight_http::Http;
//! use lunarlight_store::{Current, Kv};
//! use lunarlight_tuf::{Client, Error, Repository};
//!
//! async fn trusted_root(
//!     first: &[u8],
//!     http: &impl Http,
//!     store: &(impl Kv + Current),
//!     verifier: &impl Verifier,
//!     now: Timestamp,
//! ) -> Result<Vec<u8>, Error> {
//!     let at = "https://tuf-repo-cdn.sigstore.dev";
//!     let sigstore = Repository::new(at, &format!("{at}/targets"), first)?;
//!     let client = Client::new(sigstore, http, store, verifier);
//!     client.renew(now).await?.target("trusted_root.json").await
//! }
//! ```
//!
//! For Sigstore's repository those bytes are what `TrustedRoot::from_json`
//! of `lunarlight-sigstore` reads.
//!
//! What is here:
//!
//! - [`Repository`], where the metadata and the targets are, and the first
//!   root, with [`Limits`] on how much is read.
//! - [`Client`], which renews what is trusted, and [`Renewed`], which
//!   answers a target's bytes, or the [`Target`] itself, with its length
//!   and what the repository says of it beside.
//! - [`Error`], with the [`File`] it is about and its [`Kind`].
//!
//! # The first root
//!
//! All trust comes from the first root, so it is handed in and never
//! fetched. A person takes it once from where its owner publishes it, and
//! it ships with the application. For Sigstore that is the `root.json` in
//! the `root-signing` repository of its organisation, whose keyholders sign
//! in the open; the `N.root.json` files the repository serves are the same
//! files, and are worth no more than how they were fetched.
//!
//! It need not be the latest: each root after it is followed, one version
//! at a time, where a threshold of the keys of the one before and of its
//! own signed it. An application that ships a later one than the store has
//! starts from that one.
//!
//! # Key ids
//!
//! A file lists each key under an id, and the specification asks only that
//! an id be unique in its file (TAP 12). So any id is taken, a file that
//! lists one twice is refused as [`Kind::Malformed`], and a key counts once
//! whatever ids it is listed under. Sigstore's eleventh root lists a key
//! under an id that is not its hash, and is followed.
//!
//! A repository that holds itself to the older rule, one id per key and
//! that the hash of it, is read with
//! [`Repository::only_hashed_key_ids`], and a file that breaks it is
//! refused as [`Kind::KeyId`].
//!
//! # What is refused
//!
//! - **A rollback**: a file older than the one that was trusted, or one
//!   that lists an older one, as [`Kind::Rollback`]. The store remembers
//!   the last, so its reads have to be [`Current`](lunarlight_store::Current):
//!   a store that answers an old read would let the old file by.
//! - **A freeze**: a file that has expired by the caller's clock, as
//!   [`Kind::Freeze`].
//! - **A mix**: a file that is not the one the file above it lists, as
//!   [`Kind::Mix`].
//! - **A file without an end**, as [`Kind::TooLong`], and more roots than
//!   are followed at a time, as [`Kind::TooManyRoots`]. The roots that were
//!   followed are kept, and the next renewal goes on from there.
//! - **Too few signatures**, as [`Kind::Signature`]. A key counts once,
//!   under however many ids it is listed.
//!
//! - **A target's path that leads elsewhere**, with an empty part, `.`,
//!   `..` or a backslash, as [`Kind::BadPath`].
//!
//! What was refused changes nothing: the store keeps the last file that was
//! trusted, and the next renewal starts from it. A signature that the
//! verifier cannot check is a refusal of its own, [`Kind::Unverifiable`],
//! and gives up nothing that is kept either.
//!
//! # What the store is trusted with
//!
//! Remembering, and nothing else. Each file that is read back is held to its
//! signatures again, and the roots are followed anew from the first one, so
//! nobody who writes to the store can have a client trust another
//! repository's file or their own.
//!
//! They can put an older state back whole, and a client then takes files as
//! old as that, as far as they have not expired. Or they can stop a client,
//! with a file that says it is a later one. So give it a store the
//! application alone writes to, and not one its users share.
//!
//! Several clients may share it, in one process or in many. What it keeps
//! never goes back, whichever of them writes first, and a renewal may end
//! after any write.
//!
//! It remembers by the address of the metadata and by who signs the timestamp
//! and the snapshot. So an application that moves to a mirror, or from
//! `http` to `https`, starts without what it saw. And one that ships a first
//! root whose signers had gone and come back before it was made finds what
//! was kept before they went.
//!
//! A renewal follows every root since the first one again, in the store.
//! Where there are many, ship a later first root with the next release.
//!
//! # Whom a target is vouched for by
//!
//! The root's own targets file, or a role it trusts with the path, however
//! deep. Sigstore's trusted root stands in the first; its keys of npm are a
//! role's.
//!
//! # What signs
//!
//! Ed25519, ECDSA on P-256 and P-384, RSA-PSS with SHA-256, SHA-384 and
//! SHA-512, and ML-DSA (TAP 21), each as far as the caller's
//! [`Verifier`](lunarlight_crypto::Verifier) checks it. A key of another
//! kind vouches for nothing. What they sign is OLPC's canonical JSON, as
//! the specification names it, and not RFC 8785's.
//!
//! # What is not here
//!
//! A repository's metadata in another form than JSON, its list of mirrors,
//! the augmentation proposals (TAPs) but the one named, and the writing of
//! a repository.
//!
//! With the `problem` feature, which is off by default, an [`Error`]
//! explains itself as a `lunarlight_problem::Problem`.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod canonical;
mod client;
mod delegations;
mod error;
mod kept;
mod key;
mod limits;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod once;
#[cfg(feature = "problem")]
mod problem;
mod renewed;
mod repository;
mod roles;
mod signed;

pub use client::Client;
pub use error::{Error, File, Kind};
pub use limits::{
    Limits, MOST_KEPT, MOST_ROLES, MOST_ROOT, MOST_ROOTS, MOST_SNAPSHOT, MOST_TARGET, MOST_TARGETS,
    MOST_TIMESTAMP,
};
pub use renewed::Renewed;
pub use repository::Repository;
pub use roles::Target;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// why the files of a repository were not taken into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
