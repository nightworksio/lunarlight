//! GitHub's, GitLab's and Forgejo's APIs, as much of them as the store asks
//! for, answered in this process, so the suite of every key-value store runs
//! on every test run with no network and no forge.
//!
//! It answers the requests the store sends the way each forge documents
//! them: a file read with its blob sha, and on GitLab the last commit that
//! changed it; a write refused, with the forge's own status, where it names a
//! file that changed, is there where it was to be made, or is gone; a tree
//! listed whole on GitHub and page by page elsewhere. A blob sha is the hash
//! of what the file holds, as git's is, so a file written back as it was has
//! the sha it had. A request it does not read is answered `400` and kept, so
//! the store cannot start to send something new without a test failing.
//!
//! Each answer is handed over only after the future that waits for it has
//! once been told to wait, so writers that run together take turns between
//! each request and its answer, where a lost update would be.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::future::Future;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::sync::{Mutex, MutexGuard, PoisonError};

use lunarlight_encoding::{decode_base64, encode_base64};
use lunarlight_forge::{Forge, Repository};
use lunarlight_http::form::{Form, Limits};
use lunarlight_http::{Headers, Http, HttpError, Method, Request, Response, UnansweredKind};
use lunarlight_secret::SecretText;
use lunarlight_testkit::a_turn;
use serde_json::{Value, json};

/// The branch the store is kept in.
pub const BRANCH: &str = "state";

/// What the model answers a request with, in place of what the forge would.
pub enum Failing {
    /// This status, with this body and these headers.
    Answer(u16, &'static str, &'static [(&'static str, &'static str)]),
    /// Nothing, as this kind of client failure.
    Unanswered(UnansweredKind),
    /// What the forge would, so that one after it fails.
    Pass,
}

/// A file on the branch.
#[derive(Clone)]
struct File {
    content: Vec<u8>,
    /// The last commit that changed it, which GitLab compares.
    commit: String,
}

/// The files a commit changes, each to what it holds, or away where it
/// holds nothing.
type Changes = Vec<(String, Option<Vec<u8>>)>;

/// What the repository holds of the branch.
#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Held {
    /// The branch, at its head.
    #[default]
    Branch,
    /// Other branches, and not this one.
    Elsewhere,
    /// No commit at all.
    Empty,
}

/// What the model holds, and what it was asked.
#[derive(Default)]
struct State {
    files: BTreeMap<String, File>,
    /// The files as each commit left them, by its id.
    history: BTreeMap<String, BTreeMap<String, File>>,
    /// The mode git holds a file at a path by, where it is no plain file.
    modes: BTreeMap<String, &'static str>,
    /// How many commits behind the branch's head a read of the branch is
    /// answered, as GitHub may answer one after a write it took.
    lag: u64,
    /// The commit a read of the branch is answered at, whatever was made
    /// since, where it stands still.
    still: Option<u64>,
    /// How many commits there are once every request to change something
    /// goes unanswered, as where the store's process ends there.
    ending: Option<u64>,
    branch: Held,
    /// Whether the next branch GitHub's Git data API makes is refused as
    /// there, as though another made it, while a read says it is not.
    taken: bool,
    commits: u64,
    /// How many writes to come are refused as though the branch moved on.
    busy: usize,
    /// What the requests to come are answered with in place of the forge.
    failing: VecDeque<Failing>,
    /// Whether GitHub says it cut a tree short.
    truncated: bool,
    /// The blobs GitHub's Git data API made, by their sha.
    blobs: BTreeMap<String, Vec<u8>>,
    /// The trees it made, by their sha: each file, and what it holds, or
    /// nothing where it is removed.
    trees: BTreeMap<String, Changes>,
    /// The commit of the branch each it made there is, by its sha.
    landed: BTreeMap<String, String>,
    /// The commits it made that no branch is at yet, by their sha: the
    /// tree, the parent, where it has one, and the message.
    pending: BTreeMap<String, (String, Option<String>, String)>,
    /// How many trees and commits it made.
    made: u64,
    /// Whether the token may read the repository and not write it.
    read_only: bool,
    /// The status each query of a GraphQL API is refused with.
    refusing_graphql: Option<u16>,
    /// The file that is gone once the next tree is listed.
    vanishing_after_tree: Option<String>,
    /// The file that is gone once the next write is asked for.
    vanishing_before_write: Option<String>,
    /// The status the next write is refused with.
    failing_write: Option<u16>,
    /// The files of another store's first commit, which makes the branch
    /// in the repository that holds none once the repository is next read
    /// and before it is answered.
    first_on_read: Option<Changes>,
    /// The files another write changes on GitLab once the next commit's
    /// `last_commit_id`s are checked and before it is made.
    landing: Option<Changes>,
    /// Each request, as its method and its URL below the repository.
    asked: Vec<String>,
    /// The message of each commit made.
    messages: Vec<String>,
    /// Each request the model did not read.
    strays: Vec<String>,
}

/// One repository on one forge, in this process.
pub struct Model {
    forge: Forge,
    url: String,
    state: Mutex<State>,
}

impl Model {
    /// The repository `repository` names, with the branch [`BRANCH`] and
    /// nothing on it.
    pub fn new(repository: &Repository) -> Self {
        Self {
            forge: repository.forge(),
            url: repository.url().to_owned(),
            state: Mutex::default(),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The same, with no branch [`BRANCH`].
    pub fn branchless(self) -> Self {
        self.state().branch = Held::Elsewhere;
        self
    }

    /// The same, in a repository that holds no commit at all.
    pub fn empty(self) -> Self {
        self.state().branch = Held::Empty;
        self
    }

    /// Refuses the next branch GitHub's Git data API makes as there, as
    /// though another made it, while a read of it says it is not.
    pub fn taken(&self) {
        self.state().taken = true;
    }

    /// Answers each read of the branch, its files and its tree, as the
    /// branch was `commits` commits before its head, as GitHub may answer
    /// one while it checks each write against the head.
    pub fn lagging(&self, commits: u64) {
        let mut state = self.state();
        state.lag = commits;
        state.still = None;
    }

    /// Answers each read of the branch as it is at this moment, whatever
    /// is written to it from here on, until [`lagging`](Self::lagging)
    /// says otherwise.
    pub fn standing_still(&self) {
        let mut state = self.state();
        state.still = Some(state.commits);
    }

    /// Answers no request that changes something once `commits` more are
    /// made, or answers them again.
    pub fn ending_after(&self, commits: Option<u64>) {
        let mut state = self.state();
        state.ending = commits.map(|more| state.commits + more);
    }

    /// Refuses the next `writes` writes as though the branch moved on while
    /// each was made.
    pub fn busy(&self, writes: usize) {
        self.state().busy = writes;
    }

    /// Answers the next request with `failing`, after those already failing.
    pub fn failing(&self, failing: Failing) {
        self.state().failing.push_back(failing);
    }

    /// Lets the token read the repository and not write it.
    pub fn read_only(&self) {
        self.state().read_only = true;
    }

    /// Refuses each query of a GraphQL API with `status`, or none.
    pub fn refusing_graphql(&self, status: Option<u16>) {
        self.state().refusing_graphql = status;
    }

    /// Says GitHub cut each tree it lists short.
    pub fn truncated(&self) {
        self.state().truncated = true;
    }

    /// Takes the file at `path` away, as another writer's commit, once the
    /// next tree is listed, or its first page where it has more.
    pub fn vanishing_after_tree(&self, path: &str) {
        self.state().vanishing_after_tree = Some(path.to_owned());
    }

    /// Takes the file at `path` away when the next write is asked for.
    pub fn vanishing_before_write(&self, path: &str) {
        self.state().vanishing_before_write = Some(path.to_owned());
    }

    /// Refuses the next write with `status`.
    pub fn failing_write(&self, status: u16) {
        self.state().failing_write = Some(status);
    }

    /// Makes the branch with another store's first commit of `files` once
    /// the repository is next read, before it is answered, as GitLab and
    /// Forgejo make it where another's commit lands between a store's read
    /// of the branch and of the repository.
    pub fn first_on_read(&self, files: Changes) {
        self.state().first_on_read = Some(files);
    }

    /// Changes `files` on GitLab, each to what it holds or away where it
    /// holds nothing, as one commit of another writer's that lands once the
    /// next commit's `last_commit_id`s are checked and before it is made,
    /// as GitLab checks them apart from the commit.
    pub fn landing(&self, files: Changes) {
        self.state().landing = Some(files);
    }

    /// What a write names to replace the file at `path`: its blob sha, and
    /// on GitLab the last commit that changed it.
    pub fn revision(&self, path: &str) -> Option<String> {
        let state = self.state();
        let file = state.files.get(path)?;
        Some(if self.forge == Forge::GitLab {
            file.commit.clone()
        } else {
            blob(&file.content)
        })
    }

    /// Puts `content` at `path`, as another writer would.
    pub fn put(&self, path: &str, content: &[u8]) {
        self.state()
            .commit_files(vec![(path.to_owned(), Some(content.to_vec()))]);
    }

    /// Writes `files`, each at its path, as one commit of another writer's.
    pub fn put_together(&self, files: Changes) {
        self.state().commit_files(files);
    }

    /// Holds the file at `path` by `mode`, as git holds an executable file
    /// or a link.
    pub fn mode(&self, path: &str, mode: &'static str) {
        self.state().modes.insert(path.to_owned(), mode);
    }

    /// What the file at `path` holds, where there is one.
    pub fn file(&self, path: &str) -> Option<Vec<u8>> {
        self.state()
            .files
            .get(path)
            .map(|file| file.content.clone())
    }

    /// Each request, as its method and its URL below the repository.
    pub fn asked(&self) -> Vec<String> {
        self.state().asked.clone()
    }

    /// The message of each commit made.
    pub fn messages(&self) -> Vec<String> {
        self.state().messages.clone()
    }

    /// Each request the model did not read.
    pub fn strays(&self) -> Vec<String> {
        self.state().strays.clone()
    }

    /// What the forge answers `request` with.
    fn answer(&self, request: &Request) -> Result<Response, HttpError> {
        let url = request.url.expose();
        let mut state = self.state();
        let below = url
            .strip_prefix(self.url.as_str())
            .unwrap_or(url.as_str())
            .to_owned();
        state
            .asked
            .push(format!("{} {below}", request.method.as_str()));
        match state.failing.pop_front() {
            Some(Failing::Answer(status, body, headers)) => {
                let mut written = Headers::new();
                for (name, value) in headers {
                    written.add(*name, SecretText::plain(*value));
                }
                return Ok(Response::new(status, written, body));
            }
            Some(Failing::Unanswered(kind)) => {
                return Err(HttpError::new(
                    kind,
                    &request.url,
                    "the model did not answer",
                ));
            }
            Some(Failing::Pass) | None => {}
        }
        if request.method != Method::Get && state.ending.is_some_and(|end| state.commits >= end) {
            return Ok(answer(503, &json!({"message": "Service Unavailable"})));
        }
        let written = request.method != Method::Get && !below.ends_with("/graphql");
        if state.read_only && written {
            let said = "Resource not accessible by personal access token";
            return Ok(answer(403, &json!({ "message": said })));
        }
        let (path, query) = below.split_once('?').unwrap_or((&below, ""));
        let query: BTreeMap<String, String> = Form::read(query.as_bytes(), Limits::new())
            .unwrap()
            .fields()
            .map(|(name, value)| (name.to_owned(), value.expose().clone()))
            .collect();
        let body: Value = serde_json::from_slice(&request.body).unwrap_or(Value::Null);
        let graphql = match self.forge {
            Forge::GitHub => Some("https://api.github.com/graphql"),
            Forge::GitLab => Some("https://gitlab.com/api/graphql"),
            Forge::Forgejo => None,
        };
        let answered = if graphql == Some(url.as_str()) && request.method == Method::Post {
            state.graphql(self.forge, &body)
        } else if self.forge == Forge::GitLab {
            state.lab(request.method, path, &query, &body)
        } else {
            state.hub(self.forge, request.method, path, &query, &body)
        };
        Ok(answered.unwrap_or_else(|| {
            state
                .strays
                .push(format!("{} {below}", request.method.as_str()));
            answer(400, &json!({"message": "the model does not read this"}))
        }))
    }
}

impl Http for Model {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        // A client reads no more of a body than the request says.
        let most = request.most.unwrap_or(usize::MAX);
        let answer = self.answer(&request).map(|answer| answer.within(most));
        async move {
            a_turn().await;
            answer
        }
    }
}

impl State {
    /// A commit made, and its id.
    fn commit(&mut self) -> String {
        self.commits += 1;
        format!("{:040x}", self.commits)
    }

    /// The head of the branch.
    fn head(&self) -> String {
        format!("{:040x}", self.commits)
    }

    /// How many commits the branch has as a read of it is answered.
    fn seen(&self) -> u64 {
        self.still
            .unwrap_or_else(|| self.commits.saturating_sub(self.lag))
    }

    /// GitHub's or Forgejo's answer to `method` at `path`.
    fn hub(
        &mut self,
        forge: Forge,
        method: Method,
        path: &str,
        query: &BTreeMap<String, String>,
        body: &Value,
    ) -> Option<Response> {
        if path.is_empty() && method == Method::Get {
            return Some(self.repository(forge));
        }
        if let Some(branch) = path.strip_prefix("/branches/") {
            return Some(self.branch(forge, &decoded(branch)));
        }
        if let Some(tree) = path.strip_prefix("/git/trees/") {
            let tree = decoded(tree);
            let (reference, below) = tree.split_once(':').unwrap_or((&tree, ""));
            return Some(self.hub_tree(forge, reference, below, query));
        }
        if let (Method::Get, Some(commit)) = (method, path.strip_prefix("/git/commits/")) {
            return Some(self.commit_read(commit));
        }
        if let (Method::Get, Some(compared)) = (method, path.strip_prefix("/compare/")) {
            return Some(self.compare(compared));
        }
        if path.starts_with("/git/") {
            return self.git_data(method, path, body);
        }
        if path == "/contents" && method == Method::Post && forge == Forge::Forgejo {
            return self.forgejo_files(body);
        }
        let file = decoded(path.strip_prefix("/contents/")?);
        if method == Method::Get {
            return Some(self.hub_file(&file, query.get("ref")?));
        }
        let written = Written::of(body, "message", body, "sha")?;
        Some(self.hub_write(forge, method, &file, &written))
    }

    /// The branch, as `forge` describes it.
    fn branch(&self, forge: Forge, name: &str) -> Response {
        if self.branch != Held::Branch || name != BRANCH {
            return answer(404, &json!({"message": "Branch not found"}));
        }
        let commit = if forge == Forge::GitHub {
            let head = format!("{:040x}", self.seen());
            json!({"sha": head, "commit": {"tree": {"sha": "t"}}})
        } else {
            json!({"id": self.head()})
        };
        answer(
            200,
            &json!({"name": name, "commit": commit, "protected": false}),
        )
    }

    /// The repository, as `forge` describes it: whether it holds no commit,
    /// after the first commit another store makes as it is read, where one
    /// is to be made.
    fn repository(&mut self, forge: Forge) -> Response {
        if let Some(files) = self.first_on_read.take() {
            self.messages.push("Start another store".to_owned());
            self.commit_files(files);
        }
        let empty = if forge == Forge::GitLab {
            "empty_repo"
        } else {
            "empty"
        };
        let mut repository = json!({"id": 1});
        repository[empty] = Value::Bool(self.branch == Held::Empty);
        answer(200, &repository)
    }

    /// Whether a write may name `branch`: it is the branch, and it is there
    /// or the repository holds no commit, where the write makes it.
    fn writes_on(&self, branch: &str) -> bool {
        branch == BRANCH && self.branch != Held::Elsewhere
    }

    /// Whether `reference` is the branch, and it is there.
    fn on_branch(&self, reference: &str) -> bool {
        self.branch == Held::Branch && reference == BRANCH
    }

    /// The files at `reference`: the branch, as late as it is answered, or
    /// a commit. Nothing where it is neither.
    fn files_at(&self, reference: &str) -> Option<&BTreeMap<String, File>> {
        static EMPTY: BTreeMap<String, File> = BTreeMap::new();
        if !self.on_branch(reference) {
            let first = || (reference == format!("{:040x}", 0)).then_some(&EMPTY);
            return self.history.get(reference).or_else(first);
        }
        let seen = self.seen();
        if seen == self.commits {
            return Some(&self.files);
        }
        Some(if seen == 0 {
            &EMPTY
        } else {
            &self.history[&format!("{seen:040x}")]
        })
    }

    /// The mode and the type git lists the entry at `path` by.
    fn kind(&self, path: &str, directory: bool) -> (&'static str, &'static str) {
        if directory {
            return ("040000", "tree");
        }
        (self.modes.get(path).copied().unwrap_or("100644"), "blob")
    }

    fn hub_file(&self, path: &str, reference: &str) -> Response {
        let Some(file) = self.files_at(reference).and_then(|files| files.get(path)) else {
            return answer(404, &json!({"message": "Not Found"}));
        };
        let kind = if self.kind(path, false).0 == "120000" {
            "symlink"
        } else {
            "file"
        };
        // GitHub breaks the base64 into lines of 60.
        let encoded = encode_base64(&file.content);
        let lines: Vec<&str> = encoded
            .as_bytes()
            .chunks(60)
            .map(|line| std::str::from_utf8(line).unwrap())
            .collect();
        answer(
            200,
            &json!({
                "type": kind,
                "encoding": "base64",
                "size": file.content.len(),
                "path": path,
                "content": lines.join("\n"),
                "sha": blob(&file.content),
            }),
        )
    }

    /// GitHub's or Forgejo's answer to a write of one file through its
    /// contents API: Forgejo makes a file by `POST` and replaces it by
    /// `PUT`, and GitHub does either by `PUT`.
    fn hub_write(
        &mut self,
        forge: Forge,
        method: Method,
        path: &str,
        written: &Written,
    ) -> Response {
        if let Some(refused) = self.before_write() {
            return refused;
        }
        if !self.writes_on(&written.branch) {
            return answer(404, &json!({"message": "Branch not found"}));
        }
        if self.busy > 0 {
            self.busy -= 1;
            return answer(409, &json!({"message": "the branch moved on"}));
        }
        let held = self.files.get(path).map(|file| blob(&file.content));
        // GitHub refuses a sha that is not the file's as `409`, Forgejo as `422`.
        let mismatch = if forge == Forge::GitHub { 409 } else { 422 };
        let refused = match (
            method,
            held.as_deref(),
            written.revision.as_deref(),
            &written.content,
        ) {
            (Method::Delete, None, _, _) => Some(404),
            (Method::Delete, Some(held), Some(revision), None) if held == revision => None,
            (Method::Post, None, None, Some(_)) if forge == Forge::Forgejo => None,
            (Method::Post, Some(_), None, Some(_)) if forge == Forge::Forgejo => Some(422),
            (Method::Put, None, None, Some(_)) if forge == Forge::GitHub => None,
            (Method::Put, Some(_), None, Some(_)) if forge == Forge::GitHub => Some(422),
            (Method::Put, None, Some(_), Some(_)) => {
                Some(if forge == Forge::GitHub { 409 } else { 404 })
            }
            (Method::Put, Some(held), Some(revision), Some(_)) if held == revision => None,
            (Method::Put, Some(_), Some(_), Some(_)) | (Method::Delete, Some(_), _, None) => {
                Some(mismatch)
            }
            _ => return self.stray(),
        };
        if let Some(status) = refused {
            return answer(
                status,
                &json!({"message": "the file is not what the write expects"}),
            );
        }
        let commit = self.wrote(path, written);
        let status = if held.is_none() { 201 } else { 200 };
        let content = self
            .files
            .get(path)
            .map(|file| json!({"path": path, "sha": blob(&file.content)}));
        answer(
            status,
            &json!({"content": content, "commit": {"sha": commit}}),
        )
    }

    /// GitHub's or Forgejo's tree of `below` at `reference`.
    fn hub_tree(
        &mut self,
        forge: Forge,
        reference: &str,
        below: &str,
        query: &BTreeMap<String, String>,
    ) -> Response {
        // Forgejo answers any tree it did not read so, one that is not
        // there among them: its `GetTree` in routers/api/v1/repo/tree.go.
        let Some(entries) = self.tree(reference, below) else {
            return if forge == Forge::Forgejo {
                let message = format!("sha not found [{reference}:{below}]");
                answer(400, &json!({ "message": message }))
            } else {
                answer(404, &json!({"message": "Not Found"}))
            };
        };
        let from = if below.is_empty() { 0 } else { below.len() + 1 };
        let entries = level(entries, below, query);
        let written: Vec<Value> = entries
            .iter()
            .map(|(path, sha, directory)| {
                let (mode, kind) = self.kind(path, *directory);
                json!({"path": &path[from..], "mode": mode, "type": kind, "sha": sha})
            })
            .collect();
        if forge == Forge::GitHub {
            return answer(
                200,
                &json!({"sha": "t", "tree": written, "truncated": self.truncated}),
            );
        }
        // Forgejo says a tree is `truncated` on every page of one longer than
        // a page, and counts all of it on each: its `GetTreeBySHA` in
        // services/repository/files/tree.go.
        let (page, longer) = paged(&written, query);
        let total = written.len();
        answer(
            200,
            &json!({"sha": "t", "tree": page, "truncated": longer, "total_count": total}),
        )
    }

    /// GitLab's answer to `method` at `path`.
    fn lab(
        &mut self,
        method: Method,
        path: &str,
        query: &BTreeMap<String, String>,
        body: &Value,
    ) -> Option<Response> {
        if path.is_empty() && method == Method::Get {
            return Some(self.repository(Forge::GitLab));
        }
        if let Some(branch) = path.strip_prefix("/repository/branches/") {
            return Some(self.branch(Forge::GitLab, &decoded(branch)));
        }
        if path == "/repository/tree" {
            let below = query.get("path").map_or("", String::as_str).to_owned();
            let reference = query.get("ref")?;
            let Some(entries) = self.tree(reference, &below) else {
                return Some(answer(404, &json!({"message": "404 Tree Not Found"})));
            };
            let written: Vec<Value> = level(entries, &below, query)
                .iter()
                .map(|(path, sha, directory)| {
                    let (mode, kind) = self.kind(path, *directory);
                    let name = path.rsplit('/').next().unwrap_or(path);
                    json!({"id": sha, "name": name, "type": kind, "path": path, "mode": mode})
                })
                .collect();
            return Some(answer(200, &Value::Array(paged(&written, query).0)));
        }
        if path == "/repository/commits" && method == Method::Post {
            return Some(self.lab_commit(body));
        }
        let file = decoded(path.strip_prefix("/repository/files/")?);
        let reference = query.get("ref")?;
        let Some(held) = self.files_at(reference).and_then(|files| files.get(&file)) else {
            return Some(answer(404, &json!({"message": "404 File Not Found"})));
        };
        Some(answer(
            200,
            &json!({
                "file_name": file.rsplit('/').next(),
                "file_path": file,
                "size": held.content.len(),
                "encoding": "base64",
                "content": encode_base64(&held.content),
                "ref": reference,
                "blob_id": blob(&held.content),
                "commit_id": self.head(),
                "last_commit_id": held.commit,
            }),
        ))
    }

    /// GitLab's answer to a commit of the store's actions: each
    /// `last_commit_id` checked first, as GitLab's own service checks them,
    /// and then the actions made one commit on the branch's head, as
    /// Gitaly makes it, refusing a file made where one is and one changed
    /// or deleted where none is.
    fn lab_commit(&mut self, body: &Value) -> Response {
        if let Some(refused) = self.before_write() {
            return refused;
        }
        let text = |of: &Value, name: &str| of.get(name).and_then(Value::as_str).map(str::to_owned);
        let (Some(branch), Some(message), Some(listed)) = (
            text(body, "branch"),
            text(body, "commit_message"),
            body.get("actions").and_then(Value::as_array),
        ) else {
            return self.stray();
        };
        let mut actions = Vec::new();
        for action in listed {
            let (Some(word), Some(path)) = (text(action, "action"), text(action, "file_path"))
            else {
                return self.stray();
            };
            let content = match (text(action, "content"), text(action, "encoding")) {
                (Some(content), Some(encoding)) if encoding == "base64" => {
                    Some(decode_base64(&content).unwrap())
                }
                (None, None) => None,
                _ => return self.stray(),
            };
            let revision = text(action, "last_commit_id");
            let known = match word.as_str() {
                "create" => content.is_some() && revision.is_none(),
                "update" => content.is_some() && revision.is_some(),
                "delete" => content.is_none() && revision.is_some(),
                _ => false,
            };
            if !known {
                return self.stray();
            }
            actions.push((word, path, content, revision));
        }
        if !self.writes_on(&branch) {
            return answer(
                400,
                &json!({"message": "You can only create or edit files when you are on a branch"}),
            );
        }
        if self.busy > 0 {
            self.busy -= 1;
            return answer(409, &json!({"message": "the branch moved on"}));
        }
        for (_, path, _, revision) in &actions {
            let held = self.files.get(path).map(|file| file.commit.as_str());
            if let (Some(held), Some(revision)) = (held, revision)
                && held != revision
            {
                return answer(
                    400,
                    &json!({"message": "You are attempting to update a file that has changed since you started editing it."}),
                );
            }
        }
        if let Some(landing) = self.landing.take() {
            self.commit_files(landing);
        }
        for (word, path, _, _) in &actions {
            let message = match (word.as_str(), self.files.contains_key(path)) {
                ("create", true) => "A file with this name already exists",
                ("update" | "delete", false) => "A file with this name doesn't exist",
                _ => continue,
            };
            return answer(400, &json!({"message": message}));
        }
        let changes = actions
            .into_iter()
            .map(|(_, path, content, _)| (path, content))
            .collect();
        self.messages.push(message);
        let commit = self.commit_files(changes);
        answer(201, &json!({"id": commit, "short_id": &commit[..8]}))
    }

    /// Writes `changes`, each file to what it holds or away where it holds
    /// nothing, as one commit, and answers its id.
    fn commit_files(&mut self, changes: Changes) -> String {
        let commit = self.commit();
        // A commit is made on the branch, which is there from then on.
        self.branch = Held::Branch;
        for (path, content) in changes {
            match content {
                Some(content) => {
                    let file = File {
                        content,
                        commit: commit.clone(),
                    };
                    self.files.insert(path, file);
                }
                None => {
                    self.files.remove(&path);
                }
            }
        }
        self.history.insert(commit.clone(), self.files.clone());
        commit
    }

    /// Writes `written` at `path`, as one commit, and answers its id.
    fn wrote(&mut self, path: &str, written: &Written) -> String {
        self.messages.push(written.message.clone());
        self.commit_files(vec![(path.to_owned(), written.content.clone())])
    }

    /// Every entry below `below` at `reference`, however deep, by its path
    /// from the root: its path, its sha, and whether it is a directory.
    /// Nothing where `below` is no directory.
    fn tree(&mut self, reference: &str, below: &str) -> Option<Vec<(String, String, bool)>> {
        let files = self.files_at(reference)?;
        let under = |path: &str| {
            below.is_empty()
                || path
                    .strip_prefix(below)
                    .is_some_and(|rest| rest.starts_with('/'))
        };
        let mut directories = BTreeSet::new();
        let mut entries = Vec::new();
        for (path, file) in files {
            if !under(path) {
                continue;
            }
            let mut at = path.as_str();
            while let Some((directory, _)) = at.rsplit_once('/') {
                if under(directory) {
                    directories.insert(directory.to_owned());
                }
                at = directory;
            }
            entries.push((path.clone(), blob(&file.content), false));
        }
        if !below.is_empty() && entries.is_empty() {
            return None;
        }
        entries.extend(directories.into_iter().map(|directory| {
            let sha = blob(directory.as_bytes());
            (directory, sha, true)
        }));
        entries.sort();
        if let Some(path) = self.vanishing_after_tree.take() {
            self.commit_files(vec![(path, None)]);
        }
        Some(entries)
    }

    /// What comes before a write: the file that vanishes then is taken
    /// away, and the status it is refused with, where it is, answered.
    fn before_write(&mut self) -> Option<Response> {
        if let Some(path) = self.vanishing_before_write.take() {
            self.files.remove(&path);
        }
        let status = self.failing_write.take()?;
        Some(answer(status, &json!({"message": "the write failed"})))
    }

    fn stray(&mut self) -> Response {
        self.strays
            .push("a write the model does not read".to_owned());
        answer(400, &json!({"message": "the model does not read this"}))
    }
}

/// What a write asks for: its branch, its message, what it holds where it
/// writes a file, and the revision it names.
struct Written {
    branch: String,
    message: String,
    content: Option<Vec<u8>>,
    revision: Option<String>,
}

impl Written {
    /// The write `body` asks for, with its message named `message`, and the
    /// file `file` names: its `content` and its revision named `revision`.
    fn of(body: &Value, message: &str, file: &Value, revision: &str) -> Option<Self> {
        let text = |of: &Value, name: &str| of.get(name).and_then(Value::as_str).map(str::to_owned);
        let content = match file.get("content") {
            Some(content) => Some(decode_base64(content.as_str()?)?),
            None => None,
        };
        Some(Self {
            branch: text(body, "branch")?,
            message: text(body, message)?,
            content,
            revision: text(file, revision),
        })
    }
}

/// Those of `entries`, each below `below`, that `query` asks for: every one
/// where it asks for the levels below too, and else those of the directory
/// itself.
fn level(
    entries: Vec<(String, String, bool)>,
    below: &str,
    query: &BTreeMap<String, String>,
) -> Vec<(String, String, bool)> {
    let deep = query.contains_key("recursive");
    let inside = |path: &str| {
        path.strip_prefix(below)
            .unwrap_or(path)
            .trim_start_matches('/')
            .contains('/')
    };
    entries
        .into_iter()
        .filter(|(path, _, _)| deep || !inside(path))
        .collect()
}

/// The page `query` asks for of `entries`, and whether they are more than
/// a page holds.
fn paged(entries: &[Value], query: &BTreeMap<String, String>) -> (Vec<Value>, bool) {
    let size: usize = query
        .get("per_page")
        .map_or(Ok(100), |size| size.parse())
        .unwrap();
    let page: usize = query
        .get("page")
        .map_or(Ok(1), |page| page.parse())
        .unwrap();
    let from = (page - 1) * size;
    let page: Vec<Value> = entries.iter().skip(from).take(size).cloned().collect();
    (page, entries.len() > size)
}

/// The sha of the blob that holds `content`: the same for the same bytes, as
/// git's is.
fn blob(content: &[u8]) -> String {
    let mut hasher = DefaultHasher::new();
    content.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// `written`, each `%` and the two hexadecimal digits after it read as the
/// byte they write.
fn decoded(written: &str) -> String {
    let bytes = written.as_bytes();
    let mut read = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if let (b'%', Some(digits)) = (bytes[at], bytes.get(at + 1..at + 3)) {
            let digits = std::str::from_utf8(digits).unwrap();
            read.push(u8::from_str_radix(digits, 16).unwrap());
            at += 3;
        } else {
            read.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8(read).unwrap()
}

/// A response of `status` with the JSON `body`.
fn answer(status: u16, body: &Value) -> Response {
    let mut headers = Headers::new();
    headers.add("Content-Type", SecretText::plain("application/json"));
    Response::new(status, headers, body.to_string())
}

#[cfg(test)]
mod several;
