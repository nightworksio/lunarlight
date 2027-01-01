//! The calls of a repository's tags, milestones, deployments, variables,
//! runs, merge queue and alerts, and of an owner's repositories, packages
//! and activity, with how each item they find is written.

use lunarlight_forge::{
    Activity, Alert, AlertTool, Deployment, DeploymentState, DeploymentStatus, Error, Flow, List,
    Milestone, OwnedRepository, Owner, Package, QueueEntry, Repository, Severity, Step, Tag,
    TagTarget, Tagging, Variable, VariableOptions, Visibility, Which,
};
use lunarlight_http::{Request, Response};
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::call::{Call, Made, acted, got, listed, polled};
use crate::item::{account, info, properties, time};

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
    #[serde(default)]
    masked: bool,
    #[serde(default)]
    raw: bool,
    #[serde(default)]
    protected: bool,
}

impl Valued {
    /// How GitLab is asked to keep the variable.
    fn options(&self) -> VariableOptions {
        let mut options = VariableOptions::new();
        if self.masked {
            options = options.masked();
        }
        if self.raw {
            options = options.raw();
        }
        if self.protected {
            options = options.protected();
        }
        options
    }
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
    #[serde(default)]
    newest_first: bool,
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

/// The owner a call names, an organization or a user, on `repository`'s
/// API, where it names one.
pub(crate) fn owner(
    repository: &Repository,
    organization: Option<&str>,
    user: Option<&str>,
) -> Result<Option<Owner>, Error> {
    let api = repository.api();
    match (organization, user) {
        (Some(login), None) => api.organization(login).map(Some),
        (None, Some(login)) => api.user(login).map(Some),
        (None, None) => Ok(None),
        _ => panic!("an owner is an organization or a user"),
    }
}

/// The owner a call of an owner's names, which it must.
pub(crate) fn owner_named(
    repository: &Repository,
    organization: Option<&str>,
    user: Option<&str>,
) -> Result<Owner, Error> {
    Ok(owner(repository, organization, user)?.unwrap_or_else(|| panic!("the call names no owner")))
}

/// The owner `owned` names, which a call of an owner's names.
fn named_owner(repository: &Repository, owned: &Owned) -> Result<Owner, Error> {
    owner_named(
        repository,
        owned.organization.as_deref(),
        owned.user.as_deref(),
    )
}

pub(crate) fn rest_flow(repository: &Repository, call: Call) -> Result<Made, Error> {
    Ok(match call {
        Call::Tags {} => polled(repository.tags(), tag),
        Call::TagsNewestFirst {} => polled(repository.tags_newest_first(), tag),
        Call::Tag(name) => got(repository.tag(&name)?, tag),
        Call::CompleteTag {} => got(
            Completed {
                repository: repository.clone(),
                listing: repository.tags(),
                read: Repository::complete_tag,
                reading: None,
            },
            tag,
        ),
        Call::ConfirmTag {} => got(
            Completed {
                repository: repository.clone(),
                listing: repository.tags(),
                read: Repository::confirm_tag,
                reading: None,
            },
            tag,
        ),
        Call::Milestones(listing) => listed(
            repository.milestones(crate::call::which(&listing)),
            milestone,
        ),
        Call::Milestone(number) => got(repository.milestone(number)?, milestone),
        Call::Deployments(deployed) => listed(
            repository.deployments(deployed.environment.as_deref())?,
            deployment,
        ),
        Call::DeploymentStatuses(id) => {
            listed(repository.deployment_statuses(id)?, deployment_status)
        }
        Call::Variables {} => listed(repository.variables(), variable),
        Call::Variable(name) => got(repository.variable(&name)?, variable),
        Call::CreateVariable(valued) => {
            acted(repository.create_variable(&valued.name, &valued.value, valued.options())?)
        }
        Call::UpdateVariable(valued) => {
            acted(repository.update_variable(&valued.name, &valued.value, valued.options())?)
        }
        Call::DeleteVariable(name) => acted(repository.delete_variable(&name)?),
        Call::Rerun(id) => acted(repository.rerun(id)?),
        Call::RerunFailed(id) => acted(repository.rerun_failed(id)?),
        Call::RerunJob(id) => acted(repository.rerun_job(id)?),
        Call::Enqueue(queued) => acted(repository.enqueue(queued.number, &queued.head)?),
        Call::Dequeue(number) => acted(repository.dequeue(number)?),
        Call::Queue(branch) => listed(repository.queue(&branch)?, queue_entry),
        Call::Alerts(alerted) => {
            let tool = alerted.tool.as_deref().map(|named| {
                AlertTool::ALL
                    .into_iter()
                    .find(|tool| tool.name() == named)
                    .unwrap_or_else(|| panic!("no such tool: {named}"))
            });
            let which = which_named(alerted.which.as_deref());
            polled(repository.alerts(tool, which)?, alert)
        }
        Call::Packages(asked) => polled(
            match owner(
                repository,
                asked.organization.as_deref(),
                asked.user.as_deref(),
            )? {
                Some(owner) => owner.packages(asked.kind.as_deref())?,
                None => repository.packages(asked.kind.as_deref())?,
            },
            package,
        ),
        Call::PackageVersions(owned) => {
            let kind = owned.kind.as_deref().unwrap_or_default();
            let name = owned.name.as_deref().unwrap_or_default();
            let versions = named_owner(repository, &owned)?.package_versions(kind, name)?;
            let versions = if owned.newest_first {
                versions.newest_first()
            } else {
                versions
            };
            polled(versions, package)
        }
        Call::Activity(owned) => polled(named_owner(repository, &owned)?.activity()?, activity),
        Call::Repositories(holding) => {
            let named = Owned {
                organization: holding.organization,
                user: holding.user,
                kind: None,
                name: None,
                newest_first: false,
            };
            let held = named_owner(repository, &named)?.repositories();
            let held = if holding.subgroups {
                held.with_subgroups()
            } else {
                held
            };
            listed(held, owned_repository)
        }
        _ => panic!("a call of the rest of a repository is not this one"),
    })
}

/// The first tag of a listing, completed or confirmed by `read`.
struct Completed {
    repository: Repository,
    listing: List<Tag>,
    read: fn(&Repository, &Tag) -> Result<Option<Tagging>, Error>,
    reading: Option<Tagging>,
}

impl Flow for Completed {
    type Output = Option<Tag>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.reading = None;
        self.listing.start()
    }

    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        if let Some(reading) = &mut self.reading {
            return reading.answer(response);
        }
        let listed = match self.listing.answer(response)? {
            Step::Send(request) => return Ok(Step::Send(request)),
            Step::Done(listed) => listed.unwrap(),
        };
        let first = listed.into_items().remove(0);
        Ok(match (self.read)(&self.repository, &first)? {
            Some(mut reading) => {
                let request = reading.start();
                self.reading = Some(reading);
                Step::Send(request)
            }
            None => Step::Done(Some(first)),
        })
    }
}

fn target(target: &TagTarget) -> Json {
    let kind = match target {
        TagTarget::Commit(_) => Some("commit"),
        TagTarget::Object { kind, .. } => Some(kind.name()),
        TagTarget::Unsaid(_) => None,
    };
    json!({ "kind": kind, "id": target.id() })
}

pub(crate) fn tag(tag: &Tag) -> Json {
    json!({
        "name": tag.name(), "target": target(tag.target()), "message": tag.message(),
        "created": time(tag.created()), "committed": time(tag.committed()),
        "object": tag.object(), "unconfirmed": tag.unconfirmed(),
    })
}

pub(crate) fn milestone(milestone: &Milestone) -> Json {
    json!({
        "number": milestone.number(), "id": milestone.id(), "group": milestone.group(),
        "title": milestone.title(),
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
        "production": deployment.production(), "tier": deployment.tier(),
        "ref": deployment.reference(), "short_sha": deployment.short_sha(),
        "commit_title": deployment.commit_title(),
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
        "url": alert.url(), "repository": alert.repository(),
        "created": time(Some(alert.created())), "confirmed": time(alert.confirmed()),
        "updated": time(alert.updated()), "closed": time(alert.closed()),
    })
}

pub(crate) fn package(package: &Package) -> Json {
    json!({
        "id": package.id(), "name": package.name(), "kind": package.kind(),
        "version": package.version(), "tags": package.tags(),
        "repository": package.repository(), "repository_id": package.repository_id(),
        "linked": package.linked().map(info),
        "visibility": package.visibility().map(Visibility::name), "url": package.url(),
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
        "topics": repository.topics(), "properties": properties(repository.properties()),
        "template": repository.template(),
        "language": repository.language(), "created": time(repository.created()),
        "updated": time(repository.updated()), "pushed": time(repository.pushed()),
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
