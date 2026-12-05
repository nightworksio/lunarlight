use std::path::Path;

use lunarlight_arch::table::TABLE;
use lunarlight_arch::{Workspace, graph, manifests, runners, source, vectors};

fn workspace() -> Workspace {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = root.canonicalize().expect("the workspace's root exists");
    Workspace::read(&root).expect("cargo metadata describes the workspace")
}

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
