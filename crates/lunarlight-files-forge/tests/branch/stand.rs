//! One repository on GitHub, GitLab or Forgejo, as much of each API as a
//! branch's files ask for, answered in this process: so the suite of every
//! files port, and each race the handle is written against, runs on every
//! test run with no network and no forge.
//!
//! It keeps every commit, each with the files it left and the paths it
//! changed, so a read is answered at a commit as well as at the branch, and
//! a path is told its last commit. It answers each forge's own shapes and
//! statuses: a file with its blob's sha, and on GitLab the last commit that
//! changed it; a directory one level deep, which GitLab answers with no
//! entry where none is there; a tree however deep, which GitHub cuts
//! short past a limit and says so; and a write refused where it names a
//! file that changed, is there where it was to be made, or is gone.
//!
//! GitLab's commit compares each `last_commit_id` first and makes the
//! commit after, and a writer told to land between the two lands there,
//! which is the gap a branch's guard closes.
//!
//! A request it does not read is answered `400` and kept as a stray. Each
//! answer is handed over only once its future was told to wait, so calls
//! that run together take turns between a request and its answer.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::future::Future;
use std::sync::{Mutex, MutexGuard, PoisonError};

use lunarlight_encoding::percent;
use lunarlight_forge::{Api, Forge, Repository};
use lunarlight_http::{Http, HttpError, Method, Request, Response, UnansweredKind};
use lunarlight_testkit::a_turn;
use lunarlight_testkit::exchange::response;
use serde_json::{Value, json};

/// The branch the files are kept on.
pub const BRANCH: &str = "state";

/// The mode git gives a plain file.
pub const PLAIN: &str = "100644";

/// The request that moves GitHub's branch from the commit it is expected at,
/// as [`Stand::asked`] keeps it: by the field its GraphQL API is asked, as
/// every request of that API is of one method and path.
pub const COMPARING_MOVE: &str = "POST /graphql updateRefs";

/// The request that writes several files on `forge` as one commit, by its
/// method and path: on GitHub the last rung, which moves the branch.
pub fn several_of(forge: Forge) -> &'static str {
    match forge {
        Forge::GitHub => COMPARING_MOVE,
        Forge::GitLab => "POST /repository/commits",
        Forge::Forgejo => "POST /contents",
    }
}

/// What GitHub answers a move it refuses with.
const NOT_MOVED: &str = r#"{"data":{"updateRefs":null},"errors":[{"type":"UNPROCESSABLE","path":["updateRefs"],"message":"the branch moved on"}]}"#;

/// What a writer changes: each path to what it holds, or away.
pub type Changes = Vec<(String, Option<Vec<u8>>)>;

/// A file as a commit left it.
#[derive(Clone)]
struct Blob {
    content: Vec<u8>,
    mode: &'static str,
    /// The last commit that changed it, which GitLab compares.
    last: String,
}

/// A commit: the files it left, the paths it changed, and what it follows.
#[derive(Clone, Default)]
struct Commit {
    files: BTreeMap<String, Blob>,
    changed: Vec<String>,
    parent: Option<String>,
    number: u64,
}

/// What a request to come is answered with, in place of the forge.
enum Scripted {
    Status(u16, &'static str),
    Unanswered,
}

#[derive(Default)]
struct State {
    commits: BTreeMap<String, Commit>,
    /// Every head the branch had, the first one first.
    heads: Vec<String>,
    made: u64,
    lag: usize,
    scripted: VecDeque<(String, Scripted)>,
    /// What another writer changes as the next write is asked for.
    racing: VecDeque<Changes>,
    /// What another writer changes between GitLab's compare and its commit.
    landing: Option<Changes>,
    /// The blobs GitHub's Git data API made, by their sha.
    blobs: BTreeMap<String, Vec<u8>>,
    /// The trees it made: the tree each is on, and what it changes.
    trees: BTreeMap<String, (String, Changes)>,
    /// The commits it made that the branch is not at: the tree, the
    /// parent and the message of each.
    pending: BTreeMap<String, (String, String, String)>,
    asked: Vec<String>,
    strays: Vec<String>,
    messages: Vec<String>,
    /// The author each write named, by name, as GitHub, Forgejo and GitLab
    /// each take one.
    authors: Vec<String>,
    /// The committer each write named, by name.
    committers: Vec<String>,
    /// How many entries GitHub answers of a tree listed however deep,
    /// before it cuts it short.
    cut: Option<usize>,
}

/// One repository on one forge, in this process.
pub struct Stand {
    forge: Forge,
    repository: Repository,
    state: Mutex<State>,
}

/// The sha of the blob that holds `content`: the same for the same bytes,
/// as git's is.
fn blob_of(content: &[u8]) -> String {
    let sum = content.iter().fold(0xcbf2_9ce4_8422_2325_u64, |sum, byte| {
        (sum ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("b{sum:039x}")
}

/// The text `of` holds at `name`, or nothing where it holds none there.
fn text(of: &Value, name: &str) -> Option<String> {
    Some(of.get(name)?.as_str()?.to_owned())
}

fn unescaped(written: &str) -> String {
    String::from_utf8(percent::decode(&written.replace('+', " "))).expect("a path is text")
}

fn said(status: u16, message: &str) -> Response {
    response(status, &[], json!({ "message": message }).to_string())
}

fn written(status: u16, body: &Value) -> Response {
    response(status, &[], body.to_string())
}

/// The fields of `query`, each name and what it holds.
fn fields(query: &str) -> BTreeMap<String, String> {
    query
        .split('&')
        .filter_map(|field| field.split_once('='))
        .map(|(name, value)| (name.to_owned(), unescaped(value)))
        .collect()
}

impl State {
    fn head(&self) -> Option<&String> {
        self.heads.last()
    }

    /// The commit `reference` names: a commit by its id, or the branch, as
    /// late as it is answered.
    fn resolved(&self, reference: &str) -> Option<&String> {
        if reference != BRANCH {
            return self.commits.get_key_value(reference).map(|(id, _)| id);
        }
        let behind = self.lag.min(self.heads.len().saturating_sub(1));
        self.heads.get(self.heads.len().checked_sub(behind + 1)?)
    }

    fn files_at(&self, reference: &str) -> Option<&BTreeMap<String, Blob>> {
        Some(&self.commits.get(self.resolved(reference)?)?.files)
    }

    /// What each forge answers of the one commit `sha`, by its id alone:
    /// GitHub a `422` where it holds none.
    fn single(&self, forge: Forge, sha: &str) -> Response {
        let Some(commit) = self.commits.get(sha) else {
            let odd = if forge == Forge::GitHub { 422 } else { 404 };
            return said(odd, "No commit found for SHA");
        };
        let parents: Vec<&String> = commit.parent.iter().collect();
        written(
            200,
            &match forge {
                Forge::GitLab => json!({ "id": sha, "message": "m", "parent_ids": parents }),
                _ => json!({
                    "sha": sha, "commit": { "message": "m" }, "tree": { "sha": "t" },
                }),
            },
        )
    }

    fn held(&self) -> BTreeMap<String, Blob> {
        self.head()
            .and_then(|head| self.commits.get(head))
            .map(|commit| commit.files.clone())
            .unwrap_or_default()
    }

    /// An id no commit has yet.
    fn fresh(&mut self) -> String {
        self.made += 1;
        format!("{:040x}", self.made)
    }

    /// Makes `changes` one commit on the head, with `message`, each file
    /// written with `mode`, and answers its id.
    fn commit(&mut self, changes: Changes, message: &str, mode: &'static str) -> String {
        let id = self.fresh();
        self.commit_as(&id, changes, message, mode);
        id
    }

    /// Makes `changes` the commit `id` on the head.
    fn commit_as(&mut self, id: &str, changes: Changes, message: &str, mode: &'static str) {
        let mut files = self.held();
        let touched = changes.iter().map(|(path, _)| path.clone()).collect();
        for (path, content) in changes {
            let Some(content) = content else {
                files.remove(&path);
                continue;
            };
            let last = id.to_owned();
            files.insert(
                path,
                Blob {
                    content,
                    mode,
                    last,
                },
            );
        }
        let commit = Commit {
            files,
            changed: touched,
            parent: self.head().cloned(),
            number: u64::try_from(self.heads.len()).unwrap() + 1,
        };
        self.commits.insert(id.to_owned(), commit);
        self.heads.push(id.to_owned());
        self.messages.push(message.to_owned());
    }

    /// The page `query` asks for of `entries`, and whether more follow.
    fn page(entries: Vec<Value>, query: &BTreeMap<String, String>) -> (Vec<Value>, bool) {
        let number = |name: &str, or: usize| query.get(name).map_or(or, |n| n.parse().unwrap());
        let (size, page) = (number("per_page", 100), number("page", 1));
        let skipped = size * (page - 1);
        let more = entries.len() > skipped + size;
        (entries.into_iter().skip(skipped).take(size).collect(), more)
    }

    /// Whether a write's `word` goes with whether it holds content and
    /// names a revision: a file made holds content and names none, one
    /// replaced does both, and one removed names a revision alone.
    fn reads(word: &str, content: bool, named: bool) -> bool {
        match word {
            "create" => content && !named,
            "update" => content && named,
            "delete" => !content && named,
            _ => false,
        }
    }

    /// The first refusal of a write of `actions` on the head, each a word,
    /// a path, and the revision it names: `changed` where a file is at
    /// another revision than named, `exists` where one is made where
    /// something is, and `gone` where one replaced or removed is not there.
    fn refusal(
        &self,
        actions: &[(String, String, Option<String>)],
        revision_of: impl Fn(&Blob) -> String,
    ) -> Option<&'static str> {
        let files = self.held();
        actions.iter().find_map(|(word, path, named)| {
            match (word.as_str(), files.get(path), named) {
                ("create", None, _) if !self.blocked(path) => None,
                ("create", _, _) => Some("exists"),
                (_, None, _) => Some("gone"),
                (_, Some(blob), Some(named)) if revision_of(blob) == *named => None,
                _ => Some("changed"),
            }
        })
    }

    /// What `directory` holds at `reference`, one level deep: each name,
    /// git's type and mode of it, its sha, and its size where it is a blob.
    /// Nothing where the reference names no commit; no entry where no
    /// directory is there.
    fn listed(&self, reference: &str, directory: &str) -> Option<Vec<(String, Value)>> {
        let files = self.files_at(reference)?;
        let mut names = BTreeSet::new();
        let mut entries = Vec::new();
        for (path, blob) in files {
            let rest = match directory {
                "" => path.as_str(),
                directory => match path
                    .strip_prefix(directory)
                    .map(|rest| rest.strip_prefix('/'))
                {
                    Some(Some(rest)) => rest,
                    _ => continue,
                },
            };
            let (name, deeper) = rest
                .split_once('/')
                .map_or((rest, false), |(name, _)| (name, true));
            if !names.insert(name.to_owned()) {
                continue;
            }
            let at = if directory.is_empty() {
                name.to_owned()
            } else {
                format!("{directory}/{name}")
            };
            let entry = if deeper {
                json!({ "mode": "040000", "type": "tree", "sha": blob_of(at.as_bytes()) })
            } else {
                let kind = if blob.mode == "160000" {
                    "commit"
                } else {
                    "blob"
                };
                json!({
                    "mode": blob.mode, "type": kind, "sha": blob_of(&blob.content),
                    "size": blob.content.len(),
                })
            };
            entries.push((at, entry));
        }
        Some(entries)
    }

    /// What lies below `directory` at `reference`, however deep: each
    /// directory and each file, as [`listed`](Self::listed) names one, in
    /// the order of their paths.
    fn below(&self, reference: &str, directory: &str) -> Option<Vec<(String, Value)>> {
        let mut all = Vec::new();
        let mut open = vec![directory.to_owned()];
        while let Some(at) = open.pop() {
            for (path, entry) in self.listed(reference, &at)? {
                if entry["type"] == "tree" {
                    open.push(path.clone());
                }
                all.push((path, entry));
            }
        }
        all.sort_by(|one, other| one.0.cmp(&other.0));
        Some(all)
    }

    /// Whether git has no file at `path`: a directory stands there, or a
    /// file stands on the way.
    fn blocked(&self, path: &str) -> bool {
        let files = self.held();
        let below = format!("{path}/");
        let directory = files.keys().any(|held| held.starts_with(&below));
        let mut way = path;
        let mut through = false;
        while let Some((above, _)) = way.rsplit_once('/') {
            through |= files.contains_key(above);
            way = above;
        }
        directory || through
    }

    /// The newest commit reachable from `reference` that changed `path` or
    /// anything below it.
    fn last_of(&self, reference: &str, path: &str) -> Option<(&String, &Commit)> {
        let below = format!("{path}/");
        let mut at = self.resolved(reference);
        while let Some(id) = at {
            let commit = self.commits.get(id)?;
            if commit
                .changed
                .iter()
                .any(|changed| changed == path || changed.starts_with(&below))
            {
                return Some((id, commit));
            }
            at = commit.parent.as_ref();
        }
        None
    }

    fn stray(&mut self, line: &str) -> Response {
        self.strays.push(line.to_owned());
        said(400, "the stand-in does not read this")
    }
}

/// When the commit of `number` was committed, each a second after the one
/// before.
pub fn committed_at(number: u64) -> String {
    format!("2026-03-01T10:{:02}:{:02}Z", number / 60, number % 60)
}

impl Stand {
    /// A repository on `forge` whose branch [`BRANCH`] holds one commit,
    /// of a `README.md` another wrote.
    pub fn new(forge: Forge) -> Self {
        let stand = Self::without_branch(forge);
        stand.put("README.md", b"What the branch holds.\n");
        stand
    }

    /// A repository on `forge` with no branch [`BRANCH`].
    pub fn without_branch(forge: Forge) -> Self {
        let api = match forge {
            Forge::GitHub => Api::github(),
            Forge::GitLab => Api::gitlab(),
            Forge::Forgejo => Api::codeberg(),
        };
        Self {
            forge,
            repository: api.repository("acme/app").unwrap(),
            state: Mutex::default(),
        }
    }

    /// The repository the stand-in answers for.
    pub fn repository(&self) -> Repository {
        self.repository.clone()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Puts `content` at `path`, as another writer's commit would.
    pub fn put(&self, path: &str, content: &[u8]) -> String {
        self.planted(path, content, PLAIN)
    }

    /// Puts `content` at `path` with git's `mode`: an executable file
    /// (`100755`), a symbolic link (`120000`) or a submodule (`160000`).
    pub fn planted(&self, path: &str, content: &[u8], mode: &'static str) -> String {
        let changes = vec![(path.to_owned(), Some(content.to_vec()))];
        self.state().commit(changes, "Another writer", mode)
    }

    /// What the file at `path` holds at the head, where there is one.
    pub fn file(&self, path: &str) -> Option<Vec<u8>> {
        self.state()
            .held()
            .get(path)
            .map(|blob| blob.content.clone())
    }

    /// Every path the head holds.
    pub fn paths(&self) -> Vec<String> {
        self.state().held().into_keys().collect()
    }

    /// The head of the branch.
    pub fn head(&self) -> String {
        self.state().head().cloned().unwrap_or_default()
    }

    /// What a write names to replace the file at `path`.
    pub fn revision(&self, path: &str) -> Option<String> {
        let held = self.state().held();
        let blob = held.get(path)?;
        Some(if self.forge == Forge::GitLab {
            blob.last.clone()
        } else {
            blob_of(&blob.content)
        })
    }

    /// Answers each read of the branch as it was `commits` commits before
    /// its head, as GitHub may answer one after a write it took.
    pub fn lagging(&self, commits: usize) {
        self.state().lag = commits;
    }

    /// Forgets the commit `id`, as a forge does one no branch reaches any
    /// more once it has cleaned up after a push by force.
    pub fn pruned(&self, id: &str) {
        self.state().commits.remove(id);
    }

    /// Has GitHub answer a tree listed however deep with its first
    /// `entries` alone, and say that it cut the tree short, where the tree
    /// holds more.
    pub fn cutting(&self, entries: usize) {
        self.state().cut = Some(entries);
    }

    /// Answers the next request whose method and path hold `needle` with
    /// `status` and `body`, in place of the forge.
    pub fn answering(&self, needle: &str, status: u16, body: &'static str) {
        let scripted = (needle.to_owned(), Scripted::Status(status, body));
        self.state().scripted.push_back(scripted);
    }

    /// Answers the next request whose method and path hold `needle`, a
    /// write, as refused because the branch moved on: as GitHub's GraphQL
    /// API says it, or by the status every REST API does.
    pub fn conflicting(&self, needle: &str) {
        let (status, body) = match needle {
            COMPARING_MOVE => (200, NOT_MOVED),
            _ => (409, r#"{"message":"the branch moved on"}"#),
        };
        self.answering(needle, status, body);
    }

    /// Answers the next request whose method and path hold `needle` with
    /// nothing, as a connection that broke.
    pub fn unanswered(&self, needle: &str) {
        let scripted = (needle.to_owned(), Scripted::Unanswered);
        self.state().scripted.push_back(scripted);
    }

    /// Has another writer commit `changes` as the next write is asked for,
    /// before it is compared: after the handle read, before it writes.
    pub fn racing(&self, changes: &[(&str, Option<&[u8]>)]) {
        self.state().racing.push_back(owned(changes));
    }

    /// Has another writer commit `changes` between GitLab's compare of the
    /// next commit's revisions and the commit itself.
    pub fn landing(&self, changes: &[(&str, Option<&[u8]>)]) {
        self.state().landing = Some(owned(changes));
    }

    /// Each request, as its method and its URL below the repository.
    pub fn asked(&self) -> Vec<String> {
        self.state().asked.clone()
    }

    /// How many requests were asked whose method and URL hold `needle`.
    pub fn count(&self, needle: &str) -> usize {
        self.asked()
            .iter()
            .filter(|line| line.contains(needle))
            .count()
    }

    /// Each request the stand-in did not read.
    pub fn strays(&self) -> Vec<String> {
        self.state().strays.clone()
    }

    /// The name of the author each write named, the first one first.
    pub fn authors(&self) -> Vec<String> {
        self.state().authors.clone()
    }

    /// The name of the committer each write named, the first one first.
    pub fn committers(&self) -> Vec<String> {
        self.state().committers.clone()
    }

    /// The message of each commit, the first one first.
    pub fn messages(&self) -> Vec<String> {
        self.state().messages.clone()
    }

    fn answer(&self, request: &Request) -> Result<Response, HttpError> {
        let url = request.url.expose();
        let below = url
            .strip_prefix(self.repository.url())
            .unwrap_or(url.as_str());
        let body: Value = serde_json::from_slice(&request.body).unwrap_or(Value::Null);
        let graphql =
            self.forge == Forge::GitHub && url.as_str() == "https://api.github.com/graphql";
        let line = if graphql {
            let moves = body.pointer("/variables/input").is_some();
            let field = if moves { "updateRefs" } else { "repository" };
            format!("POST /graphql {field}")
        } else {
            format!("{} {below}", request.method.as_str())
        };
        let mut state = self.state();
        state.asked.push(line.clone());
        let scripted = state
            .scripted
            .iter()
            .position(|(needle, _)| line.contains(needle));
        match scripted.and_then(|at| state.scripted.remove(at)) {
            Some((_, Scripted::Status(status, body))) => return Ok(response(status, &[], body)),
            Some((_, Scripted::Unanswered)) => {
                let broken = UnansweredKind::Broken;
                return Err(HttpError::new(broken, &request.url, "the stand-in hung up"));
            }
            None => {}
        }
        let named = |pointer: &str| body.pointer(pointer).and_then(Value::as_str);
        if let Some(author) = named("/author/name").or_else(|| named("/author_name")) {
            state.authors.push(author.to_owned());
        }
        if let Some(committer) = named("/committer/name") {
            state.committers.push(committer.to_owned());
        }
        let (path, query) = below.split_once('?').unwrap_or((below, ""));
        let query = fields(query);
        if request.method != Method::Get {
            for changes in std::mem::take(&mut state.racing) {
                state.commit(changes, "Another writer", PLAIN);
            }
        }
        let answered = if graphql {
            state.graphql(&body)
        } else if self.forge == Forge::GitLab {
            state.lab(request.method, path, &query, &body)
        } else {
            state.hub(self.forge, request.method, path, &query, &body)
        };
        Ok(answered.unwrap_or_else(|| state.stray(&line)))
    }
}

fn owned(changes: &[(&str, Option<&[u8]>)]) -> Changes {
    changes
        .iter()
        .map(|(path, content)| ((*path).to_owned(), content.map(<[u8]>::to_vec)))
        .collect()
}

impl Http for Stand {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        let answer = self.answer(&request);
        async move {
            a_turn().await;
            answer
        }
    }
}

mod hub;
mod lab;
