//! Layer 3, edges, runtime adapter: the files port over a Cloudflare R2
//! bucket.
//!
//! `R2Objects` is `lunarlight-files`' `Objects` over the binding a Worker
//! has to its bucket, and `R2Files` the files port kept in it, each
//! directory a marker, as `ObjectFiles` keeps them. It exists on
//! `wasm32-unknown-unknown`, beside the JavaScript host that has the
//! binding: anywhere else this crate is empty. A program that reaches R2
//! from elsewhere speaks its S3 API, through `lunarlight-files-s3`.
//!
//! A read asks R2 for the object and reads its size before its body, so an
//! object larger than the read's bound is refused unread. A write is one
//! `put`, which R2 keeps whole or not at all.
//!
//! A file made only where none is is one `put` whose `onlyIf` states
//! `If-None-Match: *`, which R2 decides in the one call and answers with
//! nothing where an object is there. A directory made is its marker, put
//! the same way. When a file was last changed is when
//! R2 says its object was uploaded. A move is refused as unsupported, as
//! `ObjectFiles` says why.
//!
//! A directory listed, or the files below one walked, is the bucket's
//! `list` of the keys below its prefix, a thousand an answer, started
//! after a key and asked on where the bucket holds more.
//!
//! What the binding throws is refused in R2's words, unless R2 said it
//! could not answer now (its internal error, a service that is unavailable,
//! too many requests) or the connection to it was lost: that is
//! unavailable, and asking again later may pass.
//!
//! A binding does not say which bucket it reaches, so `R2Objects::new` is
//! told its name, and the cursor of a walk is bound to it: a bucket called
//! otherwise refuses the cursor.
//!
//! A file staged is R2's multipart upload, in parts of 8 MiB, one of which is
//! held at a time: nobody reads it until it lands, whole. The binding names no
//! upload nobody finished, so a sweep is refused as unsupported: R2 lets go of
//! each itself, seven days after it was begun unless the bucket's lifecycle
//! rules say otherwise.
//!
//! A file opened is a `head`, which says how long it is and its tag, and each
//! piece a `get` of a `range` of at most 1 MiB whose `onlyIf` states an
//! `If-Match` of that tag. R2 answers no body once another object is at the
//! key, and the read is refused as changed.
//!
//! A binding presigns nothing, so there is no link to one object here. A
//! Worker signs one with `lunarlight-files-s3`'s `R2Links` and the keys of
//! an R2 API token, and asks R2 nothing to do it.
//!
//! # Where its suites run
//!
//! The suites every implementation of the files port passes run over R2
//! inside workerd, under Miniflare (`just workerd`), and in Node over a
//! bucket kept in memory (`just node`), so a build with no workerd holds the
//! binding to the port too.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod binding;

#[cfg(any(test, all(target_family = "wasm", target_os = "unknown")))]
mod said;

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use binding::{R2Files, R2Objects};
