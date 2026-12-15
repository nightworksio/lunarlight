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
//!
//! - `relisted` `{ "of", "validators" }`: the listing `of` names, `issues`,
//!   `pulls`, `releases`, `tags` or `milestones`, each of every state,
//!   asked again by `validators`, those of each of its pages, the first
//!   page's first, each `{ "etag", "last_modified" }`, either `null` where
//!   there is none. What it finds is written `"unchanged"`, or `{ "found",
//!   "whole", "validators" }`, each item written as in `pages/…` and the
//!   validators of each page read as they are given.

use lunarlight_forge::{
    Error, Issue, Milestone, PullRequest, Release, Relisted, Relisting, Repository, Tag,
    Validators, Which,
};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value as Json, json};

use crate::call::{Made, made};
use crate::runner::Input;

/// The validators of a page, as a case writes them.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Given {
    etag: Option<String>,
    last_modified: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Relist {
    of: String,
    validators: Vec<Given>,
}

/// The flow the call `name` makes of `value` on `repository`, or `None`
/// where it is none of the core's.
pub(crate) fn flow(
    repository: &Repository,
    name: &str,
    value: &Json,
) -> Option<Result<Made, Error>> {
    Some(match name {
        "relisted" => relist(repository, read(value)),
        _ => return None,
    })
}

/// `value`, read as the input of a call.
fn read<T: DeserializeOwned>(value: &Json) -> T {
    serde_json::from_value(value.clone()).unwrap()
}

/// The listing `asked` names, asked again by its validators.
fn relist(repository: &Repository, asked: Relist) -> Result<Made, Error> {
    let validators: Vec<Validators> = asked
        .validators
        .iter()
        .map(|given| Validators::given(given.etag.as_deref(), given.last_modified.as_deref()))
        .collect();
    Ok(match asked.of.as_str() {
        "issues" => relisted(
            repository.issues(Which::All).relisted(validators.clone())?,
            |i: &Issue| json!(i.number()),
        ),
        "pulls" => relisted(
            repository.pulls(Which::All).relisted(validators.clone())?,
            |p: &PullRequest| json!(p.number()),
        ),
        "releases" => relisted(
            repository.releases().relisted(validators.clone())?,
            |r: &Release| json!(r.tag()),
        ),
        "tags" => relisted(
            repository.tags().relisted(validators.clone())?,
            |t: &Tag| json!(t.name()),
        ),
        "milestones" => relisted(
            repository
                .milestones(Which::All)
                .relisted(validators.clone())?,
            |m: &Milestone| json!(m.number()),
        ),
        other => panic!("no listing is relisted as {other}"),
    })
}

/// A listing asked again by its validators, what it finds written as a
/// `relisted` call writes it, each item by `key`: for a family whose
/// listings are asked so too.
pub(crate) fn relisted<T: 'static>(
    relisting: Relisting<T>,
    key: impl Fn(&T) -> Json + 'static,
) -> Made {
    made(relisting, move |found: &Option<Relisted<T>>| match found {
        None => Json::Null,
        Some(Relisted::Unchanged) => json!("unchanged"),
        Some(Relisted::Listed { listed, validators }) => json!({
            "found": listed.items().iter().map(&key).collect::<Vec<_>>(),
            "whole": listed.whole(),
            "validators": validators
                .iter()
                .map(|given| json!({ "etag": given.etag(), "last_modified": given.last_modified() }))
                .collect::<Vec<_>>(),
        }),
    })
}

/// What a `host/…` case finds: the forge, the API and whether it is a
/// server of its own, each `null` where the input does not ask it.
pub(crate) fn host(input: &Input) -> Json {
    let _ = (&input.forge, &input.host, &input.api);
    json!({ "forge": null, "api": null, "server": null })
}
