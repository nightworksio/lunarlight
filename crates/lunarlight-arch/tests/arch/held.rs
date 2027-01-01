use std::path::{Path, PathBuf};

use lunarlight_arch::table::{CARRIERS, Layer, REPEATS_NONE, SPEC, TABLE, TWINS, WITHOUT_TABLES};
use lunarlight_arch::{
    Workspace, graph, manifests, readmes, runners, scratch, shape, source, spec, strays, twice,
    twins, umbrella, vectors, versions, workspace,
};

/// The root workspace, with the crates of every workspace the table lists
/// below it among its packages. Each of those is a workspace of its own so
/// that nothing here needs what it builds with, and it keeps the rules all
/// the same: `cargo metadata` reads its graph without building it.
pub(crate) fn workspace() -> Workspace {
    Workspace::read_every(&root(), &TABLE).expect("cargo metadata describes every workspace")
}

/// The crates of the kit: every row of the five layers, which no crate of
/// Moth, no carrier, binding, harness or tool is.
fn kit() -> Vec<&'static str> {
    TABLE
        .rows
        .iter()
        .filter(|row| row.layer <= Layer::Proof)
        .map(|row| row.name)
        .collect()
}

/// The workspace's root, as the file system resolves it.
pub(crate) fn root() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    root.canonicalize().expect("the workspace's root exists")
}

/// The PHP extension's workspace, below the main one's root.
const PHP: &str = "bindings/php";

/// What the rules find that is known and waits for the change that mends
/// it, each sentence whole. A finding that is not here fails its rule, so
/// the list cannot grow by itself, and a sentence here that no rule finds
/// fails too, so it is taken out by the change that mends it.
const OPEN: &[&str] = &[];

/// The twins that are let off reading a constant, as the table lists them.
const EXEMPT: twins::Exempt<'_> = twins::Exempt {
    without: WITHOUT_TABLES,
    repeats_none: REPEATS_NONE,
};

/// Fails with every sentence on a line of its own, so one run names every
/// place a rule is broken. A sentence of [`OPEN`] is passed over.
pub(crate) fn held(rule: &str, broken: &[String]) {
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
        graph::ranks(&TABLE, &workspace)
            .iter()
            .map(ToString::to_string),
    );
    found.extend(
        source::findings(&TABLE, &workspace)
            .expect("every source can be read")
            .iter()
            .map(ToString::to_string),
    );
    found.extend(
        source::strangers(&workspace, &kit(), source::READ_PAST_JSON)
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
    found.extend(
        shape::handed::findings(&TABLE, &workspace, &CARRIERS)
            .expect("every source can be read")
            .iter()
            .map(ToString::to_string),
    );
    found.extend(readmes::findings(&TABLE, &workspace).expect("every README can be read"));
    found.extend(runners::check(&TABLE, &workspace.root).expect("the runners can be read"));
    found.extend(
        twins::check(&TABLE, TWINS, EXEMPT, &workspace.root).expect("the packages can be read"),
    );
    found.extend(
        umbrella::findings(&TABLE, &workspace, &CARRIERS).expect("every library can be read"),
    );
    found.extend(
        umbrella::written::findings(&TABLE, &workspace, &CARRIERS)
            .expect("every carrier's files can be read"),
    );
    found.extend(spec::findings(&TABLE, &SPEC, &workspace).expect("the specification can be read"));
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

/// SPEC 2.4: an application takes each feature crate of Moth without the
/// others. The ranks let one name another a rank below it, and none does,
/// for its tests either. Moth's test doubles are no such crate: no
/// application ships them, and their tests sign in through `moth-auth`.
#[test]
fn none_of_moth_s_feature_crates_names_another() {
    let feature = |name: &str| {
        TABLE
            .rows
            .iter()
            .any(|row| row.name == name && row.layer == Layer::MothFeatures)
            && !TABLE.dev_only.contains(&name)
    };
    let workspace = workspace();
    let mut edges: Vec<(&str, &str)> = workspace
        .packages
        .iter()
        .filter(|package| feature(&package.name))
        .flat_map(|package| {
            package
                .dependencies
                .iter()
                .filter(|to| feature(&to.name) && to.name != package.name)
                .map(|to| (package.name.as_str(), to.name.as_str()))
        })
        .collect();
    edges.sort_unstable();
    edges.dedup();
    assert!(edges.is_empty(), "{edges:?}");
}

/// ADR-0012, decision 8: sign-in, a queue, a migration's run, a workflow and
/// the webhooks an application sends are components of the kit, and the
/// feature crate that joins each to an application names it. That it hands
/// none of it on is held by `every_crate_hands_on_only_what_it_must`.
#[test]
fn a_feature_crate_that_joins_an_engine_names_it() {
    let joined = [
        ("lunarlight-moth-auth", "lunarlight-signin"),
        ("lunarlight-moth-locale", "lunarlight-catalog"),
        ("lunarlight-moth-queue", "lunarlight-queue"),
        ("lunarlight-moth-spa", "lunarlight-spa"),
        ("lunarlight-moth-sql", "lunarlight-sql"),
        ("lunarlight-moth-webhook", "lunarlight-webhook-sender"),
        ("lunarlight-moth-workflow", "lunarlight-workflow"),
    ];
    let workspace = workspace();
    let mut broken = Vec::new();
    for (feature, engine) in joined {
        let package = workspace.packages.iter().find(|one| one.name == feature);
        let package = package.expect("the feature crate is in the workspace");
        if !package.dependencies.iter().any(|to| to.name == engine) {
            broken.push(format!("{feature} does not name {engine}, its engine"));
        }
    }
    held("a feature crate does not name its engine", &broken);
}

/// A type has one name. ADR-0012, decision 8: a crate of the framework
/// hands on no component, and its caller names the engine's crate; a host
/// hands on an adapter it is built on. Any other crate but a carrier hands
/// on of a component only what its own public API names, listed once in
/// its `lib.rs`, and never `Boxed`, which `port!` names in full.
#[test]
fn every_crate_hands_on_only_what_it_must() {
    let broken: Vec<String> = shape::handed::findings(&TABLE, &workspace(), &CARRIERS)
        .expect("every source can be read")
        .iter()
        .map(ToString::to_string)
        .collect();
    held("a crate hands on what it may not", &broken);
}

/// Every Cargo workspace under the root is one the rules read: a crate in a
/// workspace the table does not list would be under none of them.
#[test]
fn every_workspace_is_listed_in_the_table() {
    let broken = workspace::unlisted(&TABLE, &root()).expect("the tree can be read");
    held("the table and the workspaces on disk differ", &broken);
}

/// AGENTS.md rules 1 and 2: the layering, the adapters a core crate names
/// for its tests alone, the runtimes no core crate reaches, the fakes that
/// are never shipped, and `problem` always optional.
#[test]
fn the_dependency_graph_keeps_its_rules() {
    let broken: Vec<String> = graph::violations(&TABLE, &workspace())
        .iter()
        .map(ToString::to_string)
        .collect();
    held("the dependency graph breaks a rule", &broken);
}

/// SPEC 2.2: a crate's rank within its layer is the one its dependencies
/// give it, 0 where it names none of its layer and else one above the
/// highest rank it names there.
#[test]
fn every_rank_is_the_one_its_crate_s_dependencies_give_it() {
    let broken: Vec<String> = graph::ranks(&TABLE, &workspace())
        .iter()
        .map(ToString::to_string)
        .collect();
    held("a crate's rank is not what it names", &broken);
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

/// AGENTS.md rule 4, one answer in every language: what a stranger wrote is
/// read by `json`'s reader, which refuses a key written twice, and never
/// by `serde_json`'s own, which keeps the later of the two where other
/// readers keep the first. The few crates of the kit that read past it say
/// why, and one that no longer does comes off the list.
#[test]
fn every_crate_of_the_kit_reads_a_stranger_s_json_with_each_key_once() {
    let broken: Vec<String> = source::strangers(&workspace(), &kit(), source::READ_PAST_JSON)
        .expect("every source can be read")
        .iter()
        .map(ToString::to_string)
        .collect();
    held("a crate of the kit reads JSON past `json`", &broken);
}

/// ADR-0011: the `lunarlight` crate carries and re-exports every component,
/// each on by default and in its layer's feature, has a part for each
/// feature a component's crate makes optional, and names nothing else; each
/// binding has every component it carries on by default and in its layer's
/// feature. A new component that is left out of a list fails here, and so
/// does a list of the `lunarlight` crate that is not what the table writes.
#[test]
fn every_carrier_carries_its_components_by_default() {
    let workspace = workspace();
    let mut broken =
        umbrella::findings(&TABLE, &workspace, &CARRIERS).expect("every library can be read");
    broken.extend(
        umbrella::written::findings(&TABLE, &workspace, &CARRIERS)
            .expect("every carrier's files can be read"),
    );
    held("a carrier of components leaves one out", &broken);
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

/// AGENTS.md rule 4: a crate that has a package in another language writes
/// its constants into `tables.json`, where a test of the package reads
/// them, and a crate listed as declaring none declares none.
#[test]
fn every_twin_reads_the_tables_its_crate_writes() {
    let broken = twins::check(&TABLE, TWINS, EXEMPT, &root()).expect("the packages can be read");
    held("a twin reads no tables of its crate", &broken);
}

/// Every crate that is taken has a README, which is its crate doc as
/// Markdown unless its row says it is written by hand, and so has the PHP
/// stubs package and every TypeScript package that is installed.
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
        "packages/ts/redact/package.json",
        "packages/ts/redact/src/wasm.ts",
        "packages/ts/statement/src/read.ts",
        "packages/ts/webhook/src/wasm.ts",
        "bindings/python/pyproject.toml",
        "packages/python/redact/pyproject.toml",
        "packages/python/redact/src/lunarlight/redact/__init__.py",
        "packages/go/version.go",
        "packages/swift/Lunarlight/Version.swift",
        ".docs/moth/tutorial.md",
        "crates/lunarlight-moth-tokio/tests/starter/field-notes/Cargo.toml.txt",
        "packages/jvm/README.md",
        "packages/swift/README.md",
    ] {
        assert!(
            stated.iter().any(|stated| stated.file == file),
            "the version {file} states is not found"
        );
    }
    // The page of the other languages installs by SwiftPM and by Gradle.
    let page = ".docs/start/other-languages.md";
    let installs = stated.iter().filter(|stated| stated.file == page);
    assert_eq!(installs.count(), 2, "what {page} installs is not found");
    // A workspace of its own asks for the crates of ours it takes at the
    // version as well, beside the one it gives its own.
    for name in lunarlight_arch::table::standalone() {
        let file = format!("standalone/{name}/Cargo.toml");
        let asked = stated.iter().filter(|stated| stated.file == file).count();
        assert!(asked > 1, "{file} asks for no crate of ours at a version");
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
    for name in lunarlight_arch::table::standalone() {
        let own = workspace
            .packages
            .iter()
            .find(|package| package.name == name);
        assert!(
            own.is_some_and(|package| package.library.is_some()),
            "{name}, a workspace of its own, is read with its crate doc"
        );
    }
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

/// No function is written twice across the crates, or within one, but
/// those `twice.txt` knows of, each with why; and every function it knows
/// of is still a copy, so the list only shrinks.
#[test]
fn no_function_is_written_twice() {
    let list = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("twice.txt"))
        .expect("the list of known copies");
    let broken = twice::findings(&workspace(), &list).expect("every source can be read");
    held(
        "a function is written twice, or twice.txt knows of a copy that is gone",
        &broken,
    );
}

/// A test's scratch is drawn: a directory named by a process's id may
/// hold what an earlier run with that id left.
#[test]
fn no_test_names_its_scratch_by_its_process_s_id() {
    let broken = scratch::findings(&workspace()).expect("every source can be read");
    held("a test names something by its process's id", &broken);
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
        // A list with nothing in it is written on its one line.
        let empty = line
            .strip_suffix(']')
            .is_some_and(|open| lists.contains(&open));
        if !within && !empty && !line.is_empty() && !line.starts_with('#') {
            lines.push(line);
        }
        if within && line == "]" {
            within = false;
        }
    }
    lines
}

/// The PHP extension's `deny.toml` is the main one's, but for the second
/// versions and the licences that ext-php-rs's build brings, and the
/// advisories each lockfile accepts, which name crates only one of them
/// holds. Every entry of those lists carries its reason.
#[test]
fn the_php_extension_s_dependencies_are_held_to_the_same_rules() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let main = std::fs::read_to_string(root.join("deny.toml")).expect("the main deny.toml");
    let php = std::fs::read_to_string(root.join(PHP).join("deny.toml")).expect("its deny.toml");
    let skip = "skip = [";
    let exceptions = "exceptions = [";
    let ignore = "ignore = [";
    assert!(rules_but(&main, &[]).len() > 40);
    assert_eq!(
        rules_but(&php, &[skip, exceptions, ignore]),
        rules_but(&main, &[skip, ignore])
    );
    for deny in [&main, &php] {
        let mut within = None;
        for line in deny.lines().map(str::trim) {
            if line == skip || line == ignore {
                within = Some(line);
            } else if line == "]" {
                within = None;
            } else if within == Some(skip) {
                assert!(line.contains('@') && line.contains("reason = "), "{line}");
            } else if within == Some(ignore) {
                assert!(
                    line.contains("RUSTSEC-") && line.contains("reason = "),
                    "{line}"
                );
            }
        }
    }
}

/// A test that makes a scripted fake ends it: code that carries on past
/// what it refused leaves no trace of it but what `finish` says.
#[test]
fn every_test_ends_the_scripted_fake_it_makes() {
    let broken = strays::findings(&workspace()).expect("every source can be read");
    held("a test makes a scripted fake and does not end it", &broken);
}
