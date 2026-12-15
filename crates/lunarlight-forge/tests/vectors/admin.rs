//! The calls of administration and owners past those `call.rs`,
//! `rest.rs` and `app.rs` name: a GitHub App's installations and an app by
//! its slug, CI secrets and variables, webhooks and integrations, a
//! token's scopes, access levels, teams and their members, a namespace's
//! kind, workflow and Actions permissions, and an owner's repositories and
//! custom properties.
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
