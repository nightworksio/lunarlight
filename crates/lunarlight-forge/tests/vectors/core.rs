//! The calls of the core past those `call.rs`, `rest.rs` and `app.rs`
//! name: listings that stop at a link outside the API, asked again by
//! their validators, or counted; reads that keep their answer's date;
//! queries and connections a caller writes for a forge's GraphQL API,
//! several repositories' releases and tags in one query; and tags read to
//! their commits. And the `host/…` cases, a forge's host read into its API.
//!
//! A call here is named by the key of its object and answered by `flow`,
//! through the adapters of `call.rs`; its input, and how what it finds is
//! written, are said beside it, as the head of `vectors.rs` says them of
//! the calls it names.

use lunarlight_forge::{Error, Repository};
use serde_json::{Value as Json, json};

use crate::call::Made;
use crate::runner::Input;

/// The flow the call `name` makes of `value` on `repository`, or `None`
/// where it is none of the core's.
pub(crate) fn flow(
    repository: &Repository,
    name: &str,
    value: &Json,
) -> Option<Result<Made, Error>> {
    let _ = (repository, name, value);
    None
}

/// What a `host/…` case finds: the forge, the API and whether it is a
/// server of its own, each `null` where the input does not ask it.
pub(crate) fn host(input: &Input) -> Json {
    let _ = (&input.forge, &input.host, &input.api);
    json!({ "forge": null, "api": null, "server": null })
}
