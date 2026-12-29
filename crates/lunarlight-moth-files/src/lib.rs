//! Moth, a feature crate: a directory an application serves by its grants, for
//! a client that reads or writes one file at a time with a link it was handed.
//!
//! A bucket checks its own links, so a client of S3 or R2 passes the
//! application by. Files on a disk, or in a bucket whose service signs no
//! upload held to a size, have no such server: this is it. The application
//! makes a link with `lunarlight-files`' `GrantedLinks`, and the route checks
//! the grant in it and does what it says and nothing else.
//!
//! What is here:
//!
//! - [`AppFiles`], through which an application serves a directory,
//!   `app.serve_files("/files", Served::new(files, grants))`.
//! - [`Served`], the files, what is checked and how they are kept.
//! - [`FileRefused`], why a request was refused, by its kind.
//! - [`conformance`], the directory of the application every host is held to.
//!
//! # A file is written
//!
//! A `PUT` is answered `204` once its file is at its place, whole. Until then
//! nothing is seen of it, and whatever stops it leaves the file that was
//! there.
//!
//! - **The head first.** The grant, the `Content-Type` and the
//!   `Content-Length` are checked before a byte of the body is read.
//! - **A piece at a time.** The body is a
//!   [`BodyStream`](lunarlight_moth::BodyStream), held to the size of the
//!   grant, and each piece is written as it comes to a file beside its place
//!   (`StagedFiles`). None is held whole in memory.
//! - **Whole or not at all.** The file lands once all of it came and its
//!   SHA-256 is the grant's, where the grant names one. Else it is abandoned.
//! - **So many at once.** 8 uploads are under way at a time and 2 of them by
//!   one grant, unless [`Served::uploads_at_once`] and
//!   [`Served::uploads_by_one_grant`] say otherwise, so that a link that is
//!   shared or taken fills no disk and keeps no other out. An upload's place is
//!   free once it ended, however it did.
//!
//! A crash leaves a file half written that nobody sees. Sweep them from a
//! scheduled job with `StagedFiles::sweep`, by an age past the time of
//! [`Limits::reading`](lunarlight_moth::Limits::reading), once the files were
//! told which of them are the application's.
//!
//! # A file is read
//!
//! What a client uploaded is a stranger's, whatever it said it was. It is
//! served as `application/octet-stream` unless the application says otherwise
//! with [`Served::media`], and so that a browser does not run it on the
//! application's origin:
//!
//! | Header | Why |
//! |---|---|
//! | `Content-Disposition: attachment` | it is saved, and not shown as a page |
//! | `X-Content-Type-Options: nosniff` | it is not read as another type |
//! | `Content-Security-Policy: default-src 'none'; sandbox` | shown all the same, it runs no script and has no origin |
//! | `Cache-Control: private, no-store` | who holds the link reads it, and no cache for them |
//!
//! It is read a piece at a time (`OpenedFiles`) as its client takes it, so none
//! is held whole, and it is held to the application's
//! [`Limits::writing`](lunarlight_moth::Limits::writing): a longer one is
//! refused before its head is sent, and is read a part at a time.
//!
//! Its version is its `ETag`, and no `Last-Modified`: two versions may be of
//! one second. A `Range` is answered, and the conditions of a request are
//! weighed, `If-Range` among them, so a client whose download broke off asks for
//! the rest of the same version by its tag, or is sent the new one whole.
//!
//! A file that is changed as it is sent breaks its answer off: every byte sent
//! is of the version whose tag was, and none of two are joined.
//!
//! # A name is a stranger's
//!
//! The path of a request is decoded a segment at a time and read as a `Below`
//! that every platform takes: no `..`, no drive, no device, no control
//! character, encoded or not. One that is none is `404`. The grant is for one
//! path, so a request reaches the file it names and no other. The name written
//! in `Content-Disposition` is one segment, escaped as RFC 6266 has it. A path
//! of more than `MOST_DEPTH` segments, 16, names no file either.
//!
//! # What is refused
//!
//! | A request | Its answer |
//! |---|---|
//! | with no grant, or one forged, expired, or for another file, method or route | `403`, `file_ungranted`, which does not say which |
//! | whose `Content-Type` is not the grant's | `415`, `file_media_type` |
//! | longer than the grant takes, or than the application reads | `413`, `too_large` |
//! | of other bytes than the grant's checksum | `400`, `file_checksum` |
//! | to write one more than are written at once | `503`, `file_crowded`, with a `Retry-After` |
//! | for a file that is not there | `404`, `not_found` |
//! | whose file the platform refused | `500`, `file_failed` |
//! | for a file, or a part, longer than the application's answers may be | `500`, `file` |
//!
//! Which of the reasons for a `403` it was is in the log alone. With the
//! `problem` feature, on by default as Moth's core has it, a [`FileRefused`]
//! explains itself as a `lunarlight_problem::Problem`.
//!
//! # Hosts
//!
//! A host that streams bodies serves it: natively, on Cloudflare Workers, on
//! Spin and on Fastly Compute. AWS Lambda hands a request over whole, so an
//! application with such a route does not start there: hand its clients
//! `lunarlight-files-s3`'s `S3Links`, which S3 checks itself.
//!
//! ```
//! use std::time::Duration;
//!
//! use lunarlight_clock::SystemClock;
//! use lunarlight_crypto::SharedKey;
//! use lunarlight_files::{Below, GrantedLinks, Grants, Lifetime, SignedUploads, Upload};
//! use lunarlight_http::{Base, Plain};
//! use lunarlight_moth::{App, TestHost};
//! use lunarlight_moth_files::{AppFiles, Served};
//! use lunarlight_secret::Secret;
//! use lunarlight_testkit::FakeFiles;
//!
//! // The key signs the links and checks them: the application's secret.
//! let key = || SharedKey::new(Secret::new(vec![7; 32]));
//! let grants = || Grants::new(key().unwrap(), "files", SystemClock);
//! let base = Base::new("https://notes.example/files", Plain::Refused)?;
//! let links = GrantedLinks::new(&base, grants()?);
//!
//! let app = App::new(()).serve_files("/files", Served::new(FakeFiles::new(), grants()?))?;
//! # let host = lunarlight_testkit::answered(TestHost::start(app))?;
//! # drop((host?, links));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! A feature crate is a part an application may leave out, so it names no
//! other feature crate, builds for both wasm32 targets, and reaches no
//! runtime. Its row in the architecture table lists `http` alone.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod asked;
pub mod conformance;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod places;
#[cfg(feature = "problem")]
mod problem;
mod refused;
mod served;

pub use asked::MOST_DEPTH;
pub use refused::FileRefused;
pub use served::{AppFiles, Served};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// a refused request for a file into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
