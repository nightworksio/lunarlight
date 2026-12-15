//! The calls of pull requests and the merge queue past those `call.rs`
//! and `rest.rs` name: a pull request read in detail, those into one base
//! and those open across an owner, its reviews, label events, comments and
//! pushes, merged, brought up to date and approved, and GitLab's merge
//! trains.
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
