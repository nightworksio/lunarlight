use std::path::{Path, PathBuf};

use lunarlight_arch::table::TABLE;
use lunarlight_arch::{
    Workspace, graph, manifests, readmes, runners, shape, source, vectors, versions, workspace,
};

/// The root workspace, with the crates of every workspace the table lists
/// below it among its packages. Each of those is a workspace of its own so
/// that nothing here needs what it builds with, and it keeps the rules all
/// the same: `cargo metadata` reads its graph without building it.
fn workspace() -> Workspace {
    Workspace::read_every(&root(), &TABLE).expect("cargo metadata describes every workspace")
}

fn root() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    root.canonicalize().expect("the workspace's root exists")
}

/// The PHP extension's workspace, below the main one's root.
const PHP: &str = "bindings/php";

/// What the rules find that is known and waits for the change that mends
/// it, each sentence whole. A finding that is not here fails its rule, so
/// the list cannot grow by itself, and a sentence here that no rule finds
/// fails too, so it is taken out by the change that mends it.
const OPEN: &[&str] = &[
    // The core crates whose sums are not yet each checked or saturating, each
    // given the attribute by the change that bounds its sums.
    "crates/lunarlight-doctor/src/lib.rs:1: is a core crate's root without `#![deny(clippy::arithmetic_side_effects)]`; an overflow panics in a debug build and wraps in a release one, so deny it and check or saturate each sum",
    // The public errors and kinds not yet shaped as SPEC 2.1 asks, each taken
    // out by the change that shapes its crate's errors.
    "crates/lunarlight-cassette/src/replay.rs:38: `Strayed` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-cassette/src/scrub.rs:75: `Refused` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-crypto/src/algorithm.rs:46: `KeyKind` is a public kind without `fn name(self) -> &'static str`; answer its word, in `snake_case`, which its error's `kind()` answers",
    "crates/lunarlight-crypto/src/error.rs:102: `CryptoError` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-crypto/src/error.rs:48: `KeyError` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-egress-reqwest/src/error.rs:9: `BuildError` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-egress/src/hosted.rs:34: `Unkept` is a public error enum without `#[non_exhaustive]`; a variant added later would break every match on it outside its crate",
    "crates/lunarlight-egress/src/hosted.rs:34: `Unkept` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-egress/src/hosts.rs:104: `NotAHost` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-egress/src/origins.rs:136: `NotAnOrigin` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-egress/src/outward.rs:35: `Inward` is a public error enum without `#[non_exhaustive]`; a variant added later would break every match on it outside its crate",
    "crates/lunarlight-egress/src/outward.rs:35: `Inward` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-egress/src/resolver.rs:40: `Unresolved` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-facts/src/facts.rs:127: `ParentKind` is a public kind without `fn name(self) -> &'static str`; answer its word, in `snake_case`, which its error's `kind()` answers",
    "crates/lunarlight-facts/src/facts.rs:158: `CallKind` is a public kind without `fn name(self) -> &'static str`; answer its word, in `snake_case`, which its error's `kind()` answers",
    "crates/lunarlight-facts/src/facts.rs:279: `ExitKind` is a public kind without `fn name(self) -> &'static str`; answer its word, in `snake_case`, which its error's `kind()` answers",
    "crates/lunarlight-facts/src/facts.rs:353: `ImportKind` is a public kind without `fn name(self) -> &'static str`; answer its word, in `snake_case`, which its error's `kind()` answers",
    "crates/lunarlight-facts/src/facts.rs:369: `Error` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-facts/src/facts.rs:59: `DeclarationKind` is a public kind without `fn name(self) -> &'static str`; answer its word, in `snake_case`, which its error's `kind()` answers",
    "crates/lunarlight-facts/src/value.rs:24: `Kind` is a public kind without `fn name(self) -> &'static str`; answer its word, in `snake_case`, which its error's `kind()` answers",
    "crates/lunarlight-feed/src/error.rs:82: `Error` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-http/src/capped.rs:133: `TooLong` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-http/src/challenge.rs:132: `ChallengeError` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-http/src/error.rs:61: `HttpError` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-http/src/link.rs:128: `LinkError` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-http/src/structured.rs:192: `StructuredError` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-json/src/error.rs:133: `Error` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-markdown/src/error.rs:127: `Error` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-messageformat/src/arguments.rs:21: `ArgumentKind` is a public kind enum without `#[non_exhaustive]`; a variant added later would break every match on it outside its crate",
    "crates/lunarlight-messageformat/src/error.rs:9: `MessageError` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-messageformat/src/gettext/error.rs:115: `EvaluationError` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-messageformat/src/gettext/error.rs:15: `PluralFormsError` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-messageformat/src/number.rs:100: `NotANumber` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-messageformat/src/tree.rs:201: `MarkupKind` is a public kind enum without `#[non_exhaustive]`; a variant added later would break every match on it outside its crate",
    "crates/lunarlight-messageformat/src/tree.rs:201: `MarkupKind` is a public kind without `fn name(self) -> &'static str`; answer its word, in `snake_case`, which its error's `kind()` answers",
    "crates/lunarlight-pace/src/budget.rs:72: `Spent` is a public error enum without `#[non_exhaustive]`; a variant added later would break every match on it outside its crate",
    "crates/lunarlight-problem/src/index/refused.rs:68: `Refused` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-problem/src/problem.rs:39: `Problem` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-redact/src/error.rs:14: `RuleError` is a public error enum without `#[non_exhaustive]`; a variant added later would break every match on it outside its crate",
    "crates/lunarlight-signature/src/cavage.rs:514: `Refused` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-signature/src/cavage/sign.rs:25: `SignatureError` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-signature/src/digest.rs:68: `Unnamed` is a public error enum without `#[non_exhaustive]`; a variant added later would break every match on it outside its crate",
    "crates/lunarlight-signature/src/digest.rs:68: `Unnamed` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-signature/src/message.rs:92: `BaseError` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-signature/src/message/presented.rs:239: `Refused` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-signature/src/message/sign.rs:22: `SignatureError` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-signature/src/proof.rs:128: `Unproven` is a public error enum without `#[non_exhaustive]`; a variant added later would break every match on it outside its crate",
    "crates/lunarlight-signature/src/proof.rs:128: `Unproven` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-testkit/src/conformance.rs:159: `Failures` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-testkit/src/golden.rs:337: `Failures` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-testkit/src/polled.rs:35: `StillWaiting` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-testkit/src/script.rs:64: `Strayed` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-testkit/src/vectors.rs:158: `Failures` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-webhook/src/seen.rs:14: `SeenError` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-xml/src/error.rs:103: `Error` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
    "crates/lunarlight-yaml/src/error.rs:123: `Error` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
];

/// Fails with every sentence on a line of its own, so one run names every
/// place a rule is broken. A sentence of [`OPEN`] is passed over.
fn held(rule: &str, broken: &[String]) {
    let new: Vec<&str> = broken
        .iter()
        .map(String::as_str)
        .filter(|sentence| !OPEN.contains(sentence))
        .collect();
    assert!(new.is_empty(), "{rule}:\n  {}\n", new.join("\n  "));
}

#[test]
#[should_panic(expected = "a rule is broken:\n  somewhere:1: something new\n")]
fn a_finding_that_is_not_open_fails_its_rule() {
    // An open finding, when there is one, is passed over; with none open,
    // the new finding alone is named.
    let broken: Vec<String> = OPEN
        .iter()
        .take(1)
        .map(|sentence| (*sentence).to_owned())
        .chain(["somewhere:1: something new".to_owned()])
        .collect();
    held("a rule is broken", &broken);
}

/// An open finding that was mended leaves a line in [`OPEN`] that would pass
/// the same fault over when it comes back.
#[test]
fn every_open_finding_is_still_found() {
    let workspace = workspace();
    let mut found: Vec<String> = graph::violations(&TABLE, &workspace)
        .iter()
        .map(ToString::to_string)
        .collect();
    found.extend(
        source::findings(&TABLE, &workspace)
            .expect("every source can be read")
            .iter()
            .map(ToString::to_string),
    );
    found.extend(
        manifests::findings(&TABLE, &workspace)
            .expect("every manifest can be read")
            .iter()
            .map(ToString::to_string),
    );
    found.extend(
        shape::findings(&TABLE, &workspace)
            .expect("every source can be read")
            .iter()
            .map(ToString::to_string),
    );
    found.extend(readmes::findings(&TABLE, &workspace).expect("every README can be read"));
    found.extend(runners::check(&TABLE, &workspace.root).expect("the runners can be read"));
    let mended: Vec<&str> = OPEN
        .iter()
        .copied()
        .filter(|sentence| !found.iter().any(|there| there == sentence))
        .collect();
    assert!(
        mended.is_empty(),
        "no rule finds these any more; take each out of OPEN in {}:\n  {}\n",
        file!(),
        mended.join("\n  ")
    );
}

/// Every Cargo workspace under the root is one the rules read: a crate in a
/// workspace the table does not list would be under none of them.
#[test]
fn every_workspace_is_listed_in_the_table() {
    let broken = workspace::unlisted(&TABLE, &root()).expect("the tree can be read");
    held("the table and the workspaces on disk differ", &broken);
}

/// AGENTS.md rules 1 and 2: the layering, the runtimes no core crate
/// reaches, the fakes that are never shipped, and `problem` always optional.
#[test]
fn the_dependency_graph_keeps_its_rules() {
    let broken: Vec<String> = graph::violations(&TABLE, &workspace())
        .iter()
        .map(ToString::to_string)
        .collect();
    held("the dependency graph breaks a rule", &broken);
}

/// AGENTS.md rules 3 and 5: no suppressed lint, no way to stop the process
/// outside tests, no `unsafe`, and no derive that prints a credential.
#[test]
fn every_source_keeps_its_rules() {
    let broken: Vec<String> = source::findings(&TABLE, &workspace())
        .expect("every source can be read")
        .iter()
        .map(ToString::to_string)
        .collect();
    held("a source breaks a rule", &broken);
}

/// SPEC 2.1, principles 5 and 6: what keeps the components alike where
/// their users meet them.
#[test]
fn every_component_keeps_its_shape() {
    let broken: Vec<String> = shape::findings(&TABLE, &workspace())
        .expect("every source can be read")
        .iter()
        .map(ToString::to_string)
        .collect();
    held("a component breaks a rule of its shape", &broken);
}

/// CONTRIBUTING.md: every dependency is declared in `[workspace.dependencies]`
/// and nowhere else, and only a crate the table allows carries a
/// `clippy.toml` of its own, which would lift the bans on ambient I/O.
#[test]
fn every_manifest_keeps_its_rules() {
    let broken: Vec<String> = manifests::findings(&TABLE, &workspace())
        .expect("every manifest can be read")
        .iter()
        .map(ToString::to_string)
        .collect();
    held("a manifest breaks a rule", &broken);
}

/// AGENTS.md rule 4: every implementation is handed vectors of one format.
#[test]
fn every_vector_is_in_the_format() {
    let broken = vectors::check(&TABLE, &workspace().root).expect("the vectors can be read");
    held(
        "a vector is not in the format of vectors/README.md",
        &broken,
    );
}

/// AGENTS.md rule 4: a component's Rust runner answers every vector in its
/// directory, one that was just added among them.
#[test]
fn every_vector_runner_reads_its_whole_directory() {
    let broken = runners::check(&TABLE, &workspace().root).expect("the runners can be read");
    held("a vector runner can pass over a vector", &broken);
}

/// Every crate that is taken has a README, which is its crate doc as
/// Markdown unless its row says it is written by hand, and so has every PHP
/// and TypeScript package that is installed.
#[test]
fn every_package_has_its_readme() {
    let mut broken = readmes::findings(&TABLE, &workspace()).expect("every README can be read");
    broken.extend(readmes::packages(&root()).expect("every package can be read"));
    held("a README is missing, or is not its crate doc", &broken);
}

/// An engine answers the version cargo gives it, and a package hands off to
/// it only when that is the version the package was written for: every
/// version written by hand is the root manifest's.
#[test]
fn every_version_written_by_hand_is_the_workspace_s() {
    let root = root();
    let broken = versions::check(&root).expect("the tree can be read");
    held("a version differs from the workspace's", &broken);
    let stated = versions::stated(&root).expect("the tree can be read");
    for file in [
        "bindings/php/Cargo.toml",
        "packages/php/locale/src/Internal/Extension.php",
        "packages/php/redact/src/Internal/Extension.php",
        "packages/php/webhook/src/Internal/Extension.php",
        "packages/ts/redact/package.json",
        "packages/ts/redact/src/wasm.ts",
        "packages/ts/statement/src/read.ts",
        "packages/ts/webhook/src/wasm.ts",
    ] {
        assert!(
            stated.iter().any(|stated| stated.file == file),
            "the version {file} states is not found"
        );
    }
}

#[test]
fn the_workspace_is_read_with_its_sources() {
    let workspace = workspace();
    let arch = workspace
        .packages
        .iter()
        .find(|package| package.name == "lunarlight-arch")
        .expect("this crate is a member");
    assert_eq!(arch.roots.len(), 2, "a library and a binary");
    assert!(arch.reaches.contains_key("cargo_metadata"));
    assert_eq!(workspace.label(&arch.directory), "crates/lunarlight-arch");
    assert!(arch.own_clippy_config, "it reads the workspace from disk");
    assert!(!arch.publishable, "the root manifest publishes nothing");
    let http = workspace
        .packages
        .iter()
        .find(|package| package.name == "lunarlight-http")
        .expect("the crate is a member");
    assert!(!http.own_clippy_config);
}

/// The lines of a `deny.toml` that say something, without the lists that
/// open with one of `lists`.
fn rules_but<'a>(deny: &'a str, lists: &[&str]) -> Vec<&'a str> {
    let mut lines = Vec::new();
    let mut within = false;
    for line in deny.lines().map(str::trim) {
        if lists.contains(&line) {
            within = true;
        }
        if !within && !line.is_empty() && !line.starts_with('#') {
            lines.push(line);
        }
        if within && line == "]" {
            within = false;
        }
    }
    lines
}

/// The PHP extension's `deny.toml` is the main one's, but for the second
/// versions and the licences that ext-php-rs's build brings, each with its
/// reason.
#[test]
fn the_php_extension_s_dependencies_are_held_to_the_same_rules() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let main = std::fs::read_to_string(root.join("deny.toml")).expect("the main deny.toml");
    let php = std::fs::read_to_string(root.join(PHP).join("deny.toml")).expect("its deny.toml");
    let skip = "skip = [";
    let exceptions = "exceptions = [";
    assert!(rules_but(&main, &[]).len() > 40);
    assert_eq!(
        rules_but(&php, &[skip, exceptions]),
        rules_but(&main, &[skip])
    );
    let mut within = false;
    for line in php.lines().map(str::trim) {
        if line == skip {
            within = true;
        } else if line == "]" {
            within = false;
        } else if within {
            assert!(line.contains('@') && line.contains("reason = "), "{line}");
        }
    }
}
