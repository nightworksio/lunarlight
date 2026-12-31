//! The calls a case names, the flow each makes, and how a flow is driven.
//!
//! A call this file does not name is a family's: `core.rs`, `pulls.rs`,
//! `ci.rs`, `contents.rs` and `admin.rs` are asked in turn, each through
//! its `flow`, which makes a [`Made`] of the calls it answers, and `None`
//! of any other. A family writes its flow through the adapters here, each
//! of which writes what the flow finds as the case's kind expects it:
//! [`listed`], [`got`], [`made`] and [`acted`], and [`polled`] for a
//! listing a poll reads back.

use std::cell::RefCell;
use std::rc::Rc;

use jiff::Timestamp;
use lunarlight_encoding::decode_base64;
use lunarlight_forge::{
    Author, Change, Comment, Commit, Cursor, Error, FileAt, Files, Flow, Go, Issue, Judged,
    Keeping, List, Listed, NewIssue, NewPull, NewRelease, On, Pollable, Polled, PullEdit,
    PullRequest, Release, Repository, Revision, Sought, Step, Wanted, Which, WriteError,
};
use lunarlight_http::{Request, Response};
use lunarlight_testkit::exchange;
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::app::{Installing, Minting, app_flow};
use crate::item::{
    branch, check, comment, commit, committed, ensured, entry, file, issue, kept, pull, read,
    release, required, texts,
};
use crate::rest::{Alerted, Deployed, Holding, Owned, Queued, Valued, rest_flow};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Several {
    reference: String,
    paths: Vec<String>,
}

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
pub(crate) struct Traced {
    reference: String,
    path: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct At {
    reference: String,
    path: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Edited {
    number: u64,
    title: Option<String>,
    body: Option<String>,
    base: Option<String>,
}

impl Edited {
    fn edit(&self) -> PullEdit {
        let mut edit = PullEdit::new();
        if let Some(title) = &self.title {
            edit = edit.title(title);
        }
        if let Some(body) = &self.body {
            edit = edit.body(body);
        }
        if let Some(base) = &self.base {
            edit = edit.base(base);
        }
        edit
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Branching {
    name: String,
    from: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Moving {
    name: String,
    to: String,
    #[serde(default)]
    force: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Swapping {
    name: String,
    from: String,
    to: String,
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
    author: Option<Person>,
    committer: Option<Person>,
}

/// Who a commit names: `{ "name", "email" }`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Person {
    name: String,
    email: String,
}

impl Person {
    fn author(&self) -> Author {
        Author::new(&self.name, &self.email)
    }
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

impl Changing {
    /// The change the case names.
    fn change(&self) -> Change {
        let mut change = Change::new(&self.message);
        if let Some(author) = &self.author {
            change = change.by(author.author());
        }
        if let Some(committer) = &self.committer {
            change = change.committed_by(committer.author());
        }
        self.files.iter().fold(change, |change, file| {
            match (&file.create, &file.update, &file.delete) {
                (Some(path), None, None) => change.create(path, file.bytes()),
                (None, Some(path), None) => change.update(path, file.bytes(), file.revision()),
                (None, None, Some(path)) => change.delete(path, file.revision()),
                _ => panic!("a file is created, updated or deleted"),
            }
        })
    }
}

/// Files as a commit is to leave them, written on the head the caller read
/// the branch at.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Known {
    branch: String,
    #[serde(default)]
    head: String,
    message: String,
    files: Vec<Left>,
    author: Option<Person>,
    committer: Option<Person>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Left {
    path: String,
    content: Option<String>,
    base64: Option<String>,
}

impl Known {
    /// The files the case names.
    fn files(&self) -> Files {
        let mut files = Files::new(&self.message);
        if let Some(author) = &self.author {
            files = files.by(author.author());
        }
        if let Some(committer) = &self.committer {
            files = files.committed_by(committer.author());
        }
        self.files
            .iter()
            .fold(files, |files, file| match (&file.content, &file.base64) {
                (Some(text), None) => files.hold(&file.path, text.as_str()),
                (None, Some(text)) => files.hold(&file.path, decode_base64(text).unwrap()),
                (None, None) => files.remove(&file.path),
                (Some(_), Some(_)) => panic!("a file holds a text or bytes"),
            })
    }
}

/// A change written on the head the caller read the branch at.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Pinned {
    head: String,
    change: Changing,
}

/// A set of files written: the branch, the message, and what the caller's
/// function answers for each path, in the order they are read.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Setting {
    branch: String,
    message: String,
    files: Vec<SetFile>,
}

/// What the caller's function answers for the file at `path`: these bytes
/// where it names `hold`, nothing of it where it says `remove`, an error
/// that says `fail`, and that it is left be where it names none of them.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub(crate) struct SetFile {
    path: String,
    hold: Option<String>,
    #[serde(default)]
    remove: bool,
    fail: Option<String>,
}

/// The function a case's files stand for, boxed so the flow has one type.
type Asked = Box<dyn FnMut(&str, Option<&[u8]>) -> Result<Wanted, String>>;

/// A set of files written, what it found written as `{ "commits" }`, and
/// what it failed with as `{ "failed": { "error", "path", "said",
/// "commits" } }` beside the requests it had asked for by then.
struct Set(lunarlight_forge::Writing<Asked, String>);

impl Driven for Set {
    fn start(&mut self) -> Request {
        self.0.start()
    }

    fn answer(&mut self, response: Response) -> Result<Step<Json>, Error> {
        let failed = match self.0.answer(response) {
            Ok(Step::Send(next)) => return Ok(Step::Send(next)),
            Ok(Step::Done(commits)) => return Ok(Step::Done(json!({ "commits": commits }))),
            Err(failed) => failed,
        };
        let (kind, path, commits) = (failed.kind(), failed.path(), failed.commits());
        let said = match &failed {
            WriteError::Wanted { error, .. } => Some(error.as_str()),
            _ => None,
        };
        let failed = json!({ "error": kind, "path": path, "said": said, "commits": commits });
        Ok(Step::Done(json!({ "failed": failed })))
    }
}

impl Setting {
    /// The flow the case names.
    fn flow(&self, repository: &Repository) -> Result<Made, Error> {
        let paths: Vec<&str> = self.files.iter().map(|file| file.path.as_str()).collect();
        let files = self.files.clone();
        let asked: Asked = Box::new(move |path, _| {
            let file = files.iter().find(|file| file.path == path).unwrap();
            match (&file.hold, file.remove, &file.fail) {
                (Some(text), false, None) => Ok(Wanted::Hold(text.clone().into_bytes())),
                (None, true, None) => Ok(Wanted::Remove),
                (None, false, Some(why)) => Err(why.clone()),
                (None, false, None) => Ok(Wanted::Leave),
                _ => panic!("a file is held, removed, failed or left be"),
            }
        });
        let flow = repository.write_files(&self.branch, &paths, &self.message, asked)?;
        Ok(Made::Driven(Box::new(Set(flow))))
    }
}

impl Changed {
    fn bytes(&self) -> Vec<u8> {
        match (&self.content, &self.base64) {
            (Some(text), _) => text.clone().into_bytes(),
            (None, Some(text)) => decode_base64(text).unwrap(),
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
    LastCommit(Traced),
    Release(String),
    OpenIssue(Opened),
    OpenPull(Opened),
    EditPull(Edited),
    ClosePull(u64),
    Publish(Opened),
    CommentOnIssue(Commented),
    CommentOnPull(Commented),
    File(Placed),
    Texts(Vec<At>),
    ReadFiles(Several),
    CommitFiles(Changing),
    CommitFilesFrom(Pinned),
    CommitFilesGraphed(Changing),
    CommitAt(Known),
    ReplaceTree(Known),
    FoundBranch(Known),
    CreateOrphanBranch(Changing),
    EnsureOrphanBranch(Changing),
    WriteFiles(Setting),
    Branch(String),
    CreateBranch(Branching),
    DeleteBranch(String),
    MoveBranch(Moving),
    MoveBranchFrom(Swapping),
    Tree(Treed),
    Checks(String),
    RequiredChecks(String),
    KeepComment(Keep),
    Installation(Installing),
    InstallationToken(Minting),
    RevokeInstallationToken {},
    Tags {},
    TagsNewestFirst {},
    Tag(String),
    CompleteTag {},
    ConfirmTag {},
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
    /// A call none of the above is, `{ "<name>": <value> }`, which a
    /// family's file answers.
    #[serde(untagged)]
    Other(Json),
}

/// What a case makes of a call: a flow whose found is written as the case's
/// kind expects it, or a listing a poll may read back, which is driven as a
/// listing where it is not.
pub(crate) enum Made {
    /// A flow, what it finds written.
    Driven(Box<dyn Driven>),
    /// A listing a poll may read back.
    Polled(Box<dyn ReadBackable>),
}

/// A flow whose found is written as JSON, as the case's kind expects it:
/// an item, or `null` where there is none, for `answer/…` and `flow/…`, and
/// `{ "found", "whole" }` for a listing's `pages/…`.
pub(crate) trait Driven {
    /// The first request to send.
    fn start(&mut self) -> Request;

    /// What follows `response`, what was found written.
    fn answer(&mut self, response: Response) -> Result<Step<Json>, Error>;
}

/// A listing a poll may read back, which is driven as a listing too.
pub(crate) trait ReadBackable: Driven {
    /// The poll that reads it back to where the poll that left `cursor`
    /// stopped, up to `most` pages, finding what that poll had not read, or
    /// where `every`, each item listed as `[item, fresh]`, written as the
    /// `found`, `cut`, `changed` and `cursor` of a `poll/…` case.
    fn read_back(self: Box<Self>, cursor: Cursor, most: usize, every: bool) -> Box<dyn Driven>;

    /// The listing read until a rule that answers each page in turn as
    /// `rule` says, and [`Go::On`] past its end, stops it, up to `most`
    /// pages, written as the `found`, `handed`, `whole`, `stopped` and
    /// `cut` of an `until/…` case.
    fn until(self: Box<Self>, most: usize, rule: Vec<Go>) -> Box<dyn Driven>;
}

impl Flow for Box<dyn Driven> {
    type Output = Json;
    type Error = Error;

    fn start(&mut self) -> Request {
        (**self).start()
    }

    fn answer(&mut self, response: Response) -> Result<Step<Json>, Error> {
        (**self).answer(response)
    }
}

/// A flow whose found `write` writes.
struct Writing<F, W> {
    flow: F,
    write: W,
}

impl<F, W> Driven for Writing<F, W>
where
    F: Flow<Error = Error>,
    W: Fn(F::Output) -> Json,
{
    fn start(&mut self) -> Request {
        self.flow.start()
    }

    fn answer(&mut self, response: Response) -> Result<Step<Json>, Error> {
        Ok(match self.flow.answer(response)? {
            Step::Send(next) => Step::Send(next),
            Step::Done(found) => Step::Done((self.write)(found)),
        })
    }
}

/// `flow`, what it finds written by `write`.
fn writing<F, W>(flow: F, write: W) -> Made
where
    F: Flow<Error = Error> + 'static,
    W: Fn(F::Output) -> Json + 'static,
{
    Made::Driven(Box::new(Writing { flow, write }))
}

/// A listing's flow, each item it finds written by `key`, as `pages/…`
/// writes them.
pub(crate) fn listed<F, T>(flow: F, key: impl Fn(&T) -> Json + 'static) -> Made
where
    F: Flow<Output = Option<Listed<T>>, Error = Error> + 'static,
{
    writing(flow, move |found| written_list(found, &key))
}

/// A flow that reads one item, written by `write`, or `null` where there is
/// none.
pub(crate) fn got<F, T>(flow: F, write: impl Fn(&T) -> Json + 'static) -> Made
where
    F: Flow<Output = Option<T>, Error = Error> + 'static,
{
    writing(flow, move |found: Option<T>| {
        found.as_ref().map_or(Json::Null, &write)
    })
}

/// A flow that makes an item, or reads what it made, written by `write`.
pub(crate) fn made<F, T>(flow: F, write: impl Fn(&T) -> Json + 'static) -> Made
where
    F: Flow<Output = T, Error = Error> + 'static,
{
    writing(flow, move |found: T| write(&found))
}

/// A flow that reads only whether the forge did it, which finds `null`.
pub(crate) fn acted<F>(flow: F) -> Made
where
    F: Flow<Output = (), Error = Error> + 'static,
{
    writing(flow, |()| Json::Null)
}

/// A listing a poll may read back, each item written by `key`: as
/// [`listed`] where it is driven as a listing, and as a `poll/…` case
/// writes it where it is read back.
pub(crate) fn polled<T>(list: List<T>, key: impl Fn(&T) -> Json + 'static) -> Made
where
    T: Pollable + 'static,
{
    Made::Polled(Box::new(Polling { list, key }))
}

/// A listing a poll may read back, each item written by `key`.
struct Polling<T, K> {
    list: List<T>,
    key: K,
}

impl<T, K: Fn(&T) -> Json> Driven for Polling<T, K> {
    fn start(&mut self) -> Request {
        self.list.start()
    }

    fn answer(&mut self, response: Response) -> Result<Step<Json>, Error> {
        Ok(match self.list.answer(response)? {
            Step::Send(next) => Step::Send(next),
            Step::Done(found) => Step::Done(written_list(found, &self.key)),
        })
    }
}

impl<T, K> ReadBackable for Polling<T, K>
where
    T: Pollable + 'static,
    K: Fn(&T) -> Json + 'static,
{
    fn read_back(self: Box<Self>, cursor: Cursor, most: usize, every: bool) -> Box<dyn Driven> {
        let Self { list, key } = *self;
        let poll = list.read_back(cursor, most);
        if every {
            let judged = move |judged: &Judged<T>| json!([key(judged.item()), judged.fresh()]);
            return Box::new(Writing {
                flow: poll.every(),
                write: move |found: Option<Polled<Judged<T>>>| {
                    crate::poll::written(found.as_ref(), &judged)
                },
            });
        }
        Box::new(Writing {
            flow: poll,
            write: move |found: Option<Polled<T>>| crate::poll::written(found.as_ref(), &key),
        })
    }

    fn until(self: Box<Self>, most: usize, rule: Vec<Go>) -> Box<dyn Driven> {
        let Self { list, key } = *self;
        let handed = Rc::new(RefCell::new(Vec::new()));
        let counted = Rc::clone(&handed);
        let mut answers = rule.into_iter();
        let flow = list.until(most, move |items: &[T]| {
            counted.borrow_mut().push(items.len());
            answers.next().unwrap_or(Go::On)
        });
        Box::new(Writing {
            flow,
            write: move |found: Option<Sought<T>>| {
                crate::until::written(found.as_ref(), &handed.borrow(), &key)
            },
        })
    }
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

/// The flow of a call that is a family's, `{ "<name>": <value> }`, made by
/// the family that answers it.
fn family(repository: &Repository, call: &Json) -> Result<Made, Error> {
    type Answers = fn(&Repository, &str, &Json) -> Option<Result<Made, Error>>;
    let Some((name, value)) = call
        .as_object()
        .filter(|call| call.len() == 1)
        .and_then(|call| call.iter().next())
    else {
        panic!("a call is an object of one key: {call}");
    };
    let families: [Answers; 5] = [
        crate::forge_core::flow,
        crate::pulls::flow,
        crate::ci::flow,
        crate::contents::flow,
        crate::admin::flow,
    ];
    families
        .iter()
        .find_map(|answers| answers(repository, name, value))
        .unwrap_or_else(|| panic!("no family answers the call {name}"))
}

pub(crate) fn flow(repository: &Repository, call: Call) -> Result<Made, Error> {
    Ok(match call {
        Call::Issues(listing) => {
            let mut list = repository.issues(which(&listing));
            if listing.without_confidential {
                list = list.without_confidential();
            }
            let list = match &listing.since {
                Some(since) => list.since(since.parse::<Timestamp>().unwrap()),
                None => list,
            };
            polled(list, |i: &Issue| json!(i.number()))
        }
        Call::Pulls(listing) => polled(repository.pulls(which(&listing)), |p: &PullRequest| {
            json!(p.number())
        }),
        Call::Commits(listing) => polled(
            repository.commits(listing.reference.as_deref())?,
            |c: &Commit| json!(c.sha()),
        ),
        Call::Releases {} => polled(repository.releases(), |r: &Release| json!(r.tag())),
        Call::Issue(number) => got(repository.issue(number)?, issue),
        Call::Pull(number) => got(repository.pull(number)?, pull),
        Call::Commit(sha) => got(repository.commit(&sha)?, commit),
        Call::LastCommit(traced) => got(
            repository.last_commit(&traced.reference, &traced.path)?,
            commit,
        ),
        Call::Release(tag) => got(repository.release(&tag)?, release),
        Call::OpenIssue(opened) => {
            let mut issue_asked = NewIssue::new(text(opened.title.as_ref()))
                .labels(&opened.labels)
                .label_ids(opened.label_ids.iter().copied());
            if let Some(body) = &opened.body {
                issue_asked = issue_asked.body(body);
            }
            made(repository.open_issue(&issue_asked)?, issue)
        }
        Call::OpenPull(opened) => {
            let mut pull_asked = NewPull::new(
                text(opened.title.as_ref()),
                text(opened.head.as_ref()),
                text(opened.base.as_ref()),
            );
            if let Some(body) = &opened.body {
                pull_asked = pull_asked.body(body);
            }
            if opened.draft {
                pull_asked = pull_asked.draft();
            }
            made(repository.open_pull(&pull_asked)?, pull)
        }
        Call::EditPull(edited) => made(repository.edit_pull(edited.number, &edited.edit())?, pull),
        Call::ClosePull(number) => made(repository.close_pull(number)?, pull),
        Call::Publish(opened) => made(repository.publish(&new_release(&opened))?, release),
        Call::CommentOnIssue(said) => made(
            repository.comment_on_issue(said.number, &said.body)?,
            comment,
        ),
        Call::CommentOnPull(said) => made(
            repository.comment_on_pull(said.number, &said.body)?,
            comment,
        ),
        Call::Checks(sha) => listed(repository.checks(&sha)?, check),
        Call::RequiredChecks(name) => got(repository.required_checks(&name)?, required),
        Call::KeepComment(keep) => got(keeping(repository, &keep)?, kept),
        Call::Other(call) => family(repository, &call)?,
        app @ (Call::Installation(_)
        | Call::InstallationToken(_)
        | Call::RevokeInstallationToken {}) => app_flow(repository.api(), app)?,
        rest => files_flow(repository, rest)?,
    })
}

/// The flow `call` makes on `repository` where it reads or writes files, a
/// branch or a tree, and every other call's as [`rest_flow`] makes it.
fn files_flow(repository: &Repository, call: Call) -> Result<Made, Error> {
    Ok(match call {
        Call::File(placed) => got(repository.file(&placed.branch, &placed.path)?, file),
        Call::Texts(asked) => {
            let files: Vec<FileAt> = asked
                .iter()
                .map(|at| FileAt::new(&at.reference, &at.path))
                .collect();
            made(repository.texts(&files)?, |found: &Vec<_>| texts(found))
        }
        Call::ReadFiles(several) => {
            let paths: Vec<&str> = several.paths.iter().map(String::as_str).collect();
            made(
                repository.read_files(&several.reference, &paths)?,
                |found: &Vec<_>| found.iter().map(read).collect(),
            )
        }
        Call::CommitFiles(changing) => made(
            repository.commit_files(&changing.branch, &changing.change())?,
            committed,
        ),
        Call::CommitFilesFrom(pinned) => made(
            repository.commit_files_from(
                &pinned.change.branch,
                &pinned.change.change(),
                &pinned.head,
            )?,
            committed,
        ),
        Call::CommitAt(known) => made(
            repository.commit_at(&known.branch, &known.files(), &known.head)?,
            committed,
        ),
        Call::FoundBranch(known) => made(
            repository.found_branch(&known.branch, &known.files())?,
            committed,
        ),
        Call::ReplaceTree(known) => made(
            repository.replace_tree(&known.branch, &known.files(), &known.head)?,
            committed,
        ),
        Call::CommitFilesGraphed(changing) => made(
            repository.commit_files_graphed(&changing.branch, &changing.change())?,
            committed,
        ),
        Call::CreateOrphanBranch(changing) => made(
            repository.create_orphan_branch(&changing.branch, &changing.change())?,
            committed,
        ),
        Call::EnsureOrphanBranch(changing) => made(
            repository.ensure_orphan_branch(&changing.branch, &changing.change())?,
            ensured,
        ),
        Call::WriteFiles(setting) => setting.flow(repository)?,
        Call::Branch(name) => got(repository.branch(&name)?, branch),
        Call::CreateBranch(branching) => made(
            repository.create_branch(&branching.name, &branching.from)?,
            branch,
        ),
        Call::DeleteBranch(name) => acted(repository.delete_branch(&name)?),
        Call::MoveBranch(moving) => made(
            repository.move_branch(&moving.name, &moving.to, moving.force)?,
            branch,
        ),
        Call::MoveBranchFrom(moving) => made(
            repository.move_branch_from(&moving.name, &moving.from, &moving.to)?,
            committed,
        ),
        Call::Tree(treed) => listed(
            repository.tree(&treed.reference, treed.path.as_deref())?,
            entry,
        ),
        rest => rest_flow(repository, rest)?,
    })
}
pub(crate) fn keeping(repository: &Repository, keep: &Keep) -> Result<Keeping<Comment>, Error> {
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

/// A request as a `flow/…` case writes it, with its headers, `[name,
/// value]` pairs in order and the token in full, which the runner keeps
/// only where the case writes them.
pub(crate) fn asked_json(request: &Request) -> Json {
    let body: Json = match request.body.as_slice() {
        [] => Json::Null,
        body => serde_json::from_slice(body).unwrap(),
    };
    let headers: Vec<Json> = request
        .headers
        .iter()
        .map(|(name, value)| json!([name, value.expose().as_str()]))
        .collect();
    json!({
        "method": request.method.as_str(), "url": url(request), "body": body, "headers": headers,
    })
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

/// What a listing found, each item written by `key`, as `pages/…` writes
/// it.
fn written_list<T>(found: Option<Listed<T>>, key: &impl Fn(&T) -> Json) -> Json {
    match found {
        None => json!({ "found": null, "whole": null }),
        Some(listed) => json!({
            "found": listed.items().iter().map(key).collect::<Vec<_>>(),
            "whole": listed.whole(),
        }),
    }
}

impl Made {
    /// The first request the call asks for.
    pub(crate) fn first(&mut self) -> Request {
        match self {
            Self::Driven(flow) => flow.start(),
            Self::Polled(listing) => listing.start(),
        }
    }

    /// What the call makes of `answers`, as its case writes it, and each
    /// request it asked for.
    pub(crate) fn driven(self, answers: Vec<Response>) -> (Result<Json, Error>, Vec<Request>) {
        let flow: Box<dyn Driven> = match self {
            Self::Driven(flow) => flow,
            Self::Polled(listing) => listing,
        };
        driven(flow, answers, |found| found)
    }
}
