//! The calls a case names, the flow each makes, and how a flow is driven.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use lunarlight_forge::{
    Acting, Activity, Alert, Branch, Change, Checking, Comment, Commit, Committing, Create,
    Deployment, DeploymentStatus, Entry, Error, Finding, Flow, Get, InstallationToken, Issue,
    Keeping, List, Listed, Milestone, Narrowing, NewIssue, NewPull, NewRelease, On,
    OwnedRepository, Package, PullRequest, QueueEntry, Queueing, ReadFile, Release, Repository,
    Requiring, Revision, Revoking, Tag, Tagging, Variable, Which,
};
use lunarlight_http::{Request, Response};
use lunarlight_testkit::exchange;
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::app::{Installing, Minting, app_flow, installation, token};
use crate::item::{
    branch, check, comment, commit, committed, entry, file, issue, kept, pull, release, required,
};
use crate::rest::{
    Alerted, Deployed, Holding, Owned, Queued, Valued, activity, alert, deployment,
    deployment_status, milestone, owned_repository, package, queue_entry, rest_flow, tag, variable,
};

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(crate) struct Listing {
    which: Option<String>,
    since: Option<String>,
    reference: Option<String>,
    #[serde(default)]
    without_confidential: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Opened {
    title: Option<String>,
    head: Option<String>,
    base: Option<String>,
    tag: Option<String>,
    target: Option<String>,
    name: Option<String>,
    body: Option<String>,
    #[serde(default)]
    labels: Vec<String>,
    #[serde(default)]
    label_ids: Vec<u64>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Commented {
    number: u64,
    body: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Placed {
    branch: String,
    path: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Made {
    name: String,
    from: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Treed {
    reference: String,
    path: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Keep {
    issue: Option<u64>,
    pull: Option<u64>,
    marker: String,
    body: String,
    by: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Changing {
    branch: String,
    message: String,
    files: Vec<Changed>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Changed {
    create: Option<String>,
    update: Option<String>,
    delete: Option<String>,
    content: Option<String>,
    base64: Option<String>,
    revision: Option<String>,
}

impl Changed {
    fn bytes(&self) -> Vec<u8> {
        match (&self.content, &self.base64) {
            (Some(text), _) => text.clone().into_bytes(),
            (None, Some(text)) => STANDARD.decode(text).unwrap(),
            (None, None) => Vec::new(),
        }
    }

    fn revision(&self) -> Revision {
        Revision::new(self.revision.clone().unwrap_or_default())
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
pub(crate) enum Call {
    Issues(Listing),
    Pulls(Listing),
    Commits(Listing),
    Releases {},
    Issue(u64),
    Pull(u64),
    Commit(String),
    Release(String),
    OpenIssue(Opened),
    OpenPull(Opened),
    Publish(Opened),
    CommentOnIssue(Commented),
    CommentOnPull(Commented),
    File(Placed),
    CommitFiles(Changing),
    Branch(String),
    CreateBranch(Made),
    Tree(Treed),
    Checks(String),
    RequiredChecks(String),
    KeepComment(Keep),
    Installation(Installing),
    InstallationToken(Minting),
    RevokeInstallationToken {},
    Tags {},
    Tag(String),
    Milestones(Listing),
    Milestone(u64),
    Deployments(Deployed),
    DeploymentStatuses(u64),
    Variables {},
    Variable(String),
    CreateVariable(Valued),
    UpdateVariable(Valued),
    DeleteVariable(String),
    Rerun(u64),
    RerunFailed(u64),
    RerunJob(u64),
    Enqueue(Queued),
    Dequeue(u64),
    Queue(String),
    Alerts(Alerted),
    Packages(Owned),
    PackageVersions(Owned),
    Activity(Owned),
    Repositories(Holding),
}

/// A flow of any call.
pub(crate) enum Flowing {
    Issues(List<Issue>),
    Pulls(List<PullRequest>),
    Commits(List<Commit>),
    Releases(List<Release>),
    Issue(Get<Issue>),
    Pull(Get<PullRequest>),
    Commit(Get<Commit>),
    Release(Get<Release>),
    Opened(Create<Issue>),
    Pulled(Create<PullRequest>),
    Published(Create<Release>),
    Comment(Create<Comment>),
    File(ReadFile),
    Committing(Committing),
    Branch(Get<Branch>),
    Branched(Create<Branch>),
    Tree(List<Entry>),
    Checks(Checking),
    Required(Requiring),
    Kept(Keeping),
    Installation(Finding),
    Minted(Create<InstallationToken>, Narrowing),
    Revoked(Revoking),
    Tags(List<Tag>),
    Tag(Tagging),
    Milestones(List<Milestone>),
    Milestone(Get<Milestone>),
    Deployments(List<Deployment>),
    DeploymentStatuses(List<DeploymentStatus>),
    Variables(List<Variable>),
    Variable(Get<Variable>),
    Acted(Acting),
    Queued(Queueing),
    Queue(List<QueueEntry>),
    Alerts(List<Alert>),
    Packages(List<Package>),
    Activity(List<Activity>),
    Repositories(List<OwnedRepository>),
}

pub(crate) fn text(text: Option<&String>) -> &str {
    text.map_or("", String::as_str)
}

pub(crate) fn which(listing: &Listing) -> Which {
    match listing.which.as_deref() {
        Some("open") => Which::Open,
        None | Some("all") => Which::All,
        Some(other) => panic!("no such which: {other}"),
    }
}

/// The release a `publish` vector asks for.
fn new_release(opened: &Opened) -> NewRelease {
    let mut release = NewRelease::new(text(opened.tag.as_ref()));
    if let Some(target) = &opened.target {
        release = release.target(target);
    }
    if let Some(name) = &opened.name {
        release = release.name(name);
    }
    if let Some(body) = &opened.body {
        release = release.body(body);
    }
    if opened.draft {
        release = release.draft();
    }
    if opened.prerelease {
        release = release.prerelease();
    }
    release
}

pub(crate) fn flow(repository: &Repository, call: Call) -> Result<Flowing, Error> {
    Ok(match call {
        Call::Issues(listing) => {
            let mut list = repository.issues(which(&listing));
            if listing.without_confidential {
                list = list.without_confidential();
            }
            Flowing::Issues(match &listing.since {
                Some(since) => list.since(since.parse::<Timestamp>().unwrap()),
                None => list,
            })
        }
        Call::Pulls(listing) => Flowing::Pulls(repository.pulls(which(&listing))),
        Call::Commits(listing) => {
            Flowing::Commits(repository.commits(listing.reference.as_deref())?)
        }
        Call::Releases {} => Flowing::Releases(repository.releases()),
        Call::Issue(number) => Flowing::Issue(repository.issue(number)?),
        Call::Pull(number) => Flowing::Pull(repository.pull(number)?),
        Call::Commit(sha) => Flowing::Commit(repository.commit(&sha)?),
        Call::Release(tag) => Flowing::Release(repository.release(&tag)?),
        Call::OpenIssue(opened) => {
            let mut issue = NewIssue::new(text(opened.title.as_ref()))
                .labels(&opened.labels)
                .label_ids(opened.label_ids.iter().copied());
            if let Some(body) = &opened.body {
                issue = issue.body(body);
            }
            Flowing::Opened(repository.open_issue(&issue)?)
        }
        Call::OpenPull(opened) => {
            let mut pull = NewPull::new(
                text(opened.title.as_ref()),
                text(opened.head.as_ref()),
                text(opened.base.as_ref()),
            );
            if let Some(body) = &opened.body {
                pull = pull.body(body);
            }
            if opened.draft {
                pull = pull.draft();
            }
            Flowing::Pulled(repository.open_pull(&pull)?)
        }
        Call::Publish(opened) => Flowing::Published(repository.publish(&new_release(&opened))?),
        Call::CommentOnIssue(said) => {
            Flowing::Comment(repository.comment_on_issue(said.number, &said.body)?)
        }
        Call::CommentOnPull(said) => {
            Flowing::Comment(repository.comment_on_pull(said.number, &said.body)?)
        }
        Call::File(placed) => Flowing::File(repository.file(&placed.branch, &placed.path)?),
        Call::CommitFiles(changing) => {
            let change =
                changing
                    .files
                    .iter()
                    .fold(Change::new(&changing.message), |change, file| {
                        match (&file.create, &file.update, &file.delete) {
                            (Some(path), None, None) => change.create(path, file.bytes()),
                            (None, Some(path), None) => {
                                change.update(path, file.bytes(), file.revision())
                            }
                            (None, None, Some(path)) => change.delete(path, file.revision()),
                            _ => panic!("a file is created, updated or deleted"),
                        }
                    });
            Flowing::Committing(repository.commit_files(&changing.branch, &change)?)
        }
        Call::Branch(name) => Flowing::Branch(repository.branch(&name)?),
        Call::CreateBranch(made) => {
            Flowing::Branched(repository.create_branch(&made.name, &made.from)?)
        }
        Call::Tree(treed) => {
            Flowing::Tree(repository.tree(&treed.reference, treed.path.as_deref())?)
        }
        Call::Checks(sha) => Flowing::Checks(repository.checks(&sha)?),
        Call::RequiredChecks(name) => Flowing::Required(repository.required_checks(&name)?),
        Call::KeepComment(keep) => Flowing::Kept(keeping(repository, &keep)?),
        app @ (Call::Installation(_)
        | Call::InstallationToken(_)
        | Call::RevokeInstallationToken {}) => app_flow(repository.api(), app)?,
        rest => rest_flow(repository, rest)?,
    })
}
pub(crate) fn keeping(repository: &Repository, keep: &Keep) -> Result<Keeping, Error> {
    let on = match (keep.issue, keep.pull) {
        (Some(number), None) => On::Issue(number),
        (None, Some(number)) => On::Pull(number),
        _ => panic!("a comment is kept on an issue or a pull request"),
    };
    repository.keep_comment(on, &keep.by, &keep.marker, &keep.body)
}
pub(crate) fn url(request: &Request) -> String {
    request.url.expose().to_string()
}

/// A request as a `flow/…` case writes it.
pub(crate) fn asked_json(request: &Request) -> Json {
    let body: Json = match request.body.as_slice() {
        [] => Json::Null,
        body => serde_json::from_slice(body).unwrap(),
    };
    json!({ "method": request.method.as_str(), "url": url(request), "body": body })
}

/// What `flow` makes of `answers`, written by `write`, and each request
/// it asked for.
pub(crate) fn driven<F: Flow<Error = Error>>(
    mut flow: F,
    answers: Vec<Response>,
    write: impl Fn(F::Output) -> Json,
) -> (Result<Json, Error>, Vec<Request>) {
    let ran = exchange::driven(&mut flow, &mut answers.into_iter());
    let Some(came) = ran.came else {
        let urls: Vec<String> = ran.sent.iter().map(url).collect();
        panic!("the flow asked for more than was answered: {urls:?}");
    };
    (came.map(write), ran.sent)
}

pub(crate) fn one<T>(write: fn(&T) -> Json) -> impl Fn(Option<T>) -> Json {
    move |found| found.as_ref().map_or(Json::Null, write)
}

pub(crate) fn listed<T>(key: fn(&T) -> Json) -> impl Fn(Option<Listed<T>>) -> Json {
    move |found| match found {
        None => json!({ "found": null, "whole": null }),
        Some(listed) => json!({
            "found": listed.items().iter().map(key).collect::<Vec<_>>(),
            "whole": listed.whole(),
        }),
    }
}

impl Flowing {
    pub(crate) fn first(&mut self) -> Request {
        match self {
            Self::Issues(flow) => flow.start(),
            Self::Pulls(flow) => flow.start(),
            Self::Commits(flow) => flow.start(),
            Self::Releases(flow) => flow.start(),
            Self::Issue(flow) => flow.start(),
            Self::Pull(flow) => flow.start(),
            Self::Commit(flow) => flow.start(),
            Self::Release(flow) => flow.start(),
            Self::Opened(flow) => flow.start(),
            Self::Pulled(flow) => flow.start(),
            Self::Published(flow) => flow.start(),
            Self::Comment(flow) => flow.start(),
            Self::File(flow) => flow.start(),
            Self::Committing(flow) => flow.start(),
            Self::Branch(flow) => flow.start(),
            Self::Branched(flow) => flow.start(),
            Self::Tree(flow) => flow.start(),
            Self::Checks(flow) => flow.start(),
            Self::Required(flow) => flow.start(),
            Self::Kept(flow) => flow.start(),
            Self::Installation(flow) => flow.start(),
            Self::Minted(flow, _) => flow.start(),
            Self::Revoked(flow) => flow.start(),
            Self::Tags(flow) => flow.start(),
            Self::Tag(flow) => flow.start(),
            Self::Milestones(flow) => flow.start(),
            Self::Milestone(flow) => flow.start(),
            Self::Deployments(flow) => flow.start(),
            Self::DeploymentStatuses(flow) => flow.start(),
            Self::Variables(flow) => flow.start(),
            Self::Variable(flow) => flow.start(),
            Self::Acted(flow) => flow.start(),
            Self::Queued(flow) => flow.start(),
            Self::Queue(flow) => flow.start(),
            Self::Alerts(flow) => flow.start(),
            Self::Packages(flow) => flow.start(),
            Self::Activity(flow) => flow.start(),
            Self::Repositories(flow) => flow.start(),
        }
    }

    pub(crate) fn driven(self, answers: Vec<Response>) -> (Result<Json, Error>, Vec<Request>) {
        match self {
            Self::Issues(flow) => driven(flow, answers, listed(|i: &Issue| json!(i.number()))),
            Self::Pulls(flow) => driven(flow, answers, listed(|p: &PullRequest| json!(p.number()))),
            Self::Commits(flow) => driven(flow, answers, listed(|c: &Commit| json!(c.sha()))),
            Self::Releases(flow) => driven(flow, answers, listed(|r: &Release| json!(r.tag()))),
            Self::Issue(flow) => driven(flow, answers, one(issue)),
            Self::Pull(flow) => driven(flow, answers, one(pull)),
            Self::Commit(flow) => driven(flow, answers, one(commit)),
            Self::Release(flow) => driven(flow, answers, one(release)),
            Self::Opened(flow) => driven(flow, answers, |found| issue(&found)),
            Self::Pulled(flow) => driven(flow, answers, |found| pull(&found)),
            Self::Published(flow) => driven(flow, answers, |found| release(&found)),
            Self::Comment(flow) => driven(flow, answers, |found| comment(&found)),
            Self::File(flow) => driven(flow, answers, one(file)),
            Self::Committing(flow) => driven(flow, answers, |found| committed(&found)),
            Self::Branch(flow) => driven(flow, answers, one(branch)),
            Self::Branched(flow) => driven(flow, answers, |found| branch(&found)),
            Self::Tree(flow) => driven(flow, answers, listed(entry)),
            Self::Checks(flow) => driven(flow, answers, listed(check)),
            Self::Required(flow) => driven(flow, answers, one(required)),
            Self::Kept(flow) => driven(flow, answers, one(kept)),
            Self::Installation(flow) => driven(flow, answers, one(installation)),
            Self::Minted(flow, narrowing) => {
                driven(flow, answers, move |found| token(&found, &narrowing))
            }
            Self::Revoked(flow) => driven(flow, answers, |()| Json::Null),
            Self::Tags(flow) => driven(flow, answers, listed(tag)),
            Self::Tag(flow) => driven(flow, answers, one(tag)),
            Self::Milestones(flow) => driven(flow, answers, listed(milestone)),
            Self::Milestone(flow) => driven(flow, answers, one(milestone)),
            Self::Deployments(flow) => driven(flow, answers, listed(deployment)),
            Self::DeploymentStatuses(flow) => driven(flow, answers, listed(deployment_status)),
            Self::Variables(flow) => driven(flow, answers, listed(variable)),
            Self::Variable(flow) => driven(flow, answers, one(variable)),
            Self::Acted(flow) => driven(flow, answers, |()| Json::Null),
            Self::Queued(flow) => driven(flow, answers, |()| Json::Null),
            Self::Queue(flow) => driven(flow, answers, listed(queue_entry)),
            Self::Alerts(flow) => driven(flow, answers, listed(alert)),
            Self::Packages(flow) => driven(flow, answers, listed(package)),
            Self::Activity(flow) => driven(flow, answers, listed(activity)),
            Self::Repositories(flow) => driven(flow, answers, listed(owned_repository)),
        }
    }
}
