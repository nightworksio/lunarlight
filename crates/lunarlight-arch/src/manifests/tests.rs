use std::path::{Path, PathBuf};

use super::*;

fn outside(manifest: &str) -> Vec<(usize, String)> {
    outside_the_table(manifest)
        .into_iter()
        .map(|outside| (outside.line, outside.name))
        .collect()
}

fn named(line: usize, name: &str) -> (usize, String) {
    (line, name.to_owned())
}

#[test]
fn a_dependency_taken_from_the_workspace_is_inside() {
    let manifest = "\
[package]
name = \"a\"
version = \"1\"

[dependencies]
serde.workspace = true
jiff = { workspace = true, features = [\"std\"] }
js-sys = {workspace=true, optional = true}

[dev-dependencies]
serde_json.workspace = true

[lints]
workspace = true
";
    assert_eq!(outside(manifest), []);
}

#[test]
fn a_version_a_path_or_a_git_source_of_its_own_is_outside() {
    let manifest = "\
[dependencies]
serde = \"1\"
local = { path = \"../local\" }
forked = { git = \"https://example.com/forked\" }
dotted.version = \"1\"

[dev-dependencies]
tested = \"2\"

[build-dependencies]
built = \"3\"
";
    assert_eq!(
        outside(manifest),
        [
            named(2, "serde"),
            named(3, "local"),
            named(4, "forked"),
            named(5, "dotted"),
            named(8, "tested"),
            named(11, "built"),
        ]
    );
}

#[test]
fn a_dependency_of_one_target_is_read_like_any_other() {
    let manifest = "\
[target.'cfg(unix)'.dependencies]
inside.workspace = true
outside = \"1\"

[target.wasm32-unknown-unknown.dev-dependencies.tabled]
version = \"1\"
";
    assert_eq!(outside(manifest), [named(3, "outside"), named(5, "tabled")]);
}

#[test]
fn a_dependency_written_as_a_table_inherits_by_its_workspace_key() {
    let inside = "[dependencies.serde]\nworkspace = true\nfeatures = [\"derive\"]\n";
    assert_eq!(outside(inside), []);
    let own = "[dependencies.serde]\nversion = \"1\"\nfeatures = [\"derive\"]\n";
    assert_eq!(outside(own), [named(1, "serde")]);
    let unset = "[dependencies.serde]\nworkspace = false\n[dependencies.other]\n";
    assert_eq!(outside(unset), [named(1, "serde"), named(3, "other")]);
}

#[test]
fn a_dependency_inherits_when_any_of_its_dotted_keys_says_so() {
    let manifest = "\
[dependencies]
serde.features = [\"derive\"]
serde.workspace = true
alone.features = [\"derive\"]
unset.workspace = false
";
    assert_eq!(outside(manifest), [named(4, "alone"), named(5, "unset")]);
}

#[test]
fn only_the_dependency_tables_are_read() {
    let manifest = "\
[package]
name = \"a\"
version = \"1\"

[features]
default = [\"std\"]

[package.metadata.dependencies]
not-one = \"1\"

[not-dependencies]
nor-this = \"1\"

[xdependencies.name]
version = \"1\"

[workspace.dependencies]
declared = \"1\"
";
    assert_eq!(outside(manifest), []);
    assert_eq!(outside("[features]\nserde = [\"dep:serde\"]\n"), []);
    assert_eq!(outside("serde = \"1\"\n"), []);
}

#[test]
fn comments_and_the_lines_a_value_continues_on_are_not_dependencies() {
    let manifest = "\
[dependencies]
# commented = \"1\"
serde = { workspace = true, features = [
    \"derive\",
] }
jiff.workspace = true # outside = \"1\"
\"quoted\" = \"1\"
 = \"1\"
";
    assert_eq!(outside(manifest), []);
}

#[test]
fn an_inline_table_inherits_only_by_a_workspace_key_of_its_own() {
    assert_eq!(
        outside("[dependencies]\nserde = \"workspace=true\"\n"),
        [named(2, "serde")]
    );
    assert_eq!(
        outside("[dependencies]\nserde.features = { workspace = true }\n"),
        [named(2, "serde")]
    );
    assert_eq!(
        outside("[dependencies]\nserde = { workspace = false }\n"),
        [named(2, "serde")]
    );
    assert_eq!(
        outside("[dependencies]\nserde.workspace = \"true\"\n"),
        [named(2, "serde")]
    );
}

#[test]
fn a_header_names_a_dependency_table_only_by_its_last_keys() {
    assert!(dependency_table("dependencies"));
    assert!(dependency_table("dev-dependencies"));
    assert!(dependency_table("target.x.build-dependencies"));
    assert!(dependency_table("target.'cfg(unix)'.dependencies"));
    assert!(!dependency_table("dependencies.serde"));
    assert!(!dependency_table("workspace.dependencies"));
    assert!(!dependency_table("target.dependencies"));
    assert!(!dependency_table("targets.x.dependencies"));
    assert!(!dependency_table("target.xdependencies"));
    assert!(!dependency_table("xdependencies"));
    assert!(matches!(placed("dependencies"), Place::Table));
    assert!(matches!(placed("build-dependencies.cc"), Place::One("cc")));
    assert!(matches!(placed("package"), Place::Elsewhere));
    assert!(matches!(placed("dependencies.'quoted'"), Place::Elsewhere));
    assert!(matches!(
        placed("target.x.dependencies.serde"),
        Place::One("serde")
    ));
    assert!(matches!(placed("dependencies.x.y"), Place::Elsewhere));
    assert!(matches!(placed("workspace.dependencies"), Place::Elsewhere));
}

#[test]
fn a_bare_key_is_letters_digits_and_the_three_marks() {
    assert!(bare("serde_json"));
    assert!(bare("js-sys.workspace"));
    assert!(bare("a1"));
    assert!(!bare(""));
    assert!(!bare("\"quoted\""));
    assert!(!bare("with space"));
}

fn package(name: &str, own_clippy_config: bool, directory: &Path) -> Package {
    Package {
        name: name.to_owned(),
        own_clippy_config,
        directory: directory.to_path_buf(),
        ..Package::default()
    }
}

/// This crate's own directory, whose manifest takes every dependency from
/// the workspace.
fn here() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn a_clippy_toml_is_stray_unless_the_table_allows_it() {
    let here = here();
    assert!(stray_clippy_config(&package(
        "lunarlight-http",
        true,
        &here
    )));
    assert!(!stray_clippy_config(&package(
        "lunarlight-http",
        false,
        &here
    )));
    assert!(!stray_clippy_config(&package(
        "lunarlight-arch",
        true,
        &here
    )));
    assert!(!stray_clippy_config(&package(
        "lunarlight-secret",
        true,
        &here
    )));
    assert!(!stray_clippy_config(&package(
        "lunarlight-egress-fetch",
        true,
        &here
    )));
    assert!(
        stray_clippy_config(&package("lunarlight-unplaced", true, &here)),
        "a crate the table does not place is allowed nothing"
    );
    assert!(!stray_clippy_config(&package(
        "lunarlight-unplaced",
        false,
        &here
    )));
}

#[test]
fn a_stray_clippy_toml_is_found_with_the_crate_and_the_fix() {
    let here = here();
    let workspace = Workspace {
        root: here.clone(),
        packages: vec![
            package("lunarlight-arch", true, &here),
            package("lunarlight-http", true, &here),
        ],
    };
    let found = findings(&workspace).expect("the manifest is read");
    assert_eq!(
        found,
        [Finding {
            file: "clippy.toml".to_owned(),
            line: 1,
            what: "is a clippy.toml of lunarlight-http's own, which lifts the workspace's bans on ambient I/O; delete it, or allow it in crates/lunarlight-arch/src/table.rs with the reason".to_owned(),
        }]
    );
    assert!(
        found[0]
            .to_string()
            .starts_with("clippy.toml:1: is a clippy.toml of lunarlight-http's own")
    );
}

#[test]
fn a_dependency_outside_the_table_is_found_with_its_manifest_and_line() {
    let root = std::env::temp_dir().join(format!("lunarlight-arch-{}", std::process::id()));
    let member = root.join("crates/member");
    std::fs::create_dir_all(&member).expect("the directory is made");
    std::fs::write(
        member.join("Cargo.toml"),
        "[package]\nname = \"member\"\n\n[dependencies]\nserde = \"1\"\n",
    )
    .expect("the manifest is written");
    let workspace = Workspace {
        root: root.clone(),
        packages: vec![package("lunarlight-http", false, &member)],
    };
    let found = findings(&workspace);
    std::fs::remove_dir_all(&root).expect("the directory is removed");
    assert_eq!(
        found.expect("the manifest is read"),
        [Finding {
            file: "crates/member/Cargo.toml".to_owned(),
            line: 5,
            what: "declares serde on its own; declare it in [workspace.dependencies] of the root Cargo.toml and name it here with `workspace = true`".to_owned(),
        }]
    );
}

#[test]
fn a_manifest_that_cannot_be_read_is_an_error_naming_it() {
    let nowhere = here().join("no-such-directory");
    let workspace = Workspace {
        root: here(),
        packages: vec![package("lunarlight-arch", false, &nowhere)],
    };
    let error = findings(&workspace).expect_err("there is no manifest to read");
    assert!(error.to_string().starts_with(&format!(
        "{} could not be read: ",
        nowhere.join("Cargo.toml").display()
    )));
}
