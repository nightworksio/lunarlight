//! What the stand-in answers as GitHub and as Forgejo.

use std::collections::BTreeMap;

use lunarlight_encoding::{decode_base64, encode_base64};
use lunarlight_forge::Forge;
use lunarlight_http::{Method, Response};
use lunarlight_testkit::exchange::response;
use serde_json::{Value, json};

use super::{
    BRANCH, Blob, NOT_MOVED, PLAIN, State, blob_of, committed_at, said, text, unescaped, written,
};

/// The node id GitHub's GraphQL API names the repository by.
const NODE: &str = "R_1";

/// The sha of the tree the commit `id` holds.
fn tree_of(id: &str) -> String {
    format!("t-{id}")
}

impl State {
    /// GitHub's or Forgejo's answer to `method` at `path`.
    pub(super) fn hub(
        &mut self,
        forge: Forge,
        method: Method,
        path: &str,
        query: &BTreeMap<String, String>,
        body: &Value,
    ) -> Option<Response> {
        if let Some(branch) = path.strip_prefix("/branches/") {
            return Some(self.hub_branch(forge, &unescaped(branch)));
        }
        if let (Some(tree), Method::Get) = (path.strip_prefix("/git/trees/"), method) {
            return Some(self.hub_tree(forge, &unescaped(tree), query));
        }
        let of_one = match forge {
            Forge::GitHub => "/commits/",
            _ => "/git/commits/",
        };
        if let (Some(sha), Method::Get) = (path.strip_prefix(of_one), method) {
            return Some(self.single(forge, &unescaped(sha)));
        }
        let read = method == Method::Get && path.starts_with("/git/commits/");
        if read || (path.starts_with("/git/") && forge == Forge::GitHub) {
            return self.ladder(method, path, body);
        }
        if path == "/commits" && method == Method::Get {
            return self.hub_last(query);
        }
        if path == "/contents" && method == Method::Post && forge == Forge::Forgejo {
            return self.hub_several(body);
        }
        let file = unescaped(path.strip_prefix("/contents/")?);
        if method == Method::Get {
            return Some(self.hub_file(&file, query.get("ref")?));
        }
        self.hub_write(forge, method, &file, body)
    }

    fn hub_branch(&self, forge: Forge, name: &str) -> Response {
        let head = if name == BRANCH {
            self.resolved(name)
        } else {
            None
        };
        let Some(head) = head else {
            return said(404, "Branch not found");
        };
        let commit = match forge {
            Forge::GitHub => json!({ "sha": head, "commit": { "tree": { "sha": tree_of(head) } } }),
            _ => json!({ "id": head }),
        };
        written(
            200,
            &json!({ "name": name, "commit": commit, "protected": false }),
        )
    }

    /// The tree of one directory, or of all below it where the query
    /// says `recursive`, each path from the directory listed: GitHub's in
    /// one answer, cut short where it is told to, and Forgejo's page by
    /// page.
    fn hub_tree(&self, forge: Forge, tree: &str, query: &BTreeMap<String, String>) -> Response {
        let deep = query.contains_key("recursive");
        let (reference, directory) = tree.split_once(':').unwrap_or((tree, ""));
        let listed = if deep {
            self.below(reference, directory)
        } else {
            self.listed(reference, directory)
        };
        let listed = listed.unwrap_or_default();
        if listed.is_empty() && (!directory.is_empty() || self.resolved(reference).is_none()) {
            // What each forge answers a tree that is not there with:
            // Forgejo `400` whatever is missing, and GitHub `422` for a
            // file and for a whole tree of no commit, else `404`.
            let file = |files: &BTreeMap<String, Blob>| files.contains_key(directory);
            let odd = match (forge, directory) {
                (Forge::Forgejo, _) => 400,
                (_, "") if deep => 422,
                _ if self.files_at(reference).is_some_and(file) => 422,
                _ => 404,
            };
            return said(odd, "it finds no tree");
        }
        let from = format!("{directory}/");
        let entries: Vec<Value> = listed
            .into_iter()
            .map(|(at, mut entry)| {
                entry["path"] = json!(at.strip_prefix(&from).unwrap_or(&at));
                entry
            })
            .collect();
        let cut = self.cut.filter(|most| deep && entries.len() > *most);
        let (entries, truncated) = match (forge, cut) {
            (Forge::GitHub, Some(most)) => (entries.into_iter().take(most).collect(), true),
            (Forge::GitHub, None) => (entries, false),
            _ => Self::page(entries, query),
        };
        let tree = json!({ "sha": "t", "tree": entries, "truncated": truncated });
        written(200, &tree)
    }

    fn hub_file(&self, path: &str, reference: &str) -> Response {
        let Some(files) = self.files_at(reference) else {
            return said(404, "No commit found for the ref");
        };
        let Some(blob) = files.get(path) else {
            let below = format!("{path}/");
            if files.keys().any(|held| held.starts_with(&below)) {
                return written(200, &json!([]));
            }
            return said(404, "Not Found");
        };
        let kind = match blob.mode {
            "120000" => "symlink",
            "160000" => "submodule",
            _ => "file",
        };
        // GitHub breaks the base64 into lines.
        let encoded = encode_base64(&blob.content);
        let lines: Vec<String> = encoded
            .as_bytes()
            .chunks(60)
            .map(|line| String::from_utf8_lossy(line).into_owned())
            .collect();
        written(
            200,
            &json!({
                "type": kind, "encoding": "base64", "path": path,
                "size": blob.content.len(), "content": lines.join("\n"),
                "sha": blob_of(&blob.content),
            }),
        )
    }

    /// The newest commit that changed the path asked of, in a list.
    fn hub_last(&self, query: &BTreeMap<String, String>) -> Option<Response> {
        let (reference, path) = (query.get("sha")?, query.get("path")?);
        if self.resolved(reference).is_none() {
            return Some(said(404, "Not Found"));
        }
        let commits: Vec<Value> = self
            .last_of(reference, path)
            .into_iter()
            .map(|(id, commit)| {
                let who = json!({
                    "name": "Ada", "email": "ada@example.com",
                    "date": committed_at(commit.number),
                });
                let parents: Vec<Value> = commit
                    .parent
                    .iter()
                    .map(|parent| json!({ "sha": parent }))
                    .collect();
                json!({
                    "sha": id, "parents": parents,
                    "commit": { "message": "A commit", "author": who, "committer": who },
                })
            })
            .collect();
        Some(written(200, &Value::Array(commits)))
    }

    /// What a refusal of a write is answered as: GitHub refuses a sha that
    /// is not the file's as `409` and Forgejo as `422`, both a file made
    /// where one is as `422`, and one that is gone as `404`.
    fn hub_refused(forge: Forge, refusal: &str) -> Response {
        let status = match (refusal, forge) {
            ("gone", _) => 404,
            ("changed", Forge::GitHub) => 409,
            _ => 422,
        };
        said(status, "the file is not what the write expects")
    }

    /// One file written through the contents API: Forgejo makes a file by
    /// `POST` and replaces it by `PUT`, and GitHub does either by `PUT`.
    fn hub_write(
        &mut self,
        forge: Forge,
        method: Method,
        path: &str,
        body: &Value,
    ) -> Option<Response> {
        let (branch, message) = (text(body, "branch")?, text(body, "message")?);
        let named = text(body, "sha");
        let content = match body.get("content") {
            Some(content) => Some(decode_base64(content.as_str()?)?),
            None => None,
        };
        let makes = match forge {
            Forge::Forgejo => Method::Post,
            _ => Method::Put,
        };
        let word = match (method, &content, &named) {
            (Method::Delete, None, Some(_)) => "delete",
            (Method::Put, Some(_), Some(_)) => "update",
            (method, Some(_), None) if method == makes => "create",
            _ => return None,
        };
        if branch != BRANCH || self.head().is_none() {
            return Some(said(404, "Branch not found"));
        }
        let action = [(word.to_owned(), path.to_owned(), named)];
        if let Some(refusal) = self.refusal(&action, |blob: &Blob| blob_of(&blob.content)) {
            return Some(Self::hub_refused(forge, refusal));
        }
        let status = if word == "create" { 201 } else { 200 };
        let commit = self.commit(vec![(path.to_owned(), content)], &message, PLAIN);
        let made = json!({ "content": null, "commit": { "sha": commit } });
        Some(written(status, &made))
    }

    /// Several files written through Forgejo's API of changed files, each
    /// compared in the commit itself.
    fn hub_several(&mut self, body: &Value) -> Option<Response> {
        let (branch, message) = (text(body, "branch")?, text(body, "message")?);
        if branch != BRANCH || self.head().is_none() {
            return Some(said(404, "Branch not found"));
        }
        let mut actions = Vec::new();
        let mut changes = Vec::new();
        for file in body.get("files")?.as_array()? {
            let (word, path) = (text(file, "operation")?, text(file, "path")?);
            let content = match text(file, "content") {
                Some(content) => Some(decode_base64(&content)?),
                None => None,
            };
            let named = text(file, "sha");
            if !State::reads(&word, content.is_some(), named.is_some()) {
                return None;
            }
            changes.push((path.clone(), content));
            actions.push((word, path, named));
        }
        if let Some(refusal) = self.refusal(&actions, |blob: &Blob| blob_of(&blob.content)) {
            return Some(Self::hub_refused(Forge::Forgejo, refusal));
        }
        let commit = self.commit(changes, &message, PLAIN);
        let made = json!({ "files": [], "commit": { "sha": commit } });
        Some(written(201, &made))
    }

    /// GitHub's GraphQL API, as much of it as moves a branch and reads many
    /// files: the read of the repository's node id and of the branch, as
    /// late as it is answered, the move of the branch from the commit it is
    /// expected at alone, and the files at each path of one commit.
    pub(super) fn graphql(&mut self, body: &Value) -> Option<Response> {
        let (query, variables) = (text(body, "query")?, body.get("variables")?);
        if query.contains("object(expression: $at)") {
            return self.graphql_files(variables);
        }
        let branch = format!("refs/heads/{BRANCH}");
        let Some(input) = variables.get("input") else {
            let asked = "{ id ref(qualifiedName: $ref) { target { oid } } }";
            if !query.contains(asked) || text(variables, "ref")? != branch {
                return None;
            }
            let at = self
                .resolved(BRANCH)
                .map(|oid| json!({ "target": { "oid": oid } }));
            let repository = json!({ "id": NODE, "ref": at });
            return Some(written(
                200,
                &json!({ "data": { "repository": repository } }),
            ));
        };
        let [update] = input.get("refUpdates")?.as_array()?.as_slice() else {
            return None;
        };
        if !query.contains("updateRefs(input: $input) { clientMutationId }")
            || text(input, "repositoryId")? != NODE
            || text(update, "name")? != branch
            || update.get("force")? != &Value::Bool(false)
        {
            return None;
        }
        let (before, sha) = (text(update, "beforeOid")?, text(update, "afterOid")?);
        if self.head() != Some(&before) || !self.moved_to(&sha)? {
            return Some(response(200, &[], NOT_MOVED));
        }
        let moved = json!({ "updateRefs": { "clientMutationId": null } });
        Some(written(200, &json!({ "data": moved })))
    }

    /// The file at each path `p0`, `p1`, … of `variables` at the commit
    /// `at` names, under the alias `f0`, `f1`, …: its text where it is text,
    /// and none where it is not, as GitHub answers a blob it reads.
    fn graphql_files(&self, variables: &Value) -> Option<Response> {
        let at = text(variables, "at")?;
        let Some(files) = self.files_at(&at) else {
            let repository = json!({ "object": null });
            return Some(written(
                200,
                &json!({ "data": { "repository": repository } }),
            ));
        };
        let mut found = serde_json::Map::new();
        for index in 0.. {
            let Some(path) = text(variables, &format!("p{index}")) else {
                break;
            };
            let entry = files.get(&path).map_or(Value::Null, |blob| {
                let held = std::str::from_utf8(&blob.content).ok();
                let kind = if blob.mode == "160000" {
                    "commit"
                } else {
                    "blob"
                };
                json!({
                    "type": kind,
                    "mode": u64::from_str_radix(blob.mode, 8).unwrap(),
                    "object": {
                        "oid": blob_of(&blob.content), "text": held,
                        "isBinary": held.is_none(), "isTruncated": false,
                        "byteSize": blob.content.len(),
                    },
                })
            });
            found.insert(format!("f{index}"), entry);
        }
        let repository = json!({ "object": found });
        Some(written(
            200,
            &json!({ "data": { "repository": repository } }),
        ))
    }

    /// Whether the branch is moved on to the commit `sha` the Git data API
    /// made: only where it is at that commit's parent.
    fn moved_to(&mut self, sha: &str) -> Option<bool> {
        let (tree, parent, message) = self.pending.remove(sha)?;
        let (base, changes) = self.trees.remove(&tree)?;
        if base != tree_of(&parent) {
            return None;
        }
        let follows = self.head() == Some(&parent);
        if follows {
            self.commit_as(sha, changes, &message, PLAIN);
        }
        Some(follows)
    }

    /// A rung of GitHub's Git data API: a commit read for its tree, which
    /// Forgejo answers too, a blob, a tree on another, a commit of the tree
    /// on a parent, and the branch moved on to it only where it is still at
    /// that parent.
    fn ladder(&mut self, method: Method, path: &str, body: &Value) -> Option<Response> {
        let made = |sha: &str| written(201, &json!({ "sha": sha }));
        match (method, path) {
            (Method::Get, read) => {
                // A commit is answered as it is however late the branch is.
                let sha = unescaped(read.strip_prefix("/git/commits/")?);
                if sha == BRANCH || !self.commits.contains_key(&sha) {
                    return Some(said(404, "Not Found"));
                }
                Some(written(
                    200,
                    &json!({ "sha": sha, "tree": { "sha": tree_of(&sha) } }),
                ))
            }
            (Method::Post, "/git/blobs") => {
                if text(body, "encoding")? != "base64" {
                    return None;
                }
                let content = decode_base64(&text(body, "content")?)?;
                let sha = blob_of(&content);
                self.blobs.insert(sha.clone(), content);
                Some(made(&sha))
            }
            (Method::Post, "/git/trees") => {
                let base = text(body, "base_tree")?;
                let mut changes = Vec::new();
                for entry in body.get("tree")?.as_array()? {
                    if text(entry, "mode")? != PLAIN || text(entry, "type")? != "blob" {
                        return None;
                    }
                    let content = match entry.get("sha")? {
                        Value::Null => None,
                        sha => Some(self.blobs.get(sha.as_str()?)?.clone()),
                    };
                    changes.push((text(entry, "path")?, content));
                }
                let sha = format!("made-{}", self.fresh());
                self.trees.insert(sha.clone(), (base, changes));
                Some(made(&sha))
            }
            (Method::Post, "/git/commits") => {
                let [parent] = body.get("parents")?.as_array()?.as_slice() else {
                    return None;
                };
                let parent = parent.as_str()?.to_owned();
                let pending = (text(body, "tree")?, parent, text(body, "message")?);
                let sha = self.fresh();
                self.pending.insert(sha.clone(), pending);
                Some(made(&sha))
            }
            (Method::Patch, "/git/refs/heads/state") => {
                if body.get("force")? != &Value::Bool(false) {
                    return None;
                }
                let sha = text(body, "sha")?;
                if !self.moved_to(&sha)? {
                    return Some(said(422, "Update is not a fast forward"));
                }
                let moved = json!({ "ref": "refs/heads/state", "object": { "sha": sha } });
                Some(written(200, &moved))
            }
            _ => None,
        }
    }
}
