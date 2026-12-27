//! The calls of a repository's contents past those `call.rs` and
//! `rest.rs` name: the repository read whole, milestones by id and of a
//! group, issue counts, issues in a milestone and of a group, alerts of an
//! owner, container images, a directory, and a file read raw or at a
//! reference.
//!
//! A call here is named by the key of its object and answered by `flow`,
//! through the adapters of `call.rs`; its input, and how what it finds is
//! written, are said beside it, as the head of `vectors.rs` says them of
//! the calls it names. An owner is named as `rest.rs` names one, by
//! `organization` or `user`, a login. Every listing here finds its items
//! written whole among the `found` of `pages/…`, and those a poll reads
//! back, issues and alerts, among the `found` of `poll/…`.
//!
//! - `details` `{}`. A repository read whole is written `{ "id", "name",
//!   "title", "path", "url", "visibility", "topics", "properties", "archived",
//!   "fork", "template", "default_branch", "owner_kind", "merge",
//!   "merge_trains", "pipeline_must_succeed" }`, `properties` an object of
//!   each property's values by its name, `merge` `{ "merge", "squash",
//!   "rebase", "fast_forward", "squash_option" }` and `merge_trains` `{
//!   "enabled", "enforced" }`.
//! - `milestone_by_id`: a milestone's id; `group_milestones` `{
//!   "organization", "user", "which" }`; `group_milestone` `{
//!   "organization", "user", "id" }`. A milestone is written as `rest.rs`
//!   writes one. `group_milestones_relisted` `{ "organization", "user",
//!   "validators" }` lists a group's milestones again, as `relisted` lists
//!   a repository's, and writes what it finds as `relisted` does, each
//!   milestone by its number.
//! - `issue_counts` `{ "title", "organization", "user" }`, a repository's
//!   own where it names no owner; what it finds is written `{ "open",
//!   "closed", "all" }`.
//! - `group_issues` `{ "organization", "user", "which" }`; `in_milestone`
//!   `{ "which", "milestone" }`, `milestone` the body the forge answers a
//!   milestone read by its id with. An issue is written as `call.rs` writes
//!   one, with its `project` beside.
//! - `owner_alerts` `{ "organization", "user", "tool", "which" }`. An alert
//!   is written as `rest.rs` writes one.
//! - `images` `{}`; `image_tags`: an image's id; `image_tag` `{ "image",
//!   "name" }`. An image is written `{ "id", "name", "path", "location",
//!   "tags", "created" }` and a tag `{ "name", "path", "location",
//!   "digest", "revision", "size", "created" }`.
//! - `directory` `{ "reference", "path" }`, `path` `null` for the root. An
//!   entry is written as `tree` writes one, with its `size` beside.
//! - `confirmed_tree` and `confirmed_directory` `{ "reference", "path" }`,
//!   as `directory`: a tree however deep, or one directory, found to be
//!   nothing only where nothing is there.
//! - `raw` `{ "path", "reference", "etag" }`, `reference` `null` for the
//!   default branch and `etag` `null` where the read is not conditional;
//!   what it finds is written `"unchanged"` or `{ "base64", "etag" }`.
//! - `file_at` `{ "path", "reference" }`, `reference` `null` for the
//!   default branch; a file is written as `file` writes one, with its
//!   `etag` beside.

use std::collections::BTreeMap;

use lunarlight_forge::{
    AlertTool, Confirming, Details, Entry, Error, File, Flow, Image, ImageTag, Issue, IssueCounts,
    Milestone, Owner, OwnerKind, Raw, RawRead, Repository, SquashOption, Step, Validators, Which,
};
use lunarlight_testkit::exchange::response;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value as Json, json};

use crate::call::{Made, got, listed, polled};
use crate::forge_core::relisted;
use crate::item::{entry, file, issue, time};
use crate::rest::{alert, milestone, owner, owner_named, which_named};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Nothing {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Grouped {
    organization: Option<String>,
    user: Option<String>,
    which: Option<String>,
    id: Option<u64>,
    title: Option<String>,
    tool: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Given {
    etag: Option<String>,
    last_modified: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GroupRelist {
    organization: Option<String>,
    user: Option<String>,
    validators: Vec<Given>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InMilestone {
    which: Option<String>,
    milestone: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tagged {
    image: u64,
    name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Placed {
    path: Option<String>,
    reference: Option<String>,
    #[serde(default)]
    etag: Option<String>,
}

/// The flow `confirming` makes of the reference and the path `value` names,
/// each entry it finds written with its size.
fn confirmed(
    value: &Json,
    confirming: impl FnOnce(&str, Option<&str>) -> Result<Confirming, Error>,
) -> Result<Made, Error> {
    let asked: Placed = read(value);
    let reference = asked.reference.unwrap_or_default();
    confirming(&reference, asked.path.as_deref()).map(|flow| listed(flow, sized))
}

/// The flow the call `name` makes of `value` on `repository`, or `None`
/// where it is none of this family's.
pub(crate) fn flow(
    repository: &Repository,
    name: &str,
    value: &Json,
) -> Option<Result<Made, Error>> {
    Some(match name {
        "details" => {
            let Nothing {} = read(value);
            Ok(got(repository.details(), details))
        }
        "milestone_by_id" => repository
            .milestone_by_id(read(value))
            .map(|flow| got(flow, milestone)),
        "group_milestones" => grouped(repository, value, |owner, asked| {
            Ok(listed(
                owner.milestones(which_named(asked.which.as_deref()))?,
                milestone,
            ))
        }),
        "group_milestone" => grouped(repository, value, |owner, asked| {
            let id = asked
                .id
                .unwrap_or_else(|| panic!("the call names no milestone"));
            Ok(got(owner.milestone(id)?, milestone))
        }),
        "group_milestones_relisted" => group_relisted(repository, read(value)),
        "issue_counts" => {
            let asked: Grouped = read(value);
            let title = asked.title.clone().unwrap_or_default();
            match owner(
                repository,
                asked.organization.as_deref(),
                asked.user.as_deref(),
            ) {
                Ok(Some(owner)) => owner.issue_counts(&title),
                Ok(None) => repository.issue_counts(&title),
                Err(error) => Err(error),
            }
            .map(|flow| got(flow, counts))
        }
        "group_issues" => grouped(repository, value, |owner, asked| {
            Ok(polled(
                owner.issues(which_named(asked.which.as_deref()))?,
                projected,
            ))
        }),
        "in_milestone" => in_milestone(repository, &read(value)),
        "owner_alerts" => grouped(repository, value, |owner, asked| {
            let tool = asked.tool.as_deref().map(tool_named);
            let which = which_named(asked.which.as_deref());
            Ok(polled(owner.alerts(tool, which)?, alert))
        }),
        "images" => {
            let Nothing {} = read(value);
            repository.images().map(|list| listed(list, image))
        }
        "image_tags" => repository
            .image_tags(read(value))
            .map(|list| listed(list, image_tag)),
        "image_tag" => {
            let asked: Tagged = read(value);
            repository
                .image_tag(asked.image, &asked.name)
                .map(|flow| got(flow, image_tag))
        }
        "directory" => {
            let asked: Placed = read(value);
            let reference = asked.reference.unwrap_or_default();
            repository
                .directory(&reference, asked.path.as_deref())
                .map(|list| listed(list, sized))
        }
        "confirmed_tree" => confirmed(value, |reference, path| {
            repository.confirmed_tree(reference, path)
        }),
        "confirmed_directory" => confirmed(value, |reference, path| {
            repository.confirmed_directory(reference, path)
        }),
        "raw" => {
            let asked: Placed = read(value);
            let path = asked.path.unwrap_or_default();
            repository
                .raw(&path, asked.reference.as_deref())
                .map(|flow| match &asked.etag {
                    Some(etag) => got(flow.conditional(etag), reread),
                    None => got(flow, raw),
                })
        }
        "file_at" => {
            let asked: Placed = read(value);
            let path = asked.path.unwrap_or_default();
            repository
                .file_at(&path, asked.reference.as_deref())
                .map(|flow| got(flow, tagged_file))
        }
        _ => return None,
    })
}

/// `value`, read as the input of a call.
fn read<T: DeserializeOwned>(value: &Json) -> T {
    serde_json::from_value(value.clone()).unwrap()
}

/// The call `make` makes of the owner `value` names.
fn grouped(
    repository: &Repository,
    value: &Json,
    make: impl FnOnce(&Owner, &Grouped) -> Result<Made, Error>,
) -> Result<Made, Error> {
    let asked: Grouped = read(value);
    let owner = owner_named(
        repository,
        asked.organization.as_deref(),
        asked.user.as_deref(),
    )?;
    make(&owner, &asked)
}

/// The alert tool named `named`.
fn tool_named(named: &str) -> AlertTool {
    AlertTool::ALL
        .into_iter()
        .find(|tool| tool.name() == named)
        .unwrap_or_else(|| panic!("no such tool: {named}"))
}

/// A group's milestones, listed again by the validators `asked` gives.
fn group_relisted(repository: &Repository, asked: GroupRelist) -> Result<Made, Error> {
    let named = Grouped {
        organization: asked.organization,
        user: asked.user,
        which: None,
        id: None,
        title: None,
        tool: None,
    };
    let owner = owner_named(
        repository,
        named.organization.as_deref(),
        named.user.as_deref(),
    )?;
    let validators = asked
        .validators
        .iter()
        .map(|given| Validators::given(given.etag.as_deref(), given.last_modified.as_deref()))
        .collect();
    let relisting = owner.milestones(Which::All)?.relisted(validators)?;
    Ok(relisted(relisting, |found: &Milestone| {
        json!(found.number())
    }))
}

/// The issues in the milestone `asked` gives the forge's answer of.
fn in_milestone(repository: &Repository, asked: &InMilestone) -> Result<Made, Error> {
    let mut reading = repository.milestone_by_id(1)?;
    reading.start();
    let Step::Done(Some(read)) = reading.answer(response(200, &[], &asked.milestone))? else {
        panic!("the milestone given is not one");
    };
    let issues = repository
        .issues(which_named(asked.which.as_deref()))
        .in_milestone(&read);
    Ok(polled(issues, projected))
}

fn details(details: &Details) -> Json {
    let properties: BTreeMap<&str, &[String]> = details
        .properties()
        .iter()
        .map(|(name, values)| (name.as_str(), values.as_slice()))
        .collect();
    let merge = details.merge();
    json!({
        "id": details.id(), "name": details.name(), "title": details.title(),
        "path": details.path(),
        "url": details.url(), "visibility": details.visibility().name(),
        "topics": details.topics(), "properties": properties,
        "archived": details.archived(), "fork": details.fork(),
        "template": details.template(), "default_branch": details.default_branch(),
        "owner_kind": details.owner_kind().map(OwnerKind::name),
        "merge": {
            "merge": merge.merge(), "squash": merge.squash(), "rebase": merge.rebase(),
            "fast_forward": merge.fast_forward(),
            "squash_option": merge.squash_option().map(SquashOption::name),
        },
        "merge_trains": details.merge_trains().map(|trains| json!({
            "enabled": trains.enabled(), "enforced": trains.enforced(),
        })),
        "pipeline_must_succeed": details.pipeline_must_succeed(),
    })
}

fn counts(counts: &IssueCounts) -> Json {
    json!({ "open": counts.open(), "closed": counts.closed(), "all": counts.all() })
}

/// An issue, as `call.rs` writes one, with its project beside.
fn projected(found: &Issue) -> Json {
    let mut written = issue(found);
    if let Some(fields) = written.as_object_mut() {
        fields.insert("project".to_owned(), json!(found.project()));
    }
    written
}

fn image(image: &Image) -> Json {
    json!({
        "id": image.id(), "name": image.name(), "path": image.path(),
        "location": image.location(), "tags": image.tags(), "created": time(image.created()),
    })
}

fn image_tag(tag: &ImageTag) -> Json {
    json!({
        "name": tag.name(), "path": tag.path(), "location": tag.location(),
        "digest": tag.digest(), "revision": tag.revision(), "size": tag.size(),
        "created": time(tag.created()),
    })
}

/// An entry, as `tree` writes one, with its size beside.
fn sized(found: &Entry) -> Json {
    let mut written = entry(found);
    if let Some(fields) = written.as_object_mut() {
        fields.insert("size".to_owned(), json!(found.size()));
    }
    written
}

fn raw(read: &Raw) -> Json {
    json!({
        "base64": lunarlight_encoding::encode_base64(read.content()),
        "etag": read.etag(),
    })
}

fn reread(read: &RawRead) -> Json {
    match read {
        RawRead::Unchanged => json!("unchanged"),
        RawRead::Read(read) => raw(read),
    }
}

/// A file, as `file` writes one, with its etag beside.
fn tagged_file(found: &File) -> Json {
    let mut written = file(found);
    if let Some(fields) = written.as_object_mut() {
        fields.insert("etag".to_owned(), json!(found.etag()));
    }
    written
}
