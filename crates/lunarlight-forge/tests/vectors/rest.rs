//! The calls of a repository's tags, milestones, deployments, variables,
//! runs, merge queue and alerts, and of an owner's repositories, packages
//! and activity, with how each item they find is written.

use lunarlight_forge::{
    Activity, Alert, AlertTool, Deployment, DeploymentState, DeploymentStatus, Error, Milestone,
    OwnedRepository, Owner, Package, QueueEntry, Repository, Severity, Tag, Variable, Which,
};
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::call::{Call, Flowing};
use crate::item::{account, time};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Deployed {
    environment: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Valued {
    name: String,
    value: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Queued {
    number: u64,
    head: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Alerted {
    tool: Option<String>,
    which: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Owned {
    organization: Option<String>,
    user: Option<String>,
    kind: Option<String>,
    name: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Holding {
    organization: Option<String>,
    user: Option<String>,
    #[serde(default)]
    subgroups: bool,
}

/// Which items `named` asks for: every one where it names none.
pub(crate) fn which_named(named: Option<&str>) -> Which {
    match named {
        Some("open") => Which::Open,
        None | Some("all") => Which::All,
        Some(other) => panic!("no such which: {other}"),
    }
}

/// The owner `owned` names, on `repository`'s API, where it names one.
fn owner(repository: &Repository, owned: &Owned) -> Result<Option<Owner>, Error> {
    let api = repository.api();
    match (&owned.organization, &owned.user) {
        (Some(login), None) => api.organization(login).map(Some),
        (None, Some(login)) => api.user(login).map(Some),
        (None, None) => Ok(None),
        _ => panic!("an owner is an organization or a user"),
    }
}

/// The owner `owned` names, which a call of an owner's names.
fn named_owner(repository: &Repository, owned: &Owned) -> Result<Owner, Error> {
    Ok(owner(repository, owned)?.unwrap_or_else(|| panic!("the call names no owner")))
}

pub(crate) fn rest_flow(repository: &Repository, call: Call) -> Result<Flowing, Error> {
    Ok(match call {
        Call::Tags {} => Flowing::Tags(repository.tags()),
        Call::Tag(name) => Flowing::Tag(repository.tag(&name)?),
        Call::Milestones(listing) => {
            Flowing::Milestones(repository.milestones(crate::call::which(&listing)))
        }
        Call::Milestone(number) => Flowing::Milestone(repository.milestone(number)?),
        Call::Deployments(deployed) => {
            Flowing::Deployments(repository.deployments(deployed.environment.as_deref())?)
        }
        Call::DeploymentStatuses(id) => {
            Flowing::DeploymentStatuses(repository.deployment_statuses(id)?)
        }
        Call::Variables {} => Flowing::Variables(repository.variables()),
        Call::Variable(name) => Flowing::Variable(repository.variable(&name)?),
        Call::CreateVariable(valued) => {
            Flowing::Acted(repository.create_variable(&valued.name, &valued.value)?)
        }
        Call::UpdateVariable(valued) => {
            Flowing::Acted(repository.update_variable(&valued.name, &valued.value)?)
        }
        Call::DeleteVariable(name) => Flowing::Acted(repository.delete_variable(&name)?),
        Call::Rerun(id) => Flowing::Acted(repository.rerun(id)?),
        Call::RerunFailed(id) => Flowing::Acted(repository.rerun_failed(id)?),
        Call::RerunJob(id) => Flowing::Acted(repository.rerun_job(id)?),
        Call::Enqueue(queued) => Flowing::Queued(repository.enqueue(queued.number, &queued.head)?),
        Call::Dequeue(number) => Flowing::Queued(repository.dequeue(number)?),
        Call::Queue(branch) => Flowing::Queue(repository.queue(&branch)?),
        Call::Alerts(alerted) => {
            let tool = alerted.tool.as_deref().map(|named| {
                AlertTool::ALL
                    .into_iter()
                    .find(|tool| tool.name() == named)
                    .unwrap_or_else(|| panic!("no such tool: {named}"))
            });
            let which = which_named(alerted.which.as_deref());
            Flowing::Alerts(repository.alerts(tool, which)?)
        }
        Call::Packages(asked) => Flowing::Packages(match owner(repository, &asked)? {
            Some(owner) => owner.packages(asked.kind.as_deref())?,
            None => repository.packages(asked.kind.as_deref())?,
        }),
        Call::PackageVersions(owned) => {
            let kind = owned.kind.as_deref().unwrap_or_default();
            let name = owned.name.as_deref().unwrap_or_default();
            Flowing::Packages(named_owner(repository, &owned)?.package_versions(kind, name)?)
        }
        Call::Activity(owned) => Flowing::Activity(named_owner(repository, &owned)?.activity()?),
        Call::Repositories(holding) => {
            let named = Owned {
                organization: holding.organization,
                user: holding.user,
                kind: None,
                name: None,
            };
            let listed = named_owner(repository, &named)?.repositories();
            Flowing::Repositories(if holding.subgroups {
                listed.with_subgroups()
            } else {
                listed
            })
        }
        _ => panic!("a call of the rest of a repository is not this one"),
    })
}

pub(crate) fn tag(tag: &Tag) -> Json {
    json!({
        "name": tag.name(), "commit": tag.commit(), "message": tag.message(),
        "created": time(tag.created()),
    })
}

pub(crate) fn milestone(milestone: &Milestone) -> Json {
    json!({
        "number": milestone.number(), "title": milestone.title(),
        "description": milestone.description(), "state": milestone.state().name(),
        "due": milestone.due().map(|due| due.to_string()),
        "open_issues": milestone.open_issues(), "closed_issues": milestone.closed_issues(),
        "url": milestone.url(), "created": time(milestone.created()),
        "updated": time(milestone.updated()), "closed": time(milestone.closed()),
    })
}

pub(crate) fn deployment(deployment: &Deployment) -> Json {
    json!({
        "id": deployment.id(), "environment": deployment.environment(),
        "production": deployment.production(), "ref": deployment.reference(),
        "sha": deployment.sha(), "task": deployment.task(),
        "description": deployment.description(), "creator": account(deployment.creator()),
        "state": deployment.state().map(DeploymentState::name), "said": deployment.said(),
        "environment_url": deployment.environment_url(), "log_url": deployment.log_url(),
        "created": time(deployment.created()), "updated": time(deployment.updated()),
    })
}

pub(crate) fn deployment_status(status: &DeploymentStatus) -> Json {
    json!({
        "id": status.id(), "state": status.state().name(), "said": status.said(),
        "description": status.description(), "environment_url": status.environment_url(),
        "log_url": status.log_url(), "creator": account(status.creator()),
        "created": time(status.created()),
    })
}

pub(crate) fn variable(variable: &Variable) -> Json {
    json!({
        "name": variable.name(), "value": variable.value(),
        "created": time(variable.created()), "updated": time(variable.updated()),
    })
}

pub(crate) fn alert(alert: &Alert) -> Json {
    json!({
        "tool": alert.tool().name(), "number": alert.number(), "state": alert.state().name(),
        "said": alert.said(), "severity": alert.severity().map(Severity::name),
        "rule": alert.rule(), "summary": alert.summary(), "package": alert.package(),
        "ecosystem": alert.ecosystem(), "path": alert.path(), "resolution": alert.resolution(),
        "url": alert.url(), "created": time(Some(alert.created())),
        "updated": time(alert.updated()), "closed": time(alert.closed()),
    })
}

pub(crate) fn package(package: &Package) -> Json {
    json!({
        "id": package.id(), "name": package.name(), "kind": package.kind(),
        "version": package.version(), "tags": package.tags(),
        "repository": package.repository(), "url": package.url(),
        "created": time(package.created()), "updated": time(package.updated()),
    })
}

pub(crate) fn activity(activity: &Activity) -> Json {
    json!({
        "id": activity.id(), "said": activity.said(), "action": activity.action(),
        "actor": account(activity.actor()), "repository": activity.repository(),
        "repository_id": activity.repository_id(), "ref": activity.reference(),
        "ref_kind": activity.reference_kind(), "created": time(activity.created()),
    })
}

pub(crate) fn owned_repository(repository: &OwnedRepository) -> Json {
    json!({
        "id": repository.id(), "name": repository.name(), "path": repository.path(),
        "description": repository.description(), "url": repository.url(),
        "visibility": repository.visibility().name(), "archived": repository.archived(),
        "fork": repository.fork(), "default_branch": repository.default_branch(),
        "topics": repository.topics(), "created": time(repository.created()),
        "updated": time(repository.updated()),
    })
}

pub(crate) fn queue_entry(entry: &QueueEntry) -> Json {
    json!({
        "number": entry.number(), "state": entry.state().name(), "said": entry.said(),
        "position": entry.position(), "queued": time(Some(entry.queued())),
        "estimate": entry.estimate().map(|estimate| estimate.as_secs()),
        "by": account(entry.by()), "head": entry.head(), "url": entry.url(),
    })
}
