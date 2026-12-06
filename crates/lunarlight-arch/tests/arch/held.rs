use std::path::Path;

use lunarlight_arch::table::TABLE;
use lunarlight_arch::{Workspace, graph, manifests, runners, source, vectors};

/// The main workspace, with the crate of the PHP extension among its
/// packages. That crate is a workspace of its own, so that nothing here needs
/// PHP to build, and it keeps the rules all the same: `cargo metadata` reads
/// its graph without building it.
fn workspace() -> Workspace {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = root.canonicalize().expect("the workspace's root exists");
    let mut workspace = Workspace::read(&root).expect("cargo metadata describes the workspace");
    let php = Workspace::read(&root.join(PHP)).expect("cargo metadata describes the PHP extension");
    workspace.packages.extend(php.packages);
    workspace
}

/// The PHP extension's workspace, below the main one's root.
const PHP: &str = "bindings/php";

/// Fails with every sentence on a line of its own, so one run names every
/// place a rule is broken.
fn held(rule: &str, broken: &[String]) {
    assert!(broken.is_empty(), "{rule}:\n  {}\n", broken.join("\n  "));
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
