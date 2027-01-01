//! Layer 2, engines: Sigstore's keyless signatures, verified. A release, a
//! container image or a package comes with a signature made by whoever a
//! provider of identities says it was made by, and no key to hand round.
//!
//! What is checked is a [`Bundle`], or what cosign keeps beside an image,
//! against three things the caller hands in: the [`TrustedRoot`], the
//! identity [`Expected`], and the moment. Nothing here asks anybody
//! anything, and nothing here signs.
//!
//! ```
//! use jiff::Timestamp;
//! use lunarlight_crypto::Verifier;
//! use lunarlight_sigstore::{Bundle, Check, Error, Expected, Rule, TrustedRoot};
//!
//! async fn released(
//!     verifier: &impl Verifier,
//!     root: &[u8],
//!     bundle: &[u8],
//!     file: &[u8],
//!     now: Timestamp,
//! ) -> Result<(), Error> {
//!     let expected = Expected::new(
//!         Rule::exactly("https://token.actions.githubusercontent.com"),
//!         Rule::like("https://github.com/acme/app/.github/workflows/release.yml@refs/tags/v*")?,
//!     );
//!     let root = TrustedRoot::from_json(root)?;
//!     let bundle = Bundle::from_json(bundle)?;
//!     let check = Check::new(&root, &expected, now);
//!     check.message(verifier, &bundle, file).await?;
//!     Ok(())
//! }
//! ```
//!
//! # An identity, and no default
//!
//! Anybody can have Sigstore vouch for who they are, so a bundle that is
//! merely valid says that somebody signed. An [`Expected`] is the issuer
//! that vouched and the identity it vouched for, each held to a [`Rule`],
//! word for word or by a pattern in which no `*` takes a `/`; and what
//! Fulcio says beside, a [`Claim`] at a time. No check is made without one.
//!
//! # What is asked of a bundle
//!
//! A certificate of Sigstore's holds for ten minutes, so what counts is
//! that it held when it signed, on somebody else's word. A [`Check`] takes
//! a bundle where:
//!
//! - a transparency log the root trusts holds the signature: by its
//!   checkpoint and a proof that leads to it (RFC 6962), or, of a bundle of
//!   version 0.1 and of what cosign keeps in annotations, by its signed
//!   promise;
//! - a time is known: the log's signed entry timestamp, or a timestamp of
//!   an authority's (RFC 3161), which is the only one a Rekor v2 log's
//!   entry comes with;
//! - at each time known the certificate, every one above it and the
//!   authority itself held, and so did the log's key;
//! - a certificate transparency log was handed the certificate, as its
//!   signed timestamp proves;
//! - the identity is the one expected;
//! - the log's entry is of this signature, this certificate and this
//!   content; and
//! - the signature holds.
//!
//! Everything a bundle comes with is checked, so one bad timestamp beside a
//! good one is refused. A private instance that keeps no log, or whose
//! authority hands its certificates to none, is checked by saying so:
//! [`Check::without_a_log`] and
//! [`Check::without_certificate_transparency`].
//!
//! # Less than all that is read
//!
//! Everything read here counts unless the caller says less, by name:
//! [`Check::timed_by`] whose word says when, as an authority's alone,
//! and another's is then not asked;
//! [`Check::entered_as`] which kinds of a log's entry; and
//! [`Check::written_as`] which versions of the bundle.
//!
//! # Somebody else
//!
//! A signature that holds and is somebody else's is refused, and
//! [`Error::identity`] then says whose it is, for a person to judge. Of one
//! that does not hold, or that is of another artifact than the one asked
//! about, it says nothing, since anybody can put another's certificate beside
//! a signature, or hand over what another signed of something else.
//!
//! # What was signed
//!
//! - [`Check::message`] checks a signature over bytes.
//! - [`Check::statement`] checks an attestation: an in-toto [`Statement`]
//!   in an envelope of DSSE's, whose subjects must hold the [`Artifact`]
//!   asked about. [`Statement::provenance`] reads SLSA's.
//! - [`Check::image`] checks what cosign signs of a container image. The
//!   `lunarlight-oci` crate finds the signatures and the attestations a
//!   registry keeps beside one.
//!
//! # What is read
//!
//! Bundles of version 0.1, 0.2 and 0.3; log entries `hashedrekord` 0.0.1
//! and 0.0.2, `dsse` 0.0.1 and `intoto` 0.0.2; keys on P-256 and P-384, RSA
//! and Ed25519, each as the caller's
//! [`Verifier`](lunarlight_crypto::Verifier) takes it.
//!
//! A bundle that names a key in place of a certificate is refused, since it
//! says of no identity that it signed. So is what cannot be told: another
//! entry, another version, a key on P-521.
//!
//! # The trusted root is handed in
//!
//! Sigstore publishes its root through TUF. A TUF client must remember what
//! it last saw to notice an older root handed to it again, and so has a
//! store and a network; this has neither.
//!
//! Fetch the file with one (`lunarlight-tuf`, `cosign trusted-root create`,
//! `gh attestation trusted-root`) or pin it with a release, and renew it: a
//! root that is a year old may not know the log a bundle of today is in,
//! which is then refused.
//!
//! With the `problem` feature, which is off by default, an [`Error`]
//! explains itself as a `lunarlight_problem::Problem`.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum over a number from outside says what it does at its end.
#![deny(clippy::arithmetic_side_effects)]

mod bundle;
mod check;
mod checkpoint;
mod cosign;
mod counted;
mod entry;
mod error;
mod identity;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
#[cfg(feature = "problem")]
mod problem;
mod read;
mod root;
mod sct;
mod signed;
mod statement;
#[cfg(test)]
mod testing;
mod timestamp;

pub use bundle::{Bundle, MOST_BUNDLE_BYTES, MOST_WITNESSES};
pub use check::{Attested, Check, Verified};
pub use checkpoint::{MOST_CHECKPOINT_BYTES, MOST_PROOF_HASHES};
pub use cosign::{BUNDLE_ARTIFACT, ENVELOPE, SIMPLE_SIGNING};
pub use counted::{BundleVersion, EntryKind, TimeSource};
pub use error::{Error, Kind};
pub use identity::{Claim, Expected, Identity, Rule, SubjectKind};
pub use root::{MOST_ROOT_BYTES, MOST_TRUSTED, TrustedRoot};
pub use statement::{
    Artifact, Provenance, Resource, SLSA_PROVENANCE_V0_2, SLSA_PROVENANCE_V1, Statement,
};
pub use timestamp::MOST_TOKEN_CERTIFICATES;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why a
/// signature is not taken into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
