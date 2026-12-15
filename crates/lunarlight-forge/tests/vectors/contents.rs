//! The calls of a repository's contents past those `call.rs` and
//! `rest.rs` name: the repository read whole, milestones by id and of a
//! group, issue counts, issues in a milestone, alerts of an owner, packages
//! and container images, a directory, and a file read raw or at a
//! reference.
//!
//! A call here is named by the key of its object and answered by `flow`,
//! through the adapters of `call.rs`; its input, and how what it finds is
//! written, are said beside it, as the head of `vectors.rs` says them of
//! the calls it names.

use lunarlight_forge::{Error, Repository};
use serde_json::Value as Json;

use crate::call::Made;

/// The flow the call `name` makes of `value` on `repository`, or `None`
/// where it is none of this family's.
pub(crate) fn flow(
    repository: &Repository,
    name: &str,
    value: &Json,
) -> Option<Result<Made, Error>> {
    let _ = (repository, name, value);
    None
}
