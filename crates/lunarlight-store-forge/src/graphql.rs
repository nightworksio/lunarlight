//! Many files read in one query of a forge's GraphQL API, where it has one.
//!
//! A list reads every value below a prefix, which the REST API reads one
//! request each. GitHub's GraphQL API reads a blob by an expression, a
//! reference, `:` and its path, many under aliases of one query; GitLab's
//! reads the blobs of many paths at one reference. Each answers a blob's
//! text alone, so a file that is not text, that the answer does not hold
//! whole, or that it does not hold at all is read through the REST API as
//! any file is. Forgejo has no GraphQL API.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use lunarlight_forge::{Forge, Repository};
use serde_json::{Map, Value, json};

/// The most files one query reads: as many as GitHub answers items of a
/// connection, and GitLab a page of its blobs.
pub(crate) const MOST_AT_ONCE: usize = 100;

/// One file a query reads: at a reference, a branch or a commit, and its
/// path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Asked<'a> {
    pub(crate) reference: &'a str,
    pub(crate) path: &'a str,
}

/// The query, and its variables, that reads each of `asked`, at most
/// [`MOST_AT_ONCE`], on `repository`'s forge. None where the forge has no
/// GraphQL API that reads them: on Forgejo, for a GitLab project named by
/// its number, which GitLab's API names by its path, and on GitLab for
/// files at more than one reference.
pub(crate) fn query(repository: &Repository, asked: &[Asked<'_>]) -> Option<(String, Value)> {
    let first = asked.first()?;
    if asked.len() > MOST_AT_ONCE {
        return None;
    }
    let path = repository.path();
    match repository.forge() {
        Forge::GitHub => {
            let (owner, name) = path.split_once('/')?;
            let mut declared = String::from("$owner: String!, $name: String!");
            let mut fields = String::new();
            let mut variables = Map::new();
            variables.insert("owner".to_owned(), Value::from(owner));
            variables.insert("name".to_owned(), Value::from(name));
            for (at, file) in asked.iter().enumerate() {
                // Writing to a `String` does not fail.
                let _ = write!(declared, ", $f{at}: String!");
                let _ = write!(
                    fields,
                    " f{at}: object(expression: $f{at}) {{ ... on Blob {{ text isBinary isTruncated byteSize }} }}"
                );
                let expression = format!("{}:{}", file.reference, file.path);
                variables.insert(format!("f{at}"), Value::from(expression));
            }
            let query = format!(
                "query({declared}) {{ repository(owner: $owner, name: $name) {{{fields} }} }}"
            );
            Some((query, Value::Object(variables)))
        }
        Forge::GitLab => {
            let named = !path.bytes().all(|byte| byte.is_ascii_digit());
            let one = asked.iter().all(|file| file.reference == first.reference);
            if !named || !one {
                return None;
            }
            let query = "query($path: ID!, $ref: String!, $paths: [String!]!) { \
                 project(fullPath: $path) { repository { \
                 blobs(ref: $ref, paths: $paths, first: 100) { \
                 nodes { path rawTextBlob size } } } } }";
            let paths: Vec<&str> = asked.iter().map(|file| file.path).collect();
            let variables = json!({ "path": path, "ref": first.reference, "paths": paths });
            Some((query.to_owned(), variables))
        }
        Forge::Forgejo => None,
    }
}

/// What `data`, `forge`'s answer to the query of [`query`], holds of each
/// of `asked`: its bytes, or none where the file is to be read through the
/// REST API.
pub(crate) fn read(forge: Forge, data: &Value, asked: &[Asked<'_>]) -> Vec<Option<Vec<u8>>> {
    match forge {
        Forge::GitHub => {
            let repository = data.get("repository");
            (0..asked.len())
                .map(|at| {
                    let blob = repository?.get(format!("f{at}"))?;
                    let whole = blob.get("isBinary") == Some(&Value::Bool(false))
                        && blob.get("isTruncated") == Some(&Value::Bool(false));
                    whole
                        .then(|| text(blob.get("text")?, blob.get("byteSize")?))
                        .flatten()
                })
                .collect()
        }
        Forge::GitLab => {
            let nodes = data
                .pointer("/project/repository/blobs/nodes")
                .and_then(Value::as_array);
            let mut read: BTreeMap<&str, Vec<u8>> = BTreeMap::new();
            for node in nodes.into_iter().flatten() {
                let blob = node.get("path").and_then(Value::as_str).zip(
                    node.get("rawTextBlob")
                        .zip(node.get("size"))
                        .and_then(|(content, size)| text(content, size)),
                );
                if let Some((path, content)) = blob {
                    read.insert(path, content);
                }
            }
            asked.iter().map(|file| read.remove(file.path)).collect()
        }
        Forge::Forgejo => vec![None; asked.len()],
    }
}

/// The bytes of `content`, a blob's text, where it holds as many as `size`
/// says the blob does: a number, or the decimal text of one, as GitLab
/// writes a large number.
fn text(content: &Value, size: &Value) -> Option<Vec<u8>> {
    let content = content.as_str()?;
    let size = match size {
        Value::String(size) => size.parse().ok()?,
        size => size.as_u64()?,
    };
    (u64::try_from(content.len()).ok()? == size).then(|| content.as_bytes().to_vec())
}

#[cfg(test)]
mod tests;
