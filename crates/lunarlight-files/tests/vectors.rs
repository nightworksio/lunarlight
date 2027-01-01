//! The shared vectors of `vectors/files/`, run through this crate.
//!
//! # The shape of a vector
//!
//! - `below/…`: `input` is `{ "path", "names", "separators", "root" }`.
//!   `names` is `any`, `everywhere` or `portable`, `any` where it is left
//!   out;
//!   `separators` is `slash` or `both`, `slash` where it is left out, `both`
//!   reading a `\` as a separator as Windows does; and `root`, where it is
//!   `true`, reads the path as one that may name the directory itself.
//!   `expect` is `{ "ok": { "path", "segments" } }`: the path as it is
//!   kept, its segments joined by `/`, and its segments, from the directory
//!   down; or `{ "ok": null }` for the directory itself.
//!
//! - `walk/…`: `input` is `{ "adapter", "root", "directory", "deep",
//!   "depth", "most", "page", "pass_over", "rule", "after", "pin", "entries" }`:
//!   one page of the listing of `directory`, `.` for the root, by the
//!   kind of implementation `adapter` names, `std`, `objects`, `forge` or
//!   `memory`, whose root is told by the text `root`, empty where it is
//!   left out. `pin` is what the page pins the listing to, where it does;
//!   a page that pins nothing keeps the pin of its cursor. `deep` says
//!   whether it goes below the directories it meets; `depth`, `most` and
//!   `page` are its bounds, each as `Walk` has it where it is left out;
//!   `pass_over` is the names of the directories it does not go into,
//!   none where it is left out; `rule` is the name of a rule for them,
//!   `dotted`, which passes over each whose name starts with a dot, and
//!   none where it is left out; `after` is the cursor it goes on after,
//!   empty or left out at the start; and `entries` is every file and
//!   directory below the directory, each `{ "path", "kind" }` with its path from the root and
//!   a kind of `file`, `directory` or `other`, in any order.
//!   `expect` is `{ "ok": { "found", "next", "pin" } }`: the files of the
//!   page, each `{ "path", "kind" }`, in the order of the bytes of their
//!   paths, the cursor of the next page, or `null` where the page is the
//!   last, and what the listing is pinned to, or `null`.
//!
//!   A cursor is `w1`, the adapter, `d` or `s` for a deep listing or not,
//!   the count of files the pages before named, the path of the last and
//!   the pin, each of the two as the hexadecimal digits of its bytes, and
//!   a sum, parted by `.`. The sum is FNV-1a in 64 bits, sixteen digits,
//!   of the cursor before its last `.`, a NUL, the root, a NUL, and the
//!   directory, which is empty for the root; then, for each name the walk
//!   passes over, in the order of their bytes and each once, a NUL and
//!   the name; and last, where it has a rule, a NUL, a `/` and the rule's
//!   name.
//!
//! - `grant/make/…`: `input` is `{ "key_hex", "route", "now", "seconds",
//!   "path", "upload" }`: a grant to read the file at `path`, or to write
//!   it where there is an `upload`, `{ "media_type", "most",
//!   "sha256_hex" }`, whose checksum may be left out; signed with the key
//!   at the instant `now` for so many `seconds`. `expect` is `{ "ok":
//!   { "claims", "grant", "expires" } }`: the text of its claims, the grant
//!   itself, and the second it expires at.
//!
//!   A grant is a JWS in its compact form under HS256, whose header is
//!   `{"alg":"HS256","typ":"files-grant+jwt"}` to the byte and whose claims
//!   are compact JSON: `aud`, the route; `exp`; `htm`, `GET` or `PUT`;
//!   `path`; and for an upload `media`, the media type as RFC 9110 writes
//!   it, `most`, and `sha256` in base64url where there is one.
//!
//! - `grant/check/…`: `input` is `{ "key_hex", "route", "now", "grant",
//!   "method", "path" }`: what the grant lets the client do that asked for
//!   `path` with `method`. `expect` is `{ "ok": null }` where that is to
//!   read, and `{ "ok": <upload> }`, an upload as above, where it is to
//!   write.
//!
//! - `grant/takes/…`: `input` is `{ "upload", "sent_as", "contents_hex" }`:
//!   whether an upload takes the bytes, sent under that `Content-Type`, or
//!   under none where it is left out. `expect` is `{ "ok": null }`.
//!
//! An error is its kind. Of a path: `absolute`, `backslash` or `parent`
//! where it leaves its directory, `empty`, `nul` or `unportable`. Of a
//! walk: `bad_cursor`, `too_deep` or `too_large`. Of a grant made:
//! `bad_key`, `bad_lifetime`, `bad_media_type` or `bad_path`. Of one
//! checked, the first of `malformed`, `forged`, `other_route`, `expired`,
//! `other_method` and `other_path`. Of what an upload takes, the first of
//! `too_large`, `other_media_type` and `checksum`.

#[cfg(test)]
#[path = "vectors/grants.rs"]
mod grants;

#[cfg(test)]
mod runner {
    use lunarlight_files::{
        Below, Cursor, Entry, EntryKind, Listing, Names, PassingRule, Place, Reading, Separators,
        Walk,
    };
    use lunarlight_testkit::vectors::Vector;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    /// What a vector reads: a path, a page of a walk, or a grant.
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Input {
        Below(Read),
        Walk(Walked),
        /// What is asked of a grant, read in `vectors/grants.rs`.
        Grant(Json),
    }

    /// A path to read.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Read {
        path: String,
        names: Option<String>,
        separators: Option<String>,
        root: Option<bool>,
    }

    /// A page of a walk to fill.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Walked {
        adapter: String,
        root: Option<String>,
        directory: String,
        deep: bool,
        depth: Option<usize>,
        most: Option<usize>,
        page: Option<usize>,
        pass_over: Option<Vec<String>>,
        rule: Option<String>,
        after: Option<String>,
        pin: Option<String>,
        entries: Vec<Named>,
    }

    /// A file or a directory by its path from the root.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Named {
        path: String,
        kind: String,
    }

    /// The kind `name` names, as `EntryKind::name` writes each.
    fn kind(case: &str, name: &str) -> EntryKind {
        let kinds = [EntryKind::File, EntryKind::Directory, EntryKind::Other];
        let named = kinds.into_iter().find(|kind| kind.name() == name);
        assert!(named.is_some(), "{case} names no kind of entry: {name}");
        named.unwrap_or(EntryKind::Other)
    }

    /// The answer to a vector of `case` that fills a page of a walk.
    fn walked(case: &str, input: &Walked) -> Json {
        let adapter = ["std", "objects", "forge", "memory"]
            .into_iter()
            .find(|adapter| *adapter == input.adapter);
        assert!(adapter.is_some(), "{case} names no kind of implementation");
        let directory = Below::or_root(&input.directory, Names::Any).unwrap();
        let mut walk = if input.deep {
            Walk::deep()
        } else {
            Walk::shallow()
        };
        if let Some(depth) = input.depth {
            walk = walk.within_depth(depth);
        }
        if let Some(most) = input.most {
            walk = walk.at_most(most);
        }
        if let Some(page) = input.page {
            walk = walk.by(page);
        }
        let passed: Vec<&str> = input
            .pass_over
            .iter()
            .flatten()
            .map(String::as_str)
            .collect();
        let mut walk = walk.passing_over(&passed);
        if let Some(rule) = &input.rule {
            assert_eq!(rule, PassingRule::DOTTED.name(), "{case} names no rule");
            walk = walk.passing_over_by(PassingRule::DOTTED);
        }
        let after = Cursor::new(input.after.clone().unwrap_or_default());
        let entries = input
            .entries
            .iter()
            .map(|named| Entry::new(named.path.as_str(), kind(case, &named.kind)))
            .collect();
        let place = Place::from(directory.as_ref());
        let root = input.root.as_deref().unwrap_or_default();
        let listing = Listing::resumed(adapter.unwrap_or_default(), root, place, walk, &after).map(
            |listing| match &input.pin {
                Some(pin) => listing.pinned(pin),
                None => listing,
            },
        );
        let page = listing.and_then(|listing| {
            let pin = listing.pin().map(str::to_owned);
            Ok((listing.cut(entries)?, pin))
        });
        match page {
            Ok((page, pin)) => {
                let found: Vec<Json> = page
                    .found()
                    .iter()
                    .map(|found| json!({ "path": found.path().as_str(), "kind": found.kind().name() }))
                    .collect();
                let next = page.next().map(Cursor::as_str);
                json!({ "ok": { "found": found, "next": next, "pin": pin } })
            }
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    /// The answer to a vector of `case`, as a vector holds it.
    fn answer(case: &str, input: &Input) -> Json {
        let input = match input {
            Input::Walk(input) if case.starts_with("walk/") => return walked(case, input),
            Input::Below(input) if case.starts_with("below/") => input,
            #[cfg(feature = "grants")]
            Input::Grant(input) if case.starts_with("grant/") => {
                return super::grants::answer(case, input);
            }
            _ => panic!("{case} is no kind of case this runner knows"),
        };
        let names = match input.names.as_deref() {
            None | Some("any") => Names::Any,
            Some("everywhere") => Names::Everywhere,
            Some("portable") => Names::Portable,
            Some(other) => panic!("{case} names no rule of names this runner knows: {other}"),
        };
        let separators = match input.separators.as_deref() {
            None | Some("slash") => Separators::Slash,
            Some("both") => Separators::Both,
            Some(other) => panic!("{case} names no separators this runner knows: {other}"),
        };
        let reading = Reading::new().names(names).separators(separators);
        let read = if input.root == Some(true) {
            Below::or_root(&input.path, reading)
        } else {
            Below::with(&input.path, reading).map(Some)
        };
        match read {
            Ok(Some(below)) => {
                json!({ "ok": { "path": below.as_str(), "segments": below.segments() } })
            }
            Ok(None) => json!({ "ok": null }),
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/files"),
            "files",
            |vector: Vector<Input>| {
                // A build without the grants answers for all but them.
                if cfg!(not(feature = "grants")) && vector.case.starts_with("grant/") {
                    return (vector.expect.clone(), vector.expect);
                }
                let answer = answer(&vector.case, &vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
