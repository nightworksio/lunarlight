//! The shared vectors of `vectors/version/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A scheme is `semver`, `composer`, `pep440` or `tag`. A standing is
//! `earlier`, `same`, `later` or `untellable`, and a step `same`, `build`,
//! `post`, `pre_release`, `patch`, `minor`, `major`, `epoch` or
//! `untellable`.
//!
//! - `read/…`: `input` is `{ "scheme", "text" }`, and may have `limit`, the
//!   most bytes read, without which it is 256. `expect` is `{ "ok": { "written",
//!   "pre_release", … } }`: the version as its scheme writes it, normalized
//!   for Composer and PEP 440, whether it is a pre-release, and its parts:
//!   for `semver`, `major`, `minor`, `patch`, `pre` and `build`, the last
//!   two lists of identifiers; for `composer`, `branch`, whether it is
//!   one; for `pep440`, `epoch`, `release`, `pre` (`[letter, number]` or
//!   `null`), `post`, `dev` and `local` (`null` where there is none); for
//!   `tag`, `release` (the numbers, or `null` for a tag that is not a
//!   version) and `suffix`.
//! - `compare/…`: `input` is `{ "scheme", "versions" }`, a list of texts.
//!   `expect` is `{ "ok": { "standings", "steps" } }`: for each version,
//!   in order, a list of how it stands against each, and a list of the
//!   step to each.
//! - `form/…`: `input` is `{ "form", "versions" }`, the form of a tag,
//!   `{version}-ls{build}`, and a list of image tags. `expect` is as that of
//!   `compare/…`, the tags of the form ordered and measured by it, or
//!   `{ "error": kind }` for a text that is no form: `too_long`, `no_version`,
//!   `ambiguous` or `syntax`.
//! - `mixed/…`: `input` is `{ "a", "b" }`, each `{ "scheme", "text" }`, and
//!   `expect` is `{ "ok": { "standing", "step" } }`, of `a` against `b`.
//!
//! - `bump/…`: `input` is `{ "title" }`, a pull request's title. `expect`
//!   is `{ "ok": { "package", "from", "to" } }`, what a dependency bot's
//!   title proposes, `from` `null` where the title says none, or
//!   `{ "ok": null }` for a title that is no bot's or is longer than 1024
//!   bytes. A version is as the title writes it, but for a `v` before a
//!   digit, which is left off.
//!
//! - `pattern/…`: `input` is `{ "pattern", "title" }`, a pattern a
//!   configuration writes and a pull request's title. `expect` is
//!   `{ "ok": { "package", "from", "to", "size" } }`, what the pattern takes
//!   out of the whole title, `from` and `to` `null` where the pattern names
//!   none, and `size` the step of `Bump::size`: `same`, `patch`, `minor`
//!   or `major`, or `null` where either version is not one to three numbers
//!   joined by dots. It is `{ "ok": null }` for a title the pattern does
//!   not match, or one longer than 1024 bytes, and `{ "error": kind }` for
//!   a pattern that is not one: `too_long`, `unclosed`, `unknown`,
//!   `repeated` or `no_package`.
//!
//! - `message/…`: `input` is `{ "message" }`, a commit message. `expect` is
//!   `{ "ok": { "group", "declared", "updates", "left_out", "complete" } }`,
//!   or `{ "ok": null }` for a message that is no bot's or of which no
//!   package is kept: `group` and `declared` are what a group's subject
//!   names and counts, `null` where it says none, a count held to
//!   4294967295, and each of `updates` is `{ "package", "from", "to",
//!   "dependency_type", "update_type", "group", "evidence", "semver_step" }`,
//!   those of the metadata block `null` where it holds none, `to` `null`
//!   where only the block names the package and says no version that
//!   reads, and `from` and `to` `null` where only a sentence of the text
//!   that does not read names it. `semver_step` is `major`, `minor` or `patch` where
//!   `update_type` is Dependabot's `version-update:semver-…` for it, and
//!   `null` otherwise.
//!   `evidence` is `text`, `metadata`, `both` or `text_over_metadata`, the
//!   last where the text and the block give different versions and the
//!   text's stand. `left_out` is the number of the block's entries and the
//!   text's sentences that name a package `updates` does not hold, and
//!   `complete` is whether none does and the subject declares no more
//!   updates than there are packages kept, each name once in lower case
//!   with each run of `-`, `_` and `.` as one `-`. A message past 262144
//!   bytes is none, and no more than 256 updates are kept.
//!
//! An error is its kind: `empty`, `too_long`, `syntax`, `leading_zero` or
//! `too_large`.
//!
//! # Where the cases come from
//!
//! A case's name says what it holds to:
//!
//! - `semver/s<N>-…` is item N of Semantic Versioning 2.0.0, its examples
//!   among them, and `faq-…` its FAQ.
//! - `pep440/…` is the section of PEP 440 it is named after: `normalization-…`
//!   the examples of "Normalization", `summary-of-permitted-suffixes` the
//!   list of "Summary of permitted suffixes and relative ordering",
//!   `version-matching-zero-padding` the padding of "Version matching".
//! - `composer/…` is what Composer's own `VersionParser::normalize` and
//!   `version_compare` answer for each text, its test suite's cases among
//!   them.
//! - `tag/grammar-…` is the tag grammar of the OCI Distribution
//!   Specification, `[a-zA-Z0-9_][a-zA-Z0-9._-]{0,127}`; the other tag
//!   cases are this crate's own reading of a version in a tag.
//!
//! An implementation also holds every `compare/` and `form/` case to what
//! an order is: each version stands the same as
//! itself, the standing of `b` against `a` is that of `a` against `b`
//! reversed, and the step between them is the same both ways.

#[cfg(test)]
mod runner {
    use lunarlight_testkit::vectors::Vector;
    use lunarlight_version::{
        Bump, BumpPattern, Bumps, Error, Limits, Scheme, Standing, Step, TagForm, Version,
    };
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Read {
        scheme: String,
        text: String,
        limit: Option<usize>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Compare {
        scheme: String,
        versions: Vec<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Formed {
        form: String,
        versions: Vec<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Mixed {
        a: Read,
        b: Read,
    }

    fn scheme(name: &str) -> Scheme {
        match name {
            "semver" => Scheme::SemVer,
            "composer" => Scheme::Composer,
            "pep440" => Scheme::Pep440,
            "tag" => Scheme::Tag,
            _ => panic!("no scheme `{name}`"),
        }
    }

    fn version(read: &Read) -> Result<Version, Error> {
        let limits = read
            .limit
            .map_or_else(Limits::default, |limit| Limits::default().length(limit));
        Version::read(scheme(&read.scheme), &read.text, &limits)
    }

    /// A version's parts, in the vectors' shape.
    fn parts(version: &Version) -> Json {
        let mut answer = json!({
            "written": version.to_string(),
            "pre_release": version.is_pre_release(),
        });
        let more = match version {
            Version::SemVer(version) => json!({
                "major": version.major(),
                "minor": version.minor(),
                "patch": version.patch(),
                "pre": version.pre_release(),
                "build": version.build(),
            }),
            Version::Composer(version) => json!({ "branch": version.is_branch() }),
            Version::Pep440(version) => json!({
                "epoch": version.epoch(),
                "release": version.release(),
                "pre": version.pre_release(),
                "post": version.post_release(),
                "dev": version.dev_release(),
                "local": version.local(),
            }),
            Version::Tag(version) => json!({
                "release": version.release(),
                "suffix": version.suffix(),
            }),
            _ => panic!("a scheme the vectors do not know"),
        };
        if let (Some(answer), Json::Object(more)) = (answer.as_object_mut(), more) {
            answer.extend(more);
        }
        answer
    }

    fn read(input: Json) -> Json {
        let read: Read = serde_json::from_value(input).unwrap();
        match version(&read) {
            Ok(version) => json!({ "ok": parts(&version) }),
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    fn compare(input: Json, case: &str) -> Json {
        let input: Compare = serde_json::from_value(input).unwrap();
        let mut versions = Vec::new();
        for text in &input.versions {
            let read = Read {
                scheme: input.scheme.clone(),
                text: text.clone(),
                limit: None,
            };
            match version(&read) {
                Ok(version) => versions.push(version),
                Err(error) => return json!({ "error": error.kind() }),
            }
        }
        ordered(&versions, case, Version::against, Version::step)
    }

    /// Each of `versions` against each, by `against` and `step`, held to
    /// what an order is.
    fn ordered(
        versions: &[Version],
        case: &str,
        against: impl Fn(&Version, &Version) -> Standing,
        step: impl Fn(&Version, &Version) -> Step,
    ) -> Json {
        let mut standings = Vec::new();
        let mut steps = Vec::new();
        for (index, one) in versions.iter().enumerate() {
            let mut row = Vec::new();
            let mut step_row = Vec::new();
            for two in versions {
                let standing = against(one, two);
                assert_eq!(
                    against(two, one),
                    standing.reversed(),
                    "{case}: {one} {two}"
                );
                assert_eq!(step(two, one), step(one, two), "{case}: {one} {two}");
                row.push(standing.name());
                step_row.push(step(one, two).name());
            }
            assert_eq!(row.get(index).copied(), Some("same"), "{case}: {one}");
            standings.push(row);
            steps.push(step_row);
        }
        json!({ "ok": { "standings": standings, "steps": steps } })
    }

    fn formed(input: Json, case: &str) -> Json {
        let input: Formed = serde_json::from_value(input).unwrap();
        let form = match TagForm::new(&input.form) {
            Ok(form) => form,
            Err(error) => return json!({ "error": error.kind() }),
        };
        let read = |text: &String| Version::read(Scheme::Tag, text, &Limits::default()).unwrap();
        let versions: Vec<Version> = input.versions.iter().map(read).collect();
        ordered(
            &versions,
            case,
            |one, two| one.against_by(two, &form),
            |one, two| one.step_by(two, &form),
        )
    }

    fn mixed(input: Json) -> Json {
        let input: Mixed = serde_json::from_value(input).unwrap();
        match (version(&input.a), version(&input.b)) {
            (Ok(a), Ok(b)) => json!({ "ok": {
                "standing": a.against(&b).name(),
                "step": a.step(&b).name(),
            } }),
            (Err(error), _) | (_, Err(error)) => json!({ "error": error.kind() }),
        }
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Title {
        title: String,
    }

    fn bumped(input: Json) -> Json {
        let Title { title } = serde_json::from_value(input).unwrap();
        json!({ "ok": Bump::read(&title).map(|bump| json!({
            "package": bump.package(),
            "from": bump.from(),
            "to": bump.to(),
        })) })
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Patterned {
        pattern: String,
        title: String,
    }

    fn patterned(input: Json) -> Json {
        let Patterned { pattern, title } = serde_json::from_value(input).unwrap();
        match BumpPattern::new(&pattern) {
            Ok(pattern) => json!({ "ok": pattern.read(&title).map(|bump| json!({
                "package": bump.package(),
                "from": bump.from(),
                "to": bump.to(),
                "size": bump.size().map(Step::name),
            })) }),
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Message {
        message: String,
    }

    fn messaged(input: Json) -> Json {
        let Message { message } = serde_json::from_value(input).unwrap();
        json!({ "ok": Bumps::read(&message).map(|bumps| json!({
            "group": bumps.group(),
            "declared": bumps.declared(),
            "updates": bumps.updates().iter().map(|update| json!({
                "package": update.bump().package(),
                "from": update.bump().from(),
                "to": update.bump().to(),
                "dependency_type": update.dependency_type(),
                "update_type": update.update_type(),
                "group": update.group(),
                "evidence": update.evidence().name(),
                "semver_step": update.semver_step().map(Step::name),
            })).collect::<Vec<_>>(),
            "left_out": bumps.left_out(),
            "complete": bumps.complete(),
        })) })
    }

    fn answer(case: &str, input: Json) -> Json {
        match case.split('/').next() {
            Some("form") => formed(input, case),
            Some("bump") => bumped(input),
            Some("message") => messaged(input),
            Some("pattern") => patterned(input),
            Some("read") => read(input),
            Some("compare") => compare(input, case),
            Some("mixed") => mixed(input),
            _ => panic!("{case}: no such kind of case"),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/version"),
            "version",
            |vector: Vector| {
                let answer = answer(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
