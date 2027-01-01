use std::collections::BTreeMap;

use super::*;
use crate::layout::{Role, Row, Table};
use crate::shape::crates;
use crate::shape::tests::{Scratch, said};
use crate::workspace::Dependency;

const ROWS: &[Row<u8>] = &[
    Row::new("base", 0, Role::Core),
    Row::new("problem", 1, Role::Core),
    Row::new("upper", 2, Role::Core),
    Row::new("testkit", 2, Role::Core),
    Row::new("host", 2, Role::Host),
    Row::new("tooling", 2, Role::Tooling),
    Row::new("backend", 2, Role::Backend { of: "upper" }),
    Row::new("adapter", 2, Role::Adapter { of: "upper" }),
];

const TABLE: Table<u8> = Table {
    rows: ROWS,
    workspaces: &[],
    file: "table.rs",
    prefix: "",
    runtimes: &[],
    allows: &[],
    framework: &[],
    refused: &[],
    dev_only: &[],
    runs_fakes: &[],
    tested_with: &[],
    optional_only: &[],
    unpublished: false,
    crate_only: &[],
    passed_over: &[],
};

/// A public error of a crate, which answers its kind.
const ERROR: &str = "pub struct Refused;\nimpl std::error::Error for Refused {}\n";

/// A crate's manifest, with its `[features]` written as `features`.
fn manifest(name: &str, features: &str) -> String {
    format!("[package]\nname = \"{name}\"\n\n[features]\n{features}")
}

/// What the rule finds in `workspace`, its crates read first.
fn explained(workspace: &Workspace) -> Result<Vec<Finding>, ReadError> {
    let table = TABLE.ranked();
    findings(workspace, &crates(&table, workspace)?, table.prefix)
}

/// What the rule finds in `packages`, each written into `scratch` first
/// with its root's source and the manifest its features make.
fn found(scratch: &Scratch, packages: &[(Package, &str)]) -> Vec<String> {
    for (package, source) in packages {
        let directory = package
            .directory
            .strip_prefix(&scratch.workspace(Vec::new()).root)
            .expect("a package is in the scratch directory")
            .display()
            .to_string();
        let features = package
            .features
            .iter()
            .map(|(name, turned)| format!("{name} = {turned:?}\n"))
            .collect::<Vec<_>>()
            .concat();
        scratch.write(
            &format!("{directory}/Cargo.toml"),
            &manifest(&package.name, &features),
        );
        scratch.write(&format!("{directory}/src/lib.rs"), source);
    }
    let workspace = scratch.workspace(
        packages
            .iter()
            .map(|(package, _)| package.clone())
            .collect(),
    );
    said(explained(&workspace))
}

/// `package` with the features `features`, each with what it turns on.
fn with_features(mut package: Package, features: &[(&str, &[&str])]) -> Package {
    package.features = features
        .iter()
        .map(|(name, turned)| {
            (
                (*name).to_owned(),
                turned.iter().map(|entry| (*entry).to_owned()).collect(),
            )
        })
        .collect::<BTreeMap<_, _>>();
    package
}

/// `package` naming `name` as a normal dependency.
fn depending(mut package: Package, name: &str, optional: bool) -> Package {
    package.dependencies.push(Dependency {
        name: name.to_owned(),
        kind: Kind::Normal,
        optional,
    });
    package
}

#[test]
fn an_explained_error_behind_the_feature_breaks_nothing() {
    let scratch = Scratch::new("explained-kept");
    let upper = with_features(
        scratch.package("upper"),
        &[(
            "problem",
            &["dep:problem", "base?/problem", "other/problem"],
        )],
    );
    let explained = format!("{ERROR}impl problem::Explain for crate::Refused {{}}\n");
    assert_eq!(
        found(
            &scratch,
            &[(scratch.package("problem"), ""), (upper, &explained)]
        ),
        Vec::<String>::new()
    );
}

#[test]
fn an_error_with_no_conversion_is_named_at_its_keyword() {
    let scratch = Scratch::new("explained-error");
    let upper = with_features(scratch.package("upper"), &[("problem", &["dep:problem"])]);
    let text = format!(
        "{ERROR}pub enum OtherError {{}}\nimpl Explain for OtherError {{}}\nimpl Display for Refused {{}}\n"
    );
    assert_eq!(
        found(
            &scratch,
            &[(scratch.package("problem"), ""), (upper, &text)]
        ),
        [
            "crates/upper/src/lib.rs:1: `Refused` is a public error that does not convert into a problem; implement `Explain` for it in this crate, under its `problem` feature, so a caller that maps every error to a problem finds no hole"
        ]
    );
}

#[test]
fn a_problem_feature_out_of_shape_is_named_at_its_line() {
    let scratch = Scratch::new("explained-feature");
    let explained = format!("{ERROR}impl Explain for Refused {{}}\n");
    let missing = scratch.package("upper");
    assert_eq!(
        found(
            &scratch,
            &[(scratch.package("problem"), ""), (missing, &explained)]
        ),
        [
            "crates/upper/Cargo.toml:1: `upper` has public errors and no `problem` feature; add `problem = [\"dep:problem\"]` with `problem` an optional dependency, and explain each error under it"
        ]
    );
    let without = with_features(scratch.package("upper"), &[("problem", &["base?/problem"])]);
    assert_eq!(
        found(
            &scratch,
            &[(scratch.package("problem"), ""), (without, &explained)]
        ),
        [
            "crates/upper/Cargo.toml:5: `upper` has a `problem` feature that does not turn on `dep:problem`; the feature is where the crate's errors convert into a problem"
        ]
    );
    let more = with_features(
        scratch.package("upper"),
        &[("problem", &["dep:problem", "dep:serde", "json"])],
    );
    assert_eq!(
        found(
            &scratch,
            &[(scratch.package("problem"), ""), (more, &explained)]
        ),
        [
            "crates/upper/Cargo.toml:5: `upper` has a `problem` feature that turns on `dep:serde`, `json`; it turns on `dep:problem` and the `problem` feature of the crate's dependencies, nothing else, so explaining a problem brings in nothing more"
        ]
    );
}

#[test]
fn a_lower_crate_s_errors_are_explained_in_its_file_of_the_problem_crate() {
    let scratch = Scratch::new("explained-lower");
    let problem = with_features(
        depending(scratch.package("problem"), "base", true),
        &[("base", &["dep:base"])],
    );
    let root = "#[cfg(feature = \"base\")]\nmod base;\n";
    scratch.write(
        "crates/problem/src/base.rs",
        "use base::Refused;\nimpl crate::Explain for Refused {}\n",
    );
    assert_eq!(
        found(
            &scratch,
            &[(problem.clone(), root), (scratch.package("base"), ERROR)]
        ),
        Vec::<String>::new()
    );
    let nested = "mod base { mod refused; }\n";
    scratch.write(
        "crates/problem/src/base/refused.rs",
        "impl Explain for base::Refused {}\n",
    );
    assert_eq!(
        found(
            &scratch,
            &[(problem.clone(), nested), (scratch.package("base"), ERROR)]
        ),
        Vec::<String>::new(),
        "a file under the directory of its name counts"
    );
    let scratch = Scratch::new("explained-lower-elsewhere");
    let problem = with_features(
        depending(scratch.package("problem"), "base", true),
        &[("base", &["dep:base"])],
    );
    let elsewhere = "impl Explain for base::Refused {}\nmod basement;\n";
    scratch.write(
        "crates/problem/src/basement.rs",
        "impl Explain for Refused {}\n",
    );
    assert_eq!(
        found(
            &scratch,
            &[(problem, elsewhere), (scratch.package("base"), ERROR)]
        ),
        [
            "crates/base/src/lib.rs:1: `Refused` is a public error that does not convert into a problem; implement `Explain` for it in `problem`'s `src/base.rs`, so a caller that maps every error to a problem finds no hole"
        ]
    );
}

#[test]
fn the_problem_crate_names_a_lower_crate_always_or_by_its_feature_alone() {
    let scratch = Scratch::new("explained-named");
    let root = "mod base;\n";
    scratch.write(
        "crates/problem/src/base.rs",
        "impl Explain for Refused {}\n",
    );
    let always = depending(scratch.package("problem"), "base", false);
    assert_eq!(
        found(
            &scratch,
            &[(always, root), (scratch.package("base"), ERROR)]
        ),
        Vec::<String>::new(),
        "a crate it always names needs no feature"
    );
    let unnamed = depending(scratch.package("problem"), "base", true);
    let tested = depending(scratch.package("problem"), "base", false);
    let mut tested = tested;
    tested.dependencies[0].kind = Kind::Dev;
    for problem in [scratch.package("problem"), tested] {
        assert_eq!(
            found(
                &scratch,
                &[(problem, root), (scratch.package("base"), ERROR)]
            ),
            [
                "crates/problem/Cargo.toml:1: `problem` names no `base`, whose public errors it explains; add it as an optional dependency, turned on by a feature `base = [\"dep:base\"]`"
            ]
        );
    }
    for problem in [
        unnamed.clone(),
        with_features(unnamed, &[("base", &["dep:base", "dep:serde"])]),
    ] {
        let line = if problem.features.is_empty() { 1 } else { 5 };
        assert_eq!(
            found(
                &scratch,
                &[(problem, root), (scratch.package("base"), ERROR)]
            ),
            [format!(
                "crates/problem/Cargo.toml:{line}: `problem` turns on `base` without a feature `base = [\"dep:base\"]`; a feature of the crate's short name turning on the crate alone is how a caller explains its errors and nothing more"
            )]
        );
    }
}

#[test]
fn a_backend_s_and_an_adapter_s_error_is_explained_as_a_core_crate_s_is() {
    let scratch = Scratch::new("explained-backend");
    for name in ["backend", "adapter"] {
        let package = with_features(scratch.package(name), &[("problem", &["dep:problem"])]);
        assert_eq!(
            found(
                &scratch,
                &[(scratch.package("problem"), ""), (package, ERROR)]
            ),
            [format!(
                "crates/{name}/src/lib.rs:1: `Refused` is a public error that does not convert into a problem; implement `Explain` for it in this crate, under its `problem` feature, so a caller that maps every error to a problem finds no hole"
            )]
        );
    }
}

#[test]
fn a_host_s_error_with_no_conversion_is_named_as_any_crate_s_is() {
    let scratch = Scratch::new("explained-host");
    let host = with_features(scratch.package("host"), &[("problem", &["dep:problem"])]);
    assert_eq!(
        found(&scratch, &[(scratch.package("problem"), ""), (host, ERROR)]),
        [
            "crates/host/src/lib.rs:1: `Refused` is a public error that does not convert into a problem; implement `Explain` for it in this crate, under its `problem` feature, so a caller that maps every error to a problem finds no hole"
        ]
    );
}

#[test]
fn what_needs_no_conversion_is_passed_over() {
    let scratch = Scratch::new("explained-passed");
    let none = "pub struct Plain;\npub(crate) struct HiddenError;\nstruct PrivateError;\n";
    assert_eq!(
        found(
            &scratch,
            &[
                (scratch.package("problem"), ERROR),
                (scratch.package("testkit"), ERROR),
                (scratch.package("tooling"), ERROR),
                (scratch.package("upper"), none),
                (scratch.package("unplaced"), ERROR),
            ]
        ),
        Vec::<String>::new()
    );
    assert_eq!(
        found(&scratch, &[(scratch.package("upper"), ERROR)]),
        Vec::<String>::new(),
        "with no crate of problems, nothing is explained into one"
    );
    let reasons: Vec<&str> = UNEXPLAINED.iter().map(|(name, _)| *name).collect();
    assert_eq!(
        reasons,
        ["testkit", "problem", "bridge", "php", "check", "shots"]
    );
    assert!(UNEXPLAINED.iter().all(|(_, why)| !why.is_empty()));
}

#[test]
fn a_manifest_that_cannot_be_read_is_an_error() {
    let scratch = Scratch::new("explained-unread");
    let upper = scratch.package("upper");
    scratch.write("crates/upper/src/lib.rs", ERROR);
    scratch.write("crates/problem/src/lib.rs", "");
    let workspace = scratch.workspace(vec![scratch.package("problem"), upper]);
    assert!(explained(&workspace).is_err(), "no manifest");
    let workspace = scratch.workspace(vec![scratch.package("problem"), scratch.package("gone")]);
    assert!(
        explained(&workspace).is_ok(),
        "an unplaced crate is not read"
    );
}
