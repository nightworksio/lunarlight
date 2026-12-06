use std::path::{Path, PathBuf};

use super::*;
use crate::layout::Row;
use crate::workspace::Package;

#[test]
fn a_root_denies_arithmetic_only_with_the_inner_attribute() {
    assert!(denies_arithmetic(
        "//! Doc.\n\n#![forbid(unsafe_code)]\n#![deny(clippy::arithmetic_side_effects)]\n"
    ));
    assert!(denies_arithmetic(
        "#![deny(missing_docs, clippy::arithmetic_side_effects)]\n"
    ));
    assert!(
        denies_arithmetic("#![forbid(clippy::arithmetic_side_effects)]\n"),
        "forbidding it is stricter"
    );
    for text in [
        "//! #![deny(clippy::arithmetic_side_effects)]\n",
        "#![warn(clippy::arithmetic_side_effects)]\n",
        "#![deny(arithmetic_side_effects)]\n",
        "#![deny(clippy::arithmetic)]\n",
        "#![deny(clippy::integer_arithmetic, unsafe_code)]\n",
        "#![deny = \"clippy::arithmetic_side_effects\"]\n",
        "#[deny(clippy::arithmetic_side_effects)]\nfn a() {}\n",
        "#![deny(clippy::arithmetic_side_effects\n",
    ] {
        assert!(!denies_arithmetic(text), "{text}");
    }
}

/// A directory of this test's own, removed when the test ends however it
/// ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!(
            "lunarlight-arch-shape-{}-{name}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).expect("the directory is made");
        Self(root)
    }

    fn write(&self, path: &str, contents: &str) -> PathBuf {
        let path = self.0.join(path);
        std::fs::create_dir_all(path.parent().expect("a file is in a directory"))
            .expect("the directory is made");
        std::fs::write(&path, contents).expect("the file is written");
        path
    }

    /// A package of the workspace in `crates/<name>`.
    fn package(&self, name: &str) -> Package {
        let directory = self.0.join("crates").join(name);
        Package {
            name: name.to_owned(),
            library: Some(directory.join("src/lib.rs")),
            roots: vec![directory.join("src/lib.rs")],
            directory,
            ..Package::default()
        }
    }

    fn workspace(&self, packages: Vec<Package>) -> Workspace {
        Workspace {
            root: self.0.clone(),
            packages,
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // A directory that is left behind is the system's to clear.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const ROWS: &[Row<u8>] = &[
    Row::new("core", 0, Role::Core),
    Row::new("kept", 0, Role::Core),
    Row::new("adapter", 1, Role::Adapter { of: "core" }),
    Row::new("host", 1, Role::Host),
];

const TABLE: Table<u8> = Table {
    rows: ROWS,
    workspaces: &[],
    file: "table.rs",
    prefix: "",
    runtimes: &[],
    allows: &[],
    refused: &[],
    dev_only: &[],
    optional_only: &[],
    unpublished: false,
};

fn said(found: Result<Vec<Finding>, ReadError>) -> Vec<String> {
    found
        .expect("every file is read")
        .iter()
        .map(ToString::to_string)
        .collect()
}

#[test]
fn a_core_crate_s_root_that_does_not_deny_arithmetic_is_named() {
    let scratch = Scratch::new("arithmetic");
    let plain = "//! A crate.\n\n#![forbid(unsafe_code)]\n";
    for name in ["core", "adapter", "host", "unplaced"] {
        scratch.write(&format!("crates/{name}/src/lib.rs"), plain);
    }
    scratch.write(
        "crates/kept/src/lib.rs",
        "#![deny(clippy::arithmetic_side_effects)]\n",
    );
    let mut binary = scratch.package("core");
    binary.library = None;
    let packages = ["core", "kept", "adapter", "host", "unplaced"]
        .into_iter()
        .map(|name| scratch.package(name))
        .chain([binary])
        .collect();
    let found = findings(&TABLE, &scratch.workspace(packages));
    assert_eq!(
        said(found),
        [
            "crates/core/src/lib.rs:1: is a core crate's root without `#![deny(clippy::arithmetic_side_effects)]`; an overflow panics in a debug build and wraps in a release one, so deny it and check or saturate each sum"
        ],
        "only a core crate's library is asked"
    );
    let found = findings(&TABLE, &scratch.workspace(vec![scratch.package("core")]))
        .expect("the root is read");
    assert_eq!(
        found.first().map(|finding| finding.rule),
        Some(Rule::Arithmetic)
    );
}

#[test]
fn a_root_that_cannot_be_read_is_an_error() {
    let nowhere = Path::new("/no-such-directory");
    let package = Package {
        name: "core".to_owned(),
        library: Some(nowhere.join("src/lib.rs")),
        ..Package::default()
    };
    let workspace = Workspace {
        root: nowhere.to_path_buf(),
        packages: vec![package],
    };
    assert!(findings(&TABLE, &workspace).is_err());
}
