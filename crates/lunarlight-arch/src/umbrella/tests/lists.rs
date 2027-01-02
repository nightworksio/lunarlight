//! The lists of an umbrella, written from the table into its manifest and
//! its library.

use super::*;

/// What `lunarlight-arch umbrella --write` writes below its line in the
/// manifest of the umbrella `x`.
const MANIFEST_BELOW: &str = r#"
[features]
default = [
  "base",
  "values",
  "b-host",
  "b-extra",
]
base = ["a"]
values = ["b"]
problem = [
  "x-b?/problem",
  "x-b-host?/problem",
]
a = ["dep:x-a"]
b = ["dep:x-b"]
b-extra = [
  "b",
  "x-b?/extra",
]
b-host = ["dep:x-b-host"]

[dependencies]
x-a = { workspace = true, optional = true, default-features = false }
x-b = { workspace = true, optional = true }

# The components that reach a runtime or a C library no wasm32 target has,
# named off wasm32 alone, so the default builds on every target.
[target.'cfg(not(target_family = "wasm"))'.dependencies]
x-b-host = { workspace = true, optional = true }
"#;

/// What it writes below its line in the library of the umbrella `x`.
const LIBRARY_BELOW: &str = r#"
#[cfg(feature = "a")]
pub use x_a as a;

#[cfg(feature = "b")]
pub use x_b as b;

#[cfg(all(feature = "b-host", not(target_family = "wasm")))]
pub use x_b_host as b_host;
"#;

/// What the manifest of the umbrella `x` keeps of its own.
const PACKAGE: &str = "[package]\nname = \"x\"\n\n# Its features.\n";

/// What its library keeps of its own.
const DOC: &str = "//! Everything.\n#![forbid(unsafe_code)]\n\n";

/// The workspace of the umbrella `x` at `scratch`, its manifest `manifest`
/// and its library `library` there.
fn written_at(scratch: &Scratch, manifest: &str, library: &str) -> Workspace {
    let mut carrier = umbrella(Some(scratch.library(library)));
    carrier.directory = scratch.0.join("x");
    scratch
        .0
        .write("x/Cargo.toml", manifest)
        .expect("the manifest is written");
    Workspace {
        root: scratch.0.to_path_buf(),
        ..workspace(carrier, binding())
    }
}

fn as_written(own: &str, mark: &str, below: &str) -> String {
    format!("{own}{mark}\n{below}")
}

#[test]
fn the_umbrella_s_lists_are_written_from_the_table_below_what_it_keeps() {
    let scratch = Scratch::new("written");
    let manifest = as_written(PACKAGE, written::MANIFEST, MANIFEST_BELOW);
    let library = as_written(DOC, written::LIBRARY, LIBRARY_BELOW);
    let tree = written_at(&scratch, &manifest, &library);
    assert_eq!(
        written::stale(&TABLE, &tree, &CARRIERS).expect("the files are read"),
        Vec::new(),
        "the binding, which is not whole, has no file written either"
    );
    assert!(written::check(&TABLE, &tree, &CARRIERS).is_ok());
    assert_eq!(
        written::findings(&TABLE, &tree, &CARRIERS).expect("the files are read"),
        [] as [String; 0]
    );

    // A list edited by hand, and a library without the line, which keeps
    // all it has and is written below it.
    let edited = manifest.replace("b-extra = [", "b-extra = [\n  \"a\",");
    let tree = written_at(&scratch, &edited, DOC);
    let files = ["x/Cargo.toml", "x/src/lib.rs"];
    assert_eq!(
        written::findings(&TABLE, &tree, &CARRIERS).expect("the files are read"),
        files.map(|file| format!(
            "{file} is not what the table and the components' manifests write; write it again with `cargo run -p lunarlight-arch -- umbrella --write`"
        ))
    );
    assert_eq!(
        written::check(&TABLE, &tree, &CARRIERS).map_err(|error| error.to_string()),
        Err(
            "not what `lunarlight-arch umbrella --write` writes: x/Cargo.toml, x/src/lib.rs"
                .to_owned()
        )
    );
    assert_eq!(
        written::write(&TABLE, &tree, &CARRIERS).map_err(|error| error.to_string()),
        Ok(files.map(str::to_owned).to_vec())
    );
    let read = |file: &str| std::fs::read_to_string(scratch.0.join(file)).expect("it is read");
    assert_eq!(read("x/Cargo.toml"), manifest);
    assert_eq!(read("x/src/lib.rs"), library);
    assert_eq!(
        written::write(&TABLE, &tree, &CARRIERS).map_err(|error| error.to_string()),
        Ok(Vec::new())
    );
}

#[test]
fn an_umbrella_without_a_library_has_its_manifest_written_alone() {
    let scratch = Scratch::new("manifest-alone");
    let mut tree = written_at(
        &scratch,
        &as_written(PACKAGE, written::MANIFEST, MANIFEST_BELOW),
        DOC,
    );
    for package in &mut tree.packages {
        if package.name == "x" {
            package.library = None;
        }
    }
    assert_eq!(
        written::stale(&TABLE, &tree, &CARRIERS).expect("the manifest is read"),
        Vec::new()
    );
    let unplaced = Carriers {
        crates: &[Carrier {
            name: "x-gone",
            whole: true,
        }],
        ..CARRIERS
    };
    assert_eq!(
        written::stale(&TABLE, &tree, &unplaced).expect("nothing is read"),
        Vec::new(),
        "a carrier that is no placed crate is named by the rule, and has nothing written"
    );
}

#[test]
fn a_file_of_the_umbrella_that_cannot_be_read_or_written_is_named() {
    let scratch = Scratch::new("unwritten");
    let manifest = as_written(PACKAGE, written::MANIFEST, MANIFEST_BELOW);
    let mut tree = written_at(&scratch, &manifest, DOC);
    let path = scratch.0.join("x/src/lib.rs");
    let mut permissions = std::fs::metadata(&path)
        .expect("the file is there")
        .permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(&path, permissions).expect("the file is made read-only");
    let error = written::write(&TABLE, &tree, &CARRIERS).expect_err("it cannot be written");
    assert!(
        error
            .to_string()
            .starts_with(&format!("{} could not be written: ", path.display()))
    );
    assert!(matches!(error, written::Error::Write { .. }));

    for package in &mut tree.packages {
        if package.name == "x" {
            package.directory = scratch.0.join("nowhere");
        }
    }
    let read = format!(
        "{} could not be read: ",
        scratch.0.join("nowhere/Cargo.toml").display()
    );
    assert!(matches!(
        written::stale(&TABLE, &tree, &CARRIERS),
        Err(ReadError::Io { .. })
    ));
    assert!(matches!(
        written::check(&TABLE, &tree, &CARRIERS),
        Err(written::Error::Read(_))
    ));
    let error = written::write(&TABLE, &tree, &CARRIERS).expect_err("it is not there");
    assert!(error.to_string().starts_with(&read));
    assert!(matches!(
        written::findings(&TABLE, &tree, &CARRIERS),
        Err(ReadError::Io { .. })
    ));
}

#[test]
fn what_was_written_is_said_a_file_to_a_line_or_that_none_was() {
    assert_eq!(
        written::said(&["x/Cargo.toml".to_owned(), "x/src/lib.rs".to_owned()]),
        "x/Cargo.toml\nx/src/lib.rs\n"
    );
    assert_eq!(
        written::said(&[]),
        "nothing to write: every whole carrier's manifest and library are as written\n"
    );
}

/// [`ROWS`] with the adapter of `x-b` before it, so the table's order is
/// not the order of the short names.
const SHUFFLED_ROWS: &[Row<u8>] = &[
    Row::new("x-a", 0, Role::Core),
    Row::new("x-b-host", 1, Role::Adapter { of: "x-b" }),
    Row::new("x-b", 1, Role::Core),
    Row::new("x-fake", 1, Role::Core),
    Row::new("x-far", 1, Role::Core),
    Row::new("x", 2, Role::Host),
    Row::new("x-peer", 2, Role::Core),
    Row::new("x-bind", 3, Role::Host),
    Row::new("x-over", 3, Role::Host),
    Row::new("x-tool", 4, Role::Tooling),
];

#[test]
fn the_lists_are_written_by_short_name_and_a_component_reaches_not_itself() {
    let scratch = Scratch::new("shuffled");
    let manifest = as_written(PACKAGE, written::MANIFEST, MANIFEST_BELOW);
    let library = as_written(DOC, written::LIBRARY, LIBRARY_BELOW);
    let shuffled = Table {
        rows: SHUFFLED_ROWS,
        ..TABLE
    };
    let tree = written_at(&scratch, &manifest, &library);
    assert_eq!(
        written::stale(&shuffled, &tree, &CARRIERS).expect("the files are read"),
        Vec::new()
    );

    // `b` is a feature that reaches across, and the component of that name
    // declares it: its feature turns on its crate and no feature of it.
    let carriers = Carriers {
        across: &["problem", "b"],
        ..CARRIERS
    };
    let mut tree = written_at(&scratch, PACKAGE, DOC);
    for package in &mut tree.packages {
        if package.name == "x-b" {
            package.features.insert("b".to_owned(), Vec::new());
        }
    }
    let stale = written::stale(&shuffled, &tree, &carriers).expect("the files are read");
    let written = stale
        .first()
        .map(|(_, text)| text.as_str())
        .unwrap_or_default();
    assert!(written.contains("\nb = [\"dep:x-b\"]\n"), "{written}");
}
