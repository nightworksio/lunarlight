//! The shared vectors of `vectors/gitconfig/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A case's kind is its first directory. Where a kind reads a config, its
//! `input` holds the file as `text`.
//!
//! - `read/…`: `input` may hold `bytes` too, the most bytes read, a
//!   mebibyte where it holds none. `expect` is `{ "ok": [ … ] }`, every
//!   setting in order as `{ "section", "subsection", "key", "value",
//!   "line" }`: the section and the key in lower case, the subsection as
//!   written or `null` where there is none, the value read, or `null` for a
//!   name with no `=`, and the line it starts on, counted from 1.
//! - `get/…`: `input` holds `name` too, as git writes one. `expect` is
//!   `{ "ok": [ … ] }`, the value of each setting it names, in order, `null`
//!   for a name with no `=`; git reads the last.
//! - `subsections/…`: `input` holds `section` too. `expect` is
//!   `{ "ok": [ … ] }`, its subsections, each once, in the order the file
//!   first names them.
//! - `include/…`: `input` holds `files` too, an object from a path to the
//!   text of the file it is. `expect` is `{ "ok": { "includes", "read" } }`:
//!   each include the text names, as `{ "path", "condition" }`, the
//!   condition `null` for an `[include]`; and every setting of the text
//!   with each included file that `files` holds in its place, as `read/`
//!   writes them, a file's own includes put in theirs from `files` too,
//!   and one `files` does not hold left out.
//! - `remote/…`: `input` holds `remote` too, a remote's name. `expect` is
//!   `{ "ok": { "url", "remote" } }`: the URL it fetches from, rewritten
//!   by the longest `insteadOf` that starts it, or `null` where the text
//!   names none; and what that URL points at, as `url/` reads it.
//! - `url/…`: `input` is `{ "url" }`. `expect` is `{ "ok": { "host",
//!   "path" } }`, the host of the forge it points at, in lower case and
//!   without a port, and the repository's path there, or `{ "ok": null }`
//!   for a URL that names no repository.
//! - `identity/…`: `expect` is `{ "ok": { "author", "committer" } }`, each
//!   `{ "name", "email" }`, `null` where the config gives none.
//! - `git-dir/…`: `input` is `{ "text" }`, a `.git` file's text. `expect` is
//!   `{ "ok": <path> }`, the directory it names, or `{ "ok": null }`.
//!
//! An error is its kind: `too_large`, `header`, `key`, `escape` or
//! `unclosed`, with `at` and `line` beside it: the byte the reader
//! stopped at, the `\r` of a `\r\n`, and its line, counted from 1 as git
//! counts them; `too_large` is at the first byte past the bound.
//!
//! # Where the cases come from
//!
//! A case named `git-…` holds to what git's own reader, `config.c`, reads
//! or refuses, and to the format `git-config(1)` writes down; the rest are
//! this crate's own.

#[cfg(test)]
mod runner {
    use std::collections::BTreeMap;

    use lunarlight_gitconfig::{Entry, GitConfig, Identity, Limits, Remote, git_dir};
    use lunarlight_testkit::vectors::Vector;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    /// What a vector reads: the fields each kind of case uses.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        text: Option<String>,
        bytes: Option<usize>,
        name: Option<String>,
        section: Option<String>,
        files: Option<BTreeMap<String, String>>,
        remote: Option<String>,
        url: Option<String>,
    }

    fn entries<'a>(entries: impl Iterator<Item = Entry<'a>>) -> Json {
        entries
            .map(|entry| {
                json!({
                    "section": entry.section(),
                    "subsection": entry.subsection(),
                    "key": entry.key(),
                    "value": entry.value(),
                    "line": entry.line(),
                })
            })
            .collect()
    }

    fn remote(remote: Option<Remote>) -> Json {
        remote.map_or(
            Json::Null,
            |remote| json!({ "host": remote.host(), "path": remote.path() }),
        )
    }

    fn identity(identity: &Identity) -> Json {
        json!({ "name": identity.name, "email": identity.email })
    }

    /// `config` with each file `files` holds in its place, and theirs.
    fn included(config: GitConfig, files: &BTreeMap<String, String>) -> GitConfig {
        config.with_includes(|include| {
            let text = files.get(&include.path)?;
            let file = GitConfig::read(text, Limits::new()).unwrap();
            Some(included(file, files))
        })
    }

    fn answer(case: &str, input: Input) -> Json {
        let kind = case.split('/').next().unwrap();
        let text = input.text.as_deref().unwrap_or_default();
        match kind {
            "url" => return json!({ "ok": remote(Remote::read(&input.url.unwrap())) }),
            "git-dir" => return json!({ "ok": git_dir(text) }),
            _ => {}
        }
        let limits = input
            .bytes
            .map_or_else(Limits::new, |bytes| Limits::new().bytes(bytes));
        let config = match GitConfig::read(text, limits) {
            Ok(config) => config,
            Err(error) => {
                return json!({ "error": error.kind(), "at": error.at(), "line": error.line() });
            }
        };
        let ok = match kind {
            "read" => entries(config.entries()),
            "get" => config
                .all(&input.name.unwrap())
                .map(Entry::value)
                .collect::<Vec<_>>()
                .into(),
            "subsections" => json!(config.subsections(&input.section.unwrap())),
            "include" => {
                let includes: Vec<Json> = config
                    .includes()
                    .into_iter()
                    .map(|include| json!({ "path": include.path, "condition": include.condition }))
                    .collect();
                let read = included(config, &input.files.unwrap_or_default());
                json!({ "includes": includes, "read": entries(read.entries()) })
            }
            "remote" => {
                let name = input.remote.unwrap();
                json!({ "url": config.remote_url(&name), "remote": remote(config.remote(&name)) })
            }
            "identity" => json!({
                "author": identity(&config.author()),
                "committer": identity(&config.committer()),
            }),
            _ => panic!("{case}: no such kind of case"),
        };
        json!({ "ok": ok })
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/gitconfig"),
            "gitconfig",
            |vector: Vector| {
                let input: Input = serde_json::from_value(vector.input).unwrap();
                let answer = answer(&vector.case, input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
