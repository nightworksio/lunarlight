//! What the model answers of the APIs that read or write several files at
//! once: GitHub's and GitLab's GraphQL APIs, which read many blobs a query,
//! and GitHub's, which writes many files a mutation, GitHub's Git data API and Forgejo's API of changed files, which write
//! several files a commit.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use lunarlight_encoding::decode_base64;
use lunarlight_forge::Forge;
use lunarlight_http::{Method, Response};
use serde_json::{Value, json};

use super::{File, Held, State, answer, blob};

/// The node id GitHub's GraphQL API names the repository by.
const NODE: &str = "R_1";

impl State {
    /// GitHub's or GitLab's answer to a query of its GraphQL API, as much
    /// of it as the store asks: GitHub's blobs, each by an expression under
    /// an alias, and GitLab's blobs of many paths at one reference.
    pub(super) fn graphql(&mut self, forge: Forge, body: &Value) -> Option<Response> {
        if let Some(status) = self.refusing_graphql {
            return Some(answer(
                status,
                &json!({"message": "Resource not accessible by integration"}),
            ));
        }
        let query = body.get("query")?.as_str()?;
        let variables = body.get("variables")?;
        if let Some(input) = variables.get("input") {
            if query.contains("updateRefs(input: $input) { clientMutationId }") {
                return self.moved(input);
            }
            return self.graphed(query, input);
        }
        if forge == Forge::GitHub && query.contains("ref(qualifiedName: $ref)") {
            return self.graphed_head(query, variables);
        }
        let text = |name: &str| variables.get(name).and_then(Value::as_str);
        // A file's text, where it is UTF-8, and its size.
        let blob = |files: &BTreeMap<String, File>, path: &str| {
            let file = files.get(path)?;
            Some((
                String::from_utf8(file.content.clone()).ok(),
                file.content.len(),
            ))
        };
        let data = match forge {
            Forge::GitHub => {
                if (text("owner"), text("name")) != (Some("acme"), Some("app")) {
                    return None;
                }
                let mut repository = serde_json::Map::new();
                for at in 0.. {
                    let alias = format!("f{at}");
                    let Some(expression) = text(&alias) else {
                        break;
                    };
                    let asked = format!(
                        "{alias}: object(expression: ${alias}) {{ ... on Blob {{ text isBinary isTruncated byteSize }} }}"
                    );
                    if !query.contains(&asked) {
                        return None;
                    }
                    let (reference, path) = expression.split_once(':')?;
                    let read = self.files_at(reference).and_then(|files| blob(files, path));
                    let node = match read {
                        Some((text, size)) => json!({
                            "isBinary": text.is_none(),
                            "text": text,
                            "isTruncated": false,
                            "byteSize": size,
                        }),
                        None => Value::Null,
                    };
                    repository.insert(alias, node);
                }
                json!({"repository": repository})
            }
            Forge::GitLab => {
                let asked = "blobs(ref: $ref, paths: $paths, first: 100) { nodes { path rawTextBlob size } }";
                if text("path") != Some("acme/app") || !query.contains(asked) {
                    return None;
                }
                let files = self.files_at(text("ref")?);
                let nodes: Vec<Value> = variables
                    .get("paths")?
                    .as_array()?
                    .iter()
                    .filter_map(|path| {
                        let path = path.as_str()?;
                        let (text, size) = blob(files?, path)?;
                        // GitLab writes a large number as its decimal text.
                        Some(json!({"path": path, "rawTextBlob": text, "size": size.to_string()}))
                    })
                    .collect();
                json!({"project": {"repository": {"blobs": {"nodes": nodes}}}})
            }
            Forge::Forgejo => return None,
        };
        Some(answer(200, &json!({ "data": data })))
    }

    /// GitHub's answer to a query of the branch's head, as late as it
    /// answers the branch, and of each file asked for at it, beside the
    /// repository's node id where it is asked for.
    fn graphed_head(&self, query: &str, variables: &Value) -> Option<Response> {
        let text = |name: &str| variables.get(name).and_then(Value::as_str);
        if text("ref") != Some("refs/heads/state") {
            return None;
        }
        let mut target = serde_json::Map::new();
        target.insert("oid".to_owned(), format!("{:040x}", self.seen()).into());
        for at in 0.. {
            let Some(path) = text(&format!("p{at}")) else {
                break;
            };
            if !query.contains(&format!("f{at}: file(path: $p{at}) {{ type mode oid }}")) {
                return None;
            }
            let file = self.files_at("state").and_then(|files| files.get(path));
            let entry = file.map_or(
                Value::Null,
                |file| json!({"type": "blob", "mode": 0o100_644, "oid": blob(&file.content)}),
            );
            target.insert(format!("f{at}"), entry);
        }
        let head = match self.branch {
            Held::Branch => json!({ "target": target }),
            Held::Elsewhere | Held::Empty => Value::Null,
        };
        let mut repository = json!({ "ref": head });
        if query.contains("{ id ref(") {
            repository["id"] = NODE.into();
        }
        let data = json!({ "repository": repository });
        Some(answer(200, &json!({ "data": data })))
    }

    /// GitHub's answer to the mutation that writes a commit of many files
    /// on the branch, only where it is at the head the mutation names.
    fn graphed(&mut self, query: &str, input: &Value) -> Option<Response> {
        if !query.contains("createCommitOnBranch(input: $input) { commit { oid } }")
            || input.pointer("/branch/branchName")?.as_str()? != "state"
        {
            return None;
        }
        if let Some(refused) = self.before_write() {
            return Some(refused);
        }
        if self.read_only {
            let said = "Resource not accessible by personal access token";
            let error =
                json!({"type": "FORBIDDEN", "path": ["createCommitOnBranch"], "message": said});
            return Some(answer(
                200,
                &json!({"data": {"createCommitOnBranch": null}, "errors": [error]}),
            ));
        }
        let stale = input.get("expectedHeadOid")?.as_str()? != self.head();
        if stale || self.busy > 0 {
            self.busy = self.busy.saturating_sub(1);
            let error = json!({"type": "STALE_DATA", "message": "the branch moved on"});
            return Some(answer(
                200,
                &json!({"data": {"createCommitOnBranch": null}, "errors": [error]}),
            ));
        }
        let mut changes = Vec::new();
        for file in input.pointer("/fileChanges/additions")?.as_array()? {
            let content = decode_base64(file.get("contents")?.as_str()?)?;
            changes.push((file.get("path")?.as_str()?.to_owned(), Some(content)));
        }
        for file in input.pointer("/fileChanges/deletions")?.as_array()? {
            changes.push((file.get("path")?.as_str()?.to_owned(), None));
        }
        let headline = input.pointer("/message/headline")?.as_str()?.to_owned();
        self.messages.push(headline);
        let commit = self.commit_files(changes);
        let written = json!({"createCommitOnBranch": {"commit": {"oid": commit}}});
        Some(answer(200, &json!({ "data": written })))
    }

    /// GitHub's answer to the mutation that moves the branch from the commit
    /// it is expected at alone to one its Git data API made on it.
    fn moved(&mut self, input: &Value) -> Option<Response> {
        let [update] = input.get("refUpdates")?.as_array()?.as_slice() else {
            return None;
        };
        if input.get("repositoryId")? != NODE
            || update.get("name")? != "refs/heads/state"
            || update.get("force")? != &Value::Bool(false)
        {
            return None;
        }
        let before = self.commit_of(update.get("beforeOid")?.as_str()?);
        let sha = update.get("afterOid")?.as_str()?;
        if before != self.head() || !self.moved_to(sha)? {
            let error = json!({"type": "UNPROCESSABLE", "path": ["updateRefs"], "message": "the branch moved on"});
            return Some(answer(
                200,
                &json!({"data": {"updateRefs": null}, "errors": [error]}),
            ));
        }
        let moved = json!({"updateRefs": {"clientMutationId": null}});
        Some(answer(200, &json!({ "data": moved })))
    }

    /// The commit of the branch `sha` is: one GitHub's Git data API made is
    /// the branch's by a sha of its own.
    fn commit_of(&self, sha: &str) -> String {
        self.landed
            .get(sha)
            .cloned()
            .unwrap_or_else(|| sha.to_owned())
    }

    /// GitHub's comparison of the two commits `compared` names, as
    /// `base...head`: how many each holds past the other on the branch's
    /// one line of commits, one its Git data API made counted as the
    /// branch's it is. Not found where either is no commit the branch had.
    pub(super) fn compare(&self, compared: &str) -> Response {
        let counted = |sha: &str| {
            let commit = self.commit_of(sha);
            if commit != format!("{:040x}", 0) && !self.history.contains_key(&commit) {
                return None;
            }
            u64::from_str_radix(&commit, 16).ok()
        };
        let counts = compared
            .split_once("...")
            .and_then(|(base, head)| Some((counted(base)?, counted(head)?)));
        let Some((base, head)) = counts else {
            return answer(404, &json!({"message": "Not Found"}));
        };
        let status = match head.cmp(&base) {
            Ordering::Greater => "ahead",
            Ordering::Less => "behind",
            Ordering::Equal => "identical",
        };
        answer(
            200,
            &json!({
                "status": status,
                "ahead_by": head.saturating_sub(base),
                "behind_by": base.saturating_sub(head),
            }),
        )
    }

    /// GitHub's answer to a read of the commit `sha` for its tree.
    pub(super) fn commit_read(&self, sha: &str) -> Response {
        if self.history.contains_key(sha) {
            answer(200, &json!({"sha": sha, "tree": {"sha": "t"}}))
        } else {
            answer(404, &json!({"message": "Not Found"}))
        }
    }

    /// GitHub's answer to a step of a write of several files through its
    /// Git data API: a blob made, a tree of them made on the branch's, a
    /// commit of the tree made on the head it names, and the branch moved
    /// on to it only where it is still at that head, which is a fast
    /// forward; or a commit with no parent, and the branch made at it only
    /// where it is not there.
    pub(super) fn git_data(
        &mut self,
        method: Method,
        path: &str,
        body: &Value,
    ) -> Option<Response> {
        let made = |sha: &str| answer(201, &json!({ "sha": sha }));
        // GitHub's Git data API reads and makes nothing in a repository
        // that holds no commit.
        if self.branch == Held::Empty {
            return Some(answer(409, &json!({"message": "Git Repository is empty."})));
        }
        match (method, path) {
            (Method::Post, "/git/blobs") => {
                if body.get("encoding")?.as_str()? != "base64" {
                    return None;
                }
                let content = decode_base64(body.get("content")?.as_str()?)?;
                let sha = blob(&content);
                self.blobs.insert(sha.clone(), content);
                Some(made(&sha))
            }
            (Method::Post, "/git/trees") => {
                let mut changes = Vec::new();
                for entry in body.get("tree")?.as_array()? {
                    let path = entry.get("path")?.as_str()?.to_owned();
                    let content = match entry.get("sha")? {
                        Value::Null => None,
                        sha => Some(self.blobs.get(sha.as_str()?)?.clone()),
                    };
                    changes.push((path, content));
                }
                self.made += 1;
                let sha = format!("tree-{}", self.made);
                self.trees.insert(sha.clone(), changes);
                Some(made(&sha))
            }
            (Method::Post, "/git/commits") => {
                let tree = body.get("tree")?.as_str()?.to_owned();
                let message = body.get("message")?.as_str()?.to_owned();
                let parent = match body.get("parents")?.as_array()?.as_slice() {
                    [] => None,
                    [parent] => Some(parent.as_str()?.to_owned()),
                    _ => return None,
                };
                self.made += 1;
                let sha = format!("{:040x}", u64::MAX - self.made);
                self.pending.insert(sha.clone(), (tree, parent, message));
                Some(made(&sha))
            }
            (Method::Patch, "/git/refs/heads/state") => {
                if body.get("force")? != &Value::Bool(false) {
                    return None;
                }
                let sha = body.get("sha")?.as_str()?.to_owned();
                if !self.moved_to(&sha)? {
                    return Some(answer(
                        422,
                        &json!({"message": "Update is not a fast forward"}),
                    ));
                }
                Some(answer(
                    200,
                    &json!({"ref": "refs/heads/state", "object": {"sha": sha}}),
                ))
            }
            (Method::Post, "/git/refs") => {
                if body.get("ref")?.as_str()? != "refs/heads/state" {
                    return None;
                }
                let sha = body.get("sha")?.as_str()?.to_owned();
                let (tree, parent, message) = self.pending.remove(&sha)?;
                if parent.is_some() {
                    return None;
                }
                if self.branch == Held::Branch || std::mem::take(&mut self.taken) {
                    return Some(answer(422, &json!({"message": "Reference already exists"})));
                }
                self.lands(&sha, &tree, message)?;
                Some(answer(
                    201,
                    &json!({"ref": "refs/heads/state", "object": {"sha": sha}}),
                ))
            }
            _ => None,
        }
    }

    /// Whether the branch is moved on to the commit `sha` GitHub's Git data
    /// API made: not where it is busy with another's, or is not at that
    /// commit's parent.
    fn moved_to(&mut self, sha: &str) -> Option<bool> {
        let (tree, parent, message) = self.pending.remove(sha)?;
        if self.busy > 0 {
            self.busy -= 1;
            return Some(false);
        }
        if parent.map(|parent| self.commit_of(&parent)) != Some(self.head()) {
            return Some(false);
        }
        self.lands(sha, &tree, message)?;
        Some(true)
    }

    /// Makes the commit `sha` of the tree `tree` the branch's.
    fn lands(&mut self, sha: &str, tree: &str, message: String) -> Option<()> {
        let changes = self.trees.remove(tree)?;
        self.messages.push(message);
        let commit = self.commit_files(changes);
        let files = self.history.get(&commit)?.clone();
        self.history.insert(sha.to_owned(), files);
        self.landed.insert(sha.to_owned(), commit);
        Some(())
    }

    /// Forgejo's answer to a write of several files through its API of
    /// changed files: each made only where none is, and replaced or
    /// removed only at the blob sha it names.
    pub(super) fn forgejo_files(&mut self, body: &Value) -> Option<Response> {
        let text = |of: &Value, name: &str| of.get(name).and_then(Value::as_str).map(str::to_owned);
        let branch = text(body, "branch")?;
        let message = text(body, "message")?;
        if !self.writes_on(&branch) {
            return Some(answer(404, &json!({"message": "Branch not found"})));
        }
        if self.busy > 0 {
            self.busy -= 1;
            return Some(answer(409, &json!({"message": "the branch moved on"})));
        }
        let mut changes = Vec::new();
        for file in body.get("files")?.as_array()? {
            let (operation, path) = (text(file, "operation")?, text(file, "path")?);
            let content = match text(file, "content") {
                Some(content) => Some(decode_base64(&content)?),
                None => None,
            };
            let held = self.files.get(&path).map(|file| blob(&file.content));
            let status = match (operation.as_str(), held, text(file, "sha"), &content) {
                ("create", None, None, Some(_)) => None,
                ("create", Some(_), None, Some(_)) => Some(422),
                ("update" | "delete", None, Some(_), _) => Some(404),
                ("update", Some(held), Some(sha), Some(_))
                | ("delete", Some(held), Some(sha), None)
                    if held == sha =>
                {
                    None
                }
                ("update", Some(_), Some(_), Some(_)) | ("delete", Some(_), Some(_), None) => {
                    Some(422)
                }
                _ => return None,
            };
            if let Some(status) = status {
                return Some(answer(
                    status,
                    &json!({"message": "the file is not what the write expects"}),
                ));
            }
            changes.push((path, content));
        }
        self.messages.push(message);
        let commit = self.commit_files(changes);
        Some(answer(
            201,
            &json!({"files": [], "commit": {"sha": commit}}),
        ))
    }
}
