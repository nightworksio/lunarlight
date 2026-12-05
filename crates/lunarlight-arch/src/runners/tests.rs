use std::path::PathBuf;

use super::*;

const RUNNER: &str = "\
use include_dir::{Dir, include_dir};

static VECTORS: Dir = include_dir!(\"$CARGO_MANIFEST_DIR/../../vectors/redact\");
";

const SCRIPT: &str = "\
//! Why.

fn main() {
    println!(\"cargo::rerun-if-changed=../../vectors/redact\");
}
";

#[test]
fn a_runner_embeds_its_own_directory_with_include_dir() {
    assert!(embeds(RUNNER, "redact"));
    assert!(!embeds(RUNNER, "webhook"), "another component's directory");
    assert!(!embeds(
        "const FILES: [&str; 1] = [include_str!(\"../../../vectors/redact/a.json\")];",
        "redact"
    ));
    assert!(
        !embeds(
            "const DIRECTORY: &str = \"$CARGO_MANIFEST_DIR/../../vectors/redact\";",
            "redact"
        ),
        "the directory is named and not built in"
    );
    assert!(
        !embeds(
            "// include_dir!(\"$CARGO_MANIFEST_DIR/../../vectors/redact\")\n",
            "redact"
        ),
        "a comment builds nothing in"
    );
    assert!(
        !embeds("fn a( {", "redact"),
        "what is not Rust embeds nothing"
    );
}

#[test]
fn a_build_script_watches_its_own_directory() {
    assert!(watches(SCRIPT, "redact"));
    assert!(!watches(SCRIPT, "webhook"));
    assert!(!watches("fn main() {}\n", "redact"));
    assert!(!watches(
        "// println!(\"cargo::rerun-if-changed=../../vectors/redact\");\nfn main() {}\n",
        "redact"
    ));
    assert!(!watches("fn main( {", "redact"));
}

/// A directory of this test's own, removed when the test ends however it
/// ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!(
            "lunarlight-arch-runners-{}-{name}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).expect("the directory is made");
        Self(root)
    }

    fn write(&self, path: &str, contents: &[u8]) {
        let path = self.0.join(path);
        std::fs::create_dir_all(path.parent().expect("a file is in a directory"))
            .expect("the directory is made");
        std::fs::write(path, contents).expect("the file is written");
    }

    fn check(&self) -> Result<Vec<String>, String> {
        check(&crate::table::TABLE, &self.0).map_err(|error| error.to_string())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // A directory that is left behind is the system's to clear.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_component_with_vectors_and_both_files_breaks_nothing() {
    let scratch = Scratch::new("kept");
    scratch.write("vectors/README.md", b"Not a component.\n");
    scratch.write("vectors/redact/README.md", b"What a vector holds.\n");
    scratch.write("vectors/redact/text/a.json", b"{}");
    scratch.write(
        "crates/lunarlight-redact/tests/vectors.rs",
        RUNNER.as_bytes(),
    );
    scratch.write("crates/lunarlight-redact/build.rs", SCRIPT.as_bytes());
    // No vector, so no runner is asked for.
    scratch.write("vectors/webhook/README.md", b"To come.\n");
    scratch.write("vectors/statement/camt/export.xml", b"<Document/>");
    assert_eq!(scratch.check(), Ok(Vec::new()));
}

#[test]
fn a_runner_that_lists_its_files_and_a_missing_build_script_are_named() {
    let scratch = Scratch::new("listed");
    scratch.write("vectors/redact/deep/er/a.json", b"{}");
    scratch.write(
        "crates/lunarlight-redact/tests/vectors.rs",
        b"const A: &str = include_str!(\"../../../vectors/redact/deep/er/a.json\");\n",
    );
    assert_eq!(
        scratch.check(),
        Ok(vec![
            "crates/lunarlight-redact/tests/vectors.rs does not build vectors/redact into itself; read every vector from `include_dir!(\"$CARGO_MANIFEST_DIR/../../vectors/redact\")`, so none is passed over for not being listed".to_owned(),
            "crates/lunarlight-redact/build.rs does not name vectors/redact to cargo; print `cargo::rerun-if-changed=../../vectors/redact`, so a vector that was just added is built into the runner".to_owned(),
        ])
    );
}

#[test]
fn a_component_with_vectors_and_no_runner_is_named() {
    let scratch = Scratch::new("none");
    scratch.write("vectors/webhook/stripe/a.json", b"{}");
    scratch.write(
        "crates/lunarlight-webhook/build.rs",
        b"fn main() {\n    println!(\"cargo::rerun-if-changed=../../vectors/redact\");\n}\n",
    );
    let found = scratch.check().expect("the directories are read");
    assert_eq!(
        found.len(),
        2,
        "no runner, and a script for another directory"
    );
    assert!(
        found
            .iter()
            .all(|sentence| sentence.starts_with("crates/lunarlight-webhook/"))
    );
}

#[test]
fn what_cannot_be_read_is_an_error_naming_it() {
    let scratch = Scratch::new("unread");
    assert_eq!(
        scratch
            .check()
            .map_err(|error| error.split(": ").next().map(str::to_owned)),
        Err(Some(format!(
            "{} could not be read",
            scratch.0.join("vectors").display()
        ))),
        "there is no vectors directory"
    );
    scratch.write("vectors/redact/a.json", b"{}");
    scratch.write("crates/lunarlight-redact/tests/vectors.rs", &[0xff, 0xfe]);
    assert_eq!(
        scratch
            .check()
            .map_err(|error| error.split(": ").next().map(str::to_owned)),
        Err(Some(format!(
            "{} could not be read",
            scratch
                .0
                .join("crates/lunarlight-redact/tests/vectors.rs")
                .display()
        ))),
        "the runner is not text"
    );
}
