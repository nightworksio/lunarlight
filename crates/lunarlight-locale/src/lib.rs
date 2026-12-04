//! Layer 1, values: language tags, as RFC 5646 (BCP 47) defines them.
//!
//! [`Tag`] reads one, and [`Tag::canonical`] gives the one form of the tags
//! that mean the same. [`Tag::validate`] asks the IANA registry whether its
//! subtags exist.
//!
//! The PHP and TypeScript implementations answer the same cases, in
//! `vectors/locale/`.

#![forbid(unsafe_code)]

mod canonical;
mod error;
mod registry;
mod tag;
mod validate;

pub use error::TagError;
pub use tag::Tag;
