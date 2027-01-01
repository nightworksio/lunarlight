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
//!   there is none, and with `"ended": true` told that the listing ended
//!   with the last of them. What it finds is written `"unchanged"`, or `{ "found",
//!   "whole", "validators" }`, each item written as in `pages/…` and the
//!   validators of each page read as they are given.
//! - `dated` `{ "<item>": <value> }`, a read of one item, `issue`, `pull`,
//!   `commit` or `release`, named as the call of that name names it, which
//!   keeps the `Date` its answer names. What it finds is written `{ "item",
//!   "date" }`, the item by its key as `pages/…` writes a listed one (an
//!   issue's or pull's number, a commit's sha, a release's tag) and the
//!   date as RFC 3339 in UTC, or `null` where the answer names none; or
//!   `null` where there is no such item.
//! - `counted` `{ "of" }`, a listing as `relisted` names one, read whole.
//!   What it finds is written `{ "found", "whole", "total" }`, as in
//!   `pages/…` with how many the forge said the listing holds, or `null`
//!   where it did not say.
//! - `graphql` `{ "query", "variables", "mutation", "at" }`: the query a
//!   caller writes, with its variables, a mutation where `mutation` is
//!   `true`, asked of the GraphQL API at `at` where it is given, as
//!   `Api::graphql_at` puts it. What it finds is written `{ "data",
//!   "errors", "rate_limit" }`, `data` as it was answered, or `null`; each
//!   error `{ "message", "kind", "path" }`, `null` where it has none, and
//!   its path of names and indexes; and the rate limit `{ "limit",
//!   "remaining", "used", "reset", "cost" }`, `reset` as RFC 3339 writes
//!   it, or `null` where the query did not ask it.
//! - `connection` `{ "query", "variables", "at" }`: the listing of the
//!   connection at the path `at` of the data of the query a caller writes,
//!   each node written as it was answered.
//! - `asking` `{ "method", "path", "body" }`: the one request the API is
//!   asked at `path` below it with `method`, and with `body`, JSON, where it
//!   is there. It finds the status it is answered with.
//! - `batch` `{ "members", "releases", "tags", "fields" }`: the batch of
//!   `members`, each `{ "path" }` or `{ "project" }`, asking each for its
//!   newest `releases` and `tags`, either left out for none, and `fields`,
//!   `light` or `full`, left out for `light`. What it finds is written as a
//!   list of each member's, in order, `null` where there is none, `{ "id",
//!   "url", "releases", "tags" }`, each release and tag written as
//!   `answer/…` writes one, or `{ "refused" }`, the error the forge listed
//!   of it, as a `graphql` call writes one.

use lunarlight_forge::{
    Answered, Batch, Commit, Dated, Dating, Error, Fields, Forge, Found, Issue, Listed, Member,
    Milestone, PathPart, PullRequest, Release, Relisted, Relisting, Repository, Tag, Unresolved,
    Validators, Watched, Which, api_at, api_of, container_registry_of, forge_of, is_server,
};
use lunarlight_http::{Flow, Method, Request, Response, Step};
use lunarlight_secret::SecretText;
use lunarlight_secret::withheld::Quoted;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value as Json, json};

use crate::call::{Made, listed, made};
use crate::item::time;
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
    #[serde(default)]
    ended: bool,
}

/// The flow the call `name` makes of `value` on `repository`, or `None`
/// where it is none of the core's.
pub(crate) fn flow(
    repository: &Repository,
    name: &str,
    value: &Json,
) -> Option<Result<Made, Error>> {
    Some(match name {
        "relisted" => relist(repository, &read(value)),
        "dated" => date(repository, value),
        "counted" => Ok(count(repository, &read(value))),
        "graphql" => query(repository, &read(value)),
        "connection" => connect(repository, &read(value)),
        "batch" => batch(repository, &read(value)),
        "asking" => ask(repository, &read(value)),
        _ => return None,
    })
}

/// `value`, read as the input of a call.
fn read<T: DeserializeOwned>(value: &Json) -> T {
    serde_json::from_value(value.clone()).unwrap()
}

/// `list`, asked again as `asked` says.
fn again<T>(list: lunarlight_forge::List<T>, asked: &Relist) -> Result<Relisting<T>, Error> {
    let validators = asked
        .validators
        .iter()
        .map(|given| Validators::given(given.etag.as_deref(), given.last_modified.as_deref()))
        .collect();
    let relisting = list.relisted(validators)?;
    Ok(if asked.ended {
        relisting.ended()
    } else {
        relisting
    })
}

/// The listing `asked` names, asked again by its validators.
fn relist(repository: &Repository, asked: &Relist) -> Result<Made, Error> {
    Ok(match asked.of.as_str() {
        "issues" => relisted(again(repository.issues(Which::All), asked)?, |i: &Issue| {
            json!(i.number())
        }),
        "pulls" => relisted(
            again(repository.pulls(Which::All), asked)?,
            |p: &PullRequest| json!(p.number()),
        ),
        "releases" => relisted(again(repository.releases(), asked)?, |r: &Release| {
            json!(r.tag())
        }),
        "tags" => relisted(again(repository.tags(), asked)?, |t: &Tag| json!(t.name())),
        "milestones" => relisted(
            again(repository.milestones(Which::All), asked)?,
            |m: &Milestone| json!(m.number()),
        ),
        other => panic!("no listing is relisted as {other}"),
    })
}

/// The read `value` names, keeping its answer's `Date`.
fn date(repository: &Repository, value: &Json) -> Result<Made, Error> {
    let Some((name, value)) = value.as_object().and_then(|call| call.iter().next()) else {
        panic!("a dated read names the read: {value}");
    };
    Ok(match name.as_str() {
        "issue" => dated(repository.issue(read(value))?.dated(), |i: &Issue| {
            json!(i.number())
        }),
        "pull" => dated(repository.pull(read(value))?.dated(), |p: &PullRequest| {
            json!(p.number())
        }),
        "commit" => dated(
            repository.commit(&read::<String>(value))?.dated(),
            |c: &Commit| json!(c.sha()),
        ),
        "release" => dated(
            repository.release(&read::<String>(value))?.dated(),
            |r: &Release| json!(r.tag()),
        ),
        other => panic!("no read is dated as {other}"),
    })
}

/// A read that keeps its answer's `Date`, what it finds written as a
/// `dated` call writes it, the item by `write`: for a family whose reads
/// are dated too.
pub(crate) fn dated<T: 'static>(dating: Dating<T>, write: impl Fn(&T) -> Json + 'static) -> Made {
    made(dating, move |found: &Option<Dated<T>>| match found {
        None => Json::Null,
        Some(dated) => json!({ "item": write(dated.item()), "date": time(dated.date()) }),
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Count {
    of: String,
}

/// The listing `asked` names, with how many the forge says it holds.
fn count(repository: &Repository, asked: &Count) -> Made {
    match asked.of.as_str() {
        "issues" => counted(repository.issues(Which::All), |i: &Issue| json!(i.number())),
        "pulls" => counted(repository.pulls(Which::All), |p: &PullRequest| {
            json!(p.number())
        }),
        "releases" => counted(repository.releases(), |r: &Release| json!(r.tag())),
        "tags" => counted(repository.tags(), |t: &Tag| json!(t.name())),
        "milestones" => counted(repository.milestones(Which::All), |m: &Milestone| {
            json!(m.number())
        }),
        other => panic!("no listing is counted as {other}"),
    }
}

/// A listing, what it finds written as a `counted` call writes it, each
/// item by `key`: for a family whose listings say how many they hold.
pub(crate) fn counted<T: 'static>(
    list: lunarlight_forge::List<T>,
    key: impl Fn(&T) -> Json + 'static,
) -> Made {
    made(list, move |found: &Option<Listed<T>>| match found {
        None => Json::Null,
        Some(listed) => json!({
            "found": listed.items().iter().map(&key).collect::<Vec<_>>(),
            "whole": listed.whole(),
            "total": listed.total(),
        }),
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Asked {
    query: String,
    variables: Json,
    #[serde(default)]
    mutation: bool,
    at: Option<String>,
}

/// The query `asked` names, asked of the repository's forge.
fn query(repository: &Repository, asked: &Asked) -> Result<Made, Error> {
    let mut api = repository.api().clone();
    if let Some(at) = &asked.at {
        api = api.graphql_at(at)?;
    }
    let querying = if asked.mutation {
        api.graphql_mutation(&asked.query, &asked.variables)
    } else {
        api.graphql(&asked.query, &asked.variables)
    };
    Ok(made(querying, |answered: &Answered| {
        let errors: Vec<Json> = answered.errors().iter().map(unresolved).collect();
        let rate_limit = answered.rate_limit().map(|limit| {
            json!({
                "limit": limit.limit(),
                "remaining": limit.remaining(),
                "used": limit.used(),
                "reset": limit.reset().to_string(),
                "cost": limit.cost(),
            })
        });
        json!({ "data": answered.data(), "errors": errors, "rate_limit": rate_limit })
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Connect {
    query: String,
    variables: Json,
    at: Vec<String>,
}

/// The listing of the connection `asked` names.
fn connect(repository: &Repository, asked: &Connect) -> Result<Made, Error> {
    let at: Vec<&str> = asked.at.iter().map(String::as_str).collect();
    let list = repository
        .api()
        .connection(&asked.query, &asked.variables, &at)?;
    Ok(listed(list, Json::clone))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ask {
    method: String,
    path: String,
    body: Option<Json>,
}

/// A request a caller makes of its own, as a flow of that one request.
struct Asking(Request);

impl Flow for Asking {
    type Output = u16;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.0.clone()
    }

    fn answer(&mut self, response: Response) -> Result<Step<u16>, Error> {
        Ok(Step::Done(response.status))
    }
}

/// The request `asked` names, made of the repository's API.
fn ask(repository: &Repository, asked: &Ask) -> Result<Made, Error> {
    let method = match asked.method.as_str() {
        "GET" => Method::Get,
        "POST" => Method::Post,
        "PUT" => Method::Put,
        "PATCH" => Method::Patch,
        "DELETE" => Method::Delete,
        other => panic!("no request is asked with {other}"),
    };
    let request = repository.api().asking(method, &asked.path)?;
    let request = match &asked.body {
        None => request,
        Some(body) => request
            .header("Content-Type", SecretText::plain("application/json"))
            .body(body.to_string()),
    };
    Ok(made(Asking(request), |status: &u16| json!(status)))
}

/// A member of a batch, as a case names it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Named {
    path: Option<String>,
    project: Option<u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Batched {
    members: Vec<Named>,
    #[serde(default)]
    releases: usize,
    #[serde(default)]
    tags: usize,
    fields: Option<String>,
}

/// The batch `asked` names, each member it finds written with its
/// releases and tags.
fn batch(repository: &Repository, asked: &Batched) -> Result<Made, Error> {
    let members: Vec<Member<'_>> = asked
        .members
        .iter()
        .map(|named| match (&named.path, named.project) {
            (Some(path), None) => Member::Path(path),
            (None, Some(id)) => Member::Project(id),
            _ => panic!("a member is named by its path or its project"),
        })
        .collect();
    let fields = match asked.fields.as_deref() {
        None | Some("light") => Fields::Light,
        Some("full") => Fields::Full,
        Some(other) => panic!("no batch asks the fields {other}"),
    };
    let mut batch: Batch = repository.api().batch(&members)?.fields(fields);
    if asked.releases > 0 {
        batch = batch.releases(asked.releases)?;
    }
    if asked.tags > 0 {
        batch = batch.tags(asked.tags)?;
    }
    Ok(made(batch, |found: &Vec<Found>| {
        found
            .iter()
            .map(|member| match member {
                Err(error) => json!({ "refused": unresolved(error) }),
                Ok(None) => Json::Null,
                Ok(Some(found)) => watched(found),
            })
            .collect()
    }))
}

/// A repository a batch found, its releases and tags written as `answer/…`
/// writes each.
fn watched(found: &Watched) -> Json {
    json!({
        "id": found.id(),
        "url": found.url(),
        "releases": found.releases().iter().map(crate::item::release).collect::<Vec<_>>(),
        "tags": found.tags().iter().map(crate::rest::tag).collect::<Vec<_>>(),
    })
}

/// What a query could not resolve, as a `graphql` call writes it.
fn unresolved(error: &Unresolved) -> Json {
    let path: Vec<Json> = error
        .path()
        .iter()
        .map(|part| match part {
            PathPart::Field(name) => json!(name),
            PathPart::Index(index) => json!(index),
        })
        .collect();
    json!({
        "message": error.message().map(Quoted::as_str),
        "kind": error.kind(),
        "path": path,
    })
}

/// What a `host/…` case finds: the forge `host` is, where the input names
/// a host alone; the API `forge` answers at on `host`, where it names both,
/// or for the instance below `root`, where it names `forge` and `root`;
/// or whether `api` is a server of `forge`'s own and the host of the
/// container registry beside it, where it names those. Each is `null` where
/// the input does not ask it, the forge also where the host is of no forge
/// known, and the registry also where the API does not tell it.
pub(crate) fn host(input: &Input) -> Result<Json, Error> {
    let forge = input
        .forge
        .as_deref()
        .map(|name| Forge::named(name).unwrap());
    let (forge, api, beside) = match (forge, &input.host, &input.api, &input.root) {
        (None, Some(host), None, None) => (forge_of(host).map(Forge::name), None, None),
        (Some(forge), Some(host), None, None) => (None, Some(api_of(forge, host)?), None),
        (Some(forge), None, None, Some(root)) => (None, Some(api_at(forge, root)?), None),
        (Some(forge), None, Some(api), None) => (
            None,
            None,
            Some((is_server(forge, api), container_registry_of(forge, api))),
        ),
        _ => panic!(
            "a host case names a host, a forge and a host, a forge and a root, or a forge and an API"
        ),
    };
    let (server, registry) = beside.unzip();
    Ok(json!({
        "forge": forge, "api": api, "server": server, "registry": registry.flatten(),
    }))
}
