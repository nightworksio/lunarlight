use std::collections::{BTreeMap, BTreeSet};

use super::{Graph, Reach, graph, reached};
use crate::workspace::{Dependency, Kind, Package, Workspace};

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

fn map(pairs: &[(&str, &[&str])]) -> BTreeMap<String, BTreeSet<String>> {
    pairs
        .iter()
        .map(|(name, needs)| ((*name).to_owned(), set(needs)))
        .collect()
}

/// secret below http below webhook, and glob beside them, which the test
/// kit uses, whose tests http and glob take; secret, webhook and glob have
/// packages, and webhook's require secret's.
fn small() -> Graph {
    Graph {
        crates: map(&[
            ("lunarlight-secret", &[]),
            ("lunarlight-http", &["lunarlight-secret"]),
            (
                "lunarlight-webhook",
                &["lunarlight-http", "lunarlight-secret"],
            ),
            ("lunarlight-glob", &[]),
            ("lunarlight-testkit", &["lunarlight-glob"]),
            ("lunarlight-arch", &[]),
        ]),
        tests: map(&[
            ("lunarlight-http", &["lunarlight-testkit"]),
            ("lunarlight-glob", &["lunarlight-testkit"]),
            ("lunarlight-secret", &[]),
        ]),
        php: map(&[("secret", &[]), ("webhook", &["secret"]), ("glob", &[])]),
        ts: map(&[("secret", &[]), ("webhook", &["secret"])]),
        vectors: set(&["webhook", "glob"]),
    }
}

fn some(crates: &[&str], php: &[&str], ts: &[&str], vectors: &[&str]) -> Reach {
    Reach::Some {
        crates: set(crates),
        php: set(php),
        ts: set(ts),
        vectors: set(vectors),
    }
}

#[test]
fn a_crate_reaches_what_depends_on_it_and_their_packages_and_vectors() {
    assert_eq!(
        reached(&["crates/lunarlight-http/src/lib.rs"], &small()),
        some(
            &["lunarlight-arch", "lunarlight-http", "lunarlight-webhook"],
            &["webhook"],
            &["webhook"],
            &["webhook"]
        )
    );
    assert_eq!(
        reached(&["crates/lunarlight-secret/src/lib.rs"], &small()),
        some(
            &[
                "lunarlight-arch",
                "lunarlight-http",
                "lunarlight-secret",
                "lunarlight-webhook"
            ],
            &["secret", "webhook"],
            &["secret", "webhook"],
            &["webhook"]
        )
    );
}

#[test]
fn a_crate_reaches_the_tests_that_use_it_and_no_further() {
    assert_eq!(
        reached(&["crates/lunarlight-glob/src/lib.rs"], &small()),
        some(
            &[
                "lunarlight-arch",
                "lunarlight-glob",
                "lunarlight-http",
                "lunarlight-testkit"
            ],
            &["glob"],
            &[],
            &["glob"]
        )
    );
}

#[test]
fn a_component_s_vectors_reach_its_crate_and_packages_alone() {
    assert_eq!(
        reached(&["vectors/webhook/a.json"], &small()),
        some(
            &["lunarlight-arch", "lunarlight-webhook"],
            &["webhook"],
            &["webhook"],
            &["webhook"]
        )
    );
}

#[test]
fn a_package_reaches_the_packages_that_require_it() {
    assert_eq!(
        reached(&["packages/php/secret/src/Secret.php"], &small()),
        some(&["lunarlight-arch"], &["secret", "webhook"], &[], &[])
    );
    assert_eq!(
        reached(&["packages/ts/webhook/src/index.ts"], &small()),
        some(&["lunarlight-arch"], &[], &["webhook"], &[])
    );
}

#[test]
fn a_file_every_check_reads_or_one_not_known_reaches_everything() {
    for path in [
        "Cargo.lock",
        ".github/workflows/ci.yml",
        "packages/ts/tools/sizes.ts",
        "vectors/README.md",
        "crates/lunarlight-new/src/lib.rs",
        "packages/php/new/src/A.php",
        "packages/ts/package.json",
        "vectors/new/a.json",
        "typos.toml",
        "docs/a.md",
    ] {
        assert_eq!(
            reached(&["crates/lunarlight-glob/src/lib.rs", path], &small()),
            Reach::Everything,
            "{path}"
        );
    }
}

#[test]
fn the_specification_reaches_the_crate_of_the_rules_alone() {
    for path in ["SPEC.md", ".docs/spec/l0.md"] {
        assert_eq!(
            reached(&[path], &small()),
            some(&["lunarlight-arch"], &[], &[], &[]),
            "{path}"
        );
    }
    let mut without = small();
    without.crates.remove("lunarlight-arch");
    assert_eq!(reached(&["SPEC.md"], &without), some(&[], &[], &[], &[]));
}

#[test]
fn prose_reaches_nothing() {
    assert_eq!(
        reached(
            &[
                "README.md",
                "NOTICE.MD",
                ".docs/adr/0001.md",
                ".planning/x",
                ".claude/y"
            ],
            &small()
        ),
        some(&[], &[], &[], &[])
    );
    assert_eq!(reached(&[], &small()), some(&[], &[], &[], &[]));
}

#[test]
fn the_projects_the_kit_is_held_to_reach_nothing() {
    assert_eq!(
        reached(
            &["examples/ci/ts/src/add.ts", "examples/ci/rust/Cargo.lock"],
            &small()
        ),
        some(&[], &[], &[], &[])
    );
}

#[test]
fn the_reach_is_written_a_line_to_each_thing() {
    assert_eq!(Reach::Everything.lines(), "everything\n");
    assert_eq!(
        some(&["lunarlight-glob"], &["glob"], &["glob", "x"], &["glob"]).lines(),
        "crate lunarlight-glob\nphp glob\nts glob\nts x\nvectors glob\n"
    );
    assert_eq!(some(&[], &[], &[], &[]).lines(), "");
}

fn package(name: &str, needs: &[(&str, Kind)]) -> Package {
    Package {
        name: name.to_owned(),
        dependencies: needs
            .iter()
            .map(|(need, kind)| Dependency {
                name: (*need).to_owned(),
                kind: *kind,
                optional: false,
            })
            .collect(),
        ..Package::default()
    }
}

#[test]
fn the_graph_is_read_from_the_workspace_and_the_packages_manifests() {
    let root = std::env::temp_dir().join(format!("lunarlight-affected-{}", std::process::id()));
    let write = |path: &str, text: &str| {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("a directory");
        std::fs::write(path, text).expect("a file");
    };
    write(
        "packages/php/webhook/composer.json",
        r#"{"require": {"php": ">=8.4", "nightworksio/lunarlight-secret": "*"}}"#,
    );
    write("packages/php/secret/composer.json", "{}");
    write("packages/php/broken/composer.json", "not json");
    write("packages/php/tools/README.md", "no manifest");
    write(
        "packages/ts/webhook/package.json",
        r#"{"dependencies": {"@nightworksio/lunarlight-secret": "1"}}"#,
    );
    write("vectors/webhook/a.json", "{}");
    write("vectors/README.md", "");
    let workspace = Workspace {
        root: root.clone(),
        packages: vec![
            package(
                "lunarlight-webhook",
                &[
                    ("lunarlight-secret", Kind::Normal),
                    ("lunarlight-clock", Kind::Build),
                    ("lunarlight-testkit", Kind::Dev),
                    ("serde", Kind::Normal),
                ],
            ),
            package("lunarlight-secret", &[]),
            package("lunarlight-clock", &[]),
            package("lunarlight-testkit", &[]),
        ],
    };
    let read = graph(&root, &workspace).expect("the graph");
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(
        read,
        Graph {
            crates: map(&[
                ("lunarlight-clock", &[]),
                ("lunarlight-secret", &[]),
                ("lunarlight-testkit", &[]),
                (
                    "lunarlight-webhook",
                    &["lunarlight-clock", "lunarlight-secret"]
                ),
            ]),
            tests: map(&[
                ("lunarlight-clock", &[]),
                ("lunarlight-secret", &[]),
                ("lunarlight-testkit", &[]),
                ("lunarlight-webhook", &["lunarlight-testkit"]),
            ]),
            php: map(&[("broken", &[]), ("secret", &[]), ("webhook", &["secret"])]),
            ts: map(&[("webhook", &["secret"])]),
            vectors: set(&["webhook"]),
        }
    );
}

#[test]
fn a_tree_without_its_packages_cannot_be_read() {
    let root = std::env::temp_dir().join("lunarlight-affected-nothing-here");
    assert!(graph(&root, &Workspace::default()).is_err());
}

#[test]
fn a_tree_with_its_php_packages_and_without_its_typescript_ones_cannot_be_read() {
    let root = std::env::temp_dir().join(format!("lunarlight-affected-php-{}", std::process::id()));
    std::fs::create_dir_all(root.join("packages/php")).expect("a directory");
    let read = graph(&root, &Workspace::default());
    let _ = std::fs::remove_dir_all(&root);
    assert!(read.is_err_and(|error| error.to_string().contains("packages/ts")));
}

#[test]
fn a_manifest_that_cannot_be_read_is_said_so() {
    use std::os::unix::fs::PermissionsExt;

    let root =
        std::env::temp_dir().join(format!("lunarlight-affected-shut-{}", std::process::id()));
    let manifest = root.join("packages/php/shut/composer.json");
    std::fs::create_dir_all(manifest.parent().expect("a parent")).expect("a directory");
    std::fs::write(&manifest, "{}").expect("a file");
    std::fs::set_permissions(&manifest, std::fs::Permissions::from_mode(0o000)).expect("shut");
    let read = graph(&root, &Workspace::default());
    let _ = std::fs::set_permissions(&manifest, std::fs::Permissions::from_mode(0o644));
    let _ = std::fs::remove_dir_all(&root);
    assert!(read.is_err_and(|error| {
        error
            .to_string()
            .contains("composer.json could not be read")
    }));
}

#[test]
fn a_crate_named_for_no_component_reaches_no_package() {
    let mut graph = small();
    graph
        .crates
        .insert("bridge".to_owned(), set(&["lunarlight-secret"]));
    assert_eq!(
        reached(&["crates/bridge/src/lib.rs"], &graph),
        some(&["bridge", "lunarlight-arch"], &[], &[], &[])
    );
}
