//! What the stand-in answers as GitLab.

use std::collections::BTreeMap;

use lunarlight_encoding::{decode_base64, encode_base64};
use lunarlight_forge::Forge;
use lunarlight_http::{Method, Response};
use serde_json::{Value, json};

use super::{BRANCH, Blob, PLAIN, State, blob_of, committed_at, said, text, unescaped, written};

impl State {
    /// GitLab's answer to `method` at `path`.
    pub(super) fn lab(
        &mut self,
        method: Method,
        path: &str,
        query: &BTreeMap<String, String>,
        body: &Value,
    ) -> Option<Response> {
        if let Some(branch) = path.strip_prefix("/repository/branches/") {
            let name = unescaped(branch);
            let head = if name == BRANCH {
                self.resolved(&name)
            } else {
                None
            };
            let Some(head) = head else {
                return Some(said(404, "404 Branch Not Found"));
            };
            let branch = json!({ "name": name, "commit": { "id": head }, "protected": false });
            return Some(written(200, &branch));
        }
        if let (Some(sha), Method::Get) = (path.strip_prefix("/repository/commits/"), method) {
            return Some(self.single(Forge::GitLab, &unescaped(sha)));
        }
        match (method, path) {
            (Method::Get, "/repository/tree") => self.lab_tree(query),
            (Method::Get, "/repository/commits") => self.lab_last(query),
            (Method::Post, "/repository/commits") => self.lab_commit(body),
            (Method::Get, _) => {
                let file = unescaped(path.strip_prefix("/repository/files/")?);
                Some(self.lab_file(&file, query.get("ref")?))
            }
            _ => None,
        }
    }

    /// One directory, or all below it where the query says `recursive`,
    /// page by page: no entry where no directory is there, as GitLab
    /// answers a path that is a file or nothing.
    fn lab_tree(&self, query: &BTreeMap<String, String>) -> Option<Response> {
        let directory = query.get("path").map_or("", String::as_str);
        let reference = query.get("ref")?;
        let listed = if query.contains_key("recursive") {
            self.below(reference, directory)
        } else {
            self.listed(reference, directory)
        };
        let Some(listed) = listed else {
            return Some(said(404, "404 Tree Not Found"));
        };
        let entries = listed
            .into_iter()
            .map(|(at, entry)| {
                json!({
                    "id": entry["sha"], "name": at.rsplit('/').next(), "type": entry["type"],
                    "path": at, "mode": entry["mode"],
                })
            })
            .collect();
        Some(written(200, &Value::Array(Self::page(entries, query).0)))
    }

    fn lab_file(&self, path: &str, reference: &str) -> Response {
        let held = self.files_at(reference).and_then(|files| files.get(path));
        let Some(blob) = held else {
            return said(404, "404 File Not Found");
        };
        written(
            200,
            &json!({
                "file_name": path.rsplit('/').next(), "file_path": path,
                "size": blob.content.len(), "encoding": "base64",
                "content": encode_base64(&blob.content), "ref": reference,
                "blob_id": blob_of(&blob.content), "last_commit_id": blob.last,
            }),
        )
    }

    /// The newest commit that changed the path asked of, in a list.
    fn lab_last(&self, query: &BTreeMap<String, String>) -> Option<Response> {
        let (reference, path) = (query.get("ref_name")?, query.get("path")?);
        if self.resolved(reference).is_none() {
            return Some(said(404, "404 Not Found"));
        }
        let commits: Vec<Value> = self
            .last_of(reference, path)
            .into_iter()
            .map(|(id, commit)| {
                let parents: Vec<&String> = commit.parent.iter().collect();
                json!({
                    "id": id, "message": "A commit", "parent_ids": parents,
                    "committer_name": "Ada", "committer_email": "ada@example.com",
                    "committed_date": committed_at(commit.number),
                })
            })
            .collect();
        Some(written(200, &Value::Array(commits)))
    }

    /// A commit of actions: each `last_commit_id` compared first, as
    /// GitLab's own service compares them, and the commit then made on the
    /// branch's head, which refuses a file made where one is and one
    /// replaced or removed where none is. A writer told to land between
    /// the two lands there.
    fn lab_commit(&mut self, body: &Value) -> Option<Response> {
        let (branch, message) = (text(body, "branch")?, text(body, "commit_message")?);
        let mut actions = Vec::new();
        let mut changes = Vec::new();
        for action in body.get("actions")?.as_array()? {
            let (word, path) = (text(action, "action")?, text(action, "file_path")?);
            let content = match (text(action, "content"), text(action, "encoding")) {
                (Some(content), Some(encoding)) if encoding == "base64" => {
                    Some(decode_base64(&content)?)
                }
                (None, None) => None,
                _ => return None,
            };
            let named = text(action, "last_commit_id");
            if !State::reads(&word, content.is_some(), named.is_some()) {
                return None;
            }
            changes.push((path.clone(), content));
            actions.push((word, path, named));
        }
        if branch != BRANCH || self.head().is_none() {
            let refused = "You can only create or edit files when you are on a branch";
            return Some(said(400, refused));
        }
        if self.refusal(&actions, |blob: &Blob| blob.last.clone()) == Some("changed") {
            let refused = "You are attempting to update a file that has changed";
            return Some(said(400, refused));
        }
        if let Some(landing) = self.landing.take() {
            self.commit(landing, "Another writer", PLAIN);
        }
        // What the commit itself refuses is whether each file is there,
        // whatever revision it is at.
        for (_, _, named) in &mut actions {
            *named = Some(String::new());
        }
        match self.refusal(&actions, |_: &Blob| String::new()) {
            Some("exists") => return Some(said(400, "A file with this name already exists")),
            Some(_) => return Some(said(400, "A file with this name doesn't exist")),
            None => {}
        }
        let commit = self.commit(changes, &message, PLAIN);
        let made = json!({ "id": commit, "short_id": &commit[..8] });
        Some(written(201, &made))
    }
}
