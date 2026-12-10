use std::path::PathBuf;

use super::*;

const RUNNER: &str = "\
use lunarlight_testkit::vectors::Vector;

fn every() {
    let directory = concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/../../vectors/redact\");
    lunarlight_testkit::vectors::answer_vectors(directory, \"redact\", |v: Vector| (v.expect, v.input)).unwrap();
}
";

#[test]
fn a_runner_reads_its_own_directory_through_the_testkit() {
    assert!(reads(RUNNER, "redact"));
    assert!(!reads(RUNNER, "webhook"), "another component's directory");
    assert!(
        !reads(
            "fn inputs() { lunarlight_testkit::vectors::files(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/../../vectors/redact\")); }\n",
            "redact"
        ),
        "every file read, and no vector held to the format"
    );
    assert!(
        !reads(
            "fn texts() { lunarlight_testkit::vectors::read(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/../../vectors/redact\")); }\n",
            "redact"
        ),
        "every text read, and no vector held to the format"
    );
    assert!(
        reads(
            "use lunarlight_testkit::vectors::{Vector, without_seams};\n\
             fn every() { lunarlight_testkit::vectors::answer_vectors_with(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/../../vectors/redact\"), \"redact\", |_, text| Some(without_seams(&text)), |v: Vector| (v.expect, v.input)); }\n",
            "redact"
        ),
        "every vector, its text prepared and read as testkit's one vector"
    );
    assert!(
        !reads(
            "use lunarlight_testkit::vectors::answer_every;\n\
             const D: &str = \"/../../vectors/redact\";\n",
            "redact"
        ),
        "another function of the module reads nothing"
    );
    assert!(
        !reads(
            "use include_dir::{Dir, include_dir};\n\
             static VECTORS: Dir = include_dir!(\"$CARGO_MANIFEST_DIR/../../vectors/redact\");\n",
            "redact"
        ),
        "a directory built in is passed over when a vector is added"
    );
    assert!(!reads(
        "const FILES: [&str; 1] = [include_str!(\"../../../vectors/redact/a.json\")];",
        "redact"
    ));
    assert!(
        !reads(
            "const DIRECTORY: &str = \"/../../vectors/redact\";\nfn read() {}\n",
            "redact"
        ),
        "the directory is named and not read through the testkit"
    );
    assert!(
        !reads(
            "// lunarlight_testkit::vectors::answer_vectors(\"/../../vectors/redact\")\n",
            "redact"
        ),
        "a comment reads nothing"
    );
    assert!(
        !reads("fn a( {", "redact"),
        "what is not Rust reads nothing"
    );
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
        self.allowing(&[])
    }

    /// [`check`] of this directory, where the crate alone may answer the
    /// vectors of `crate_only`.
    fn allowing(&self, crate_only: &[&str]) -> Result<Vec<String>, String> {
        check_by(crate::table::TABLE.prefix, crate_only, &self.0).map_err(|error| error.to_string())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // A directory that is left behind is the system's to clear.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_runner_that_defines_a_vector_of_its_own_is_known() {
    assert!(!defines_vector(RUNNER), "testkit's, named");
    for kind in [
        "struct Vector {}",
        "struct Vector<I>(I);",
        "enum Vector {}",
        "union Vector { a: u8 }",
        "type Vector = Value;",
    ] {
        assert!(
            defines_vector(&format!("mod runner {{ {kind} }}")),
            "{kind}"
        );
    }
    assert!(!defines_vector("struct Vectors {}"), "another name");
    assert!(
        !defines_vector("// struct Vector {}"),
        "a comment defines nothing"
    );
    assert!(
        !defines_vector("struct Vector {"),
        "what is not Rust defines nothing"
    );
}

#[test]
fn a_runner_that_defines_a_vector_of_its_own_is_named() {
    let scratch = Scratch::new("own");
    scratch.write("vectors/redact/text/a.json", b"{}");
    scratch.write(
        "crates/lunarlight-redact/tests/vectors.rs",
        format!("{RUNNER}\n#[derive(Deserialize)]\nstruct Vector {{ input: Value }}\n").as_bytes(),
    );
    assert_eq!(
        scratch.check(),
        Ok(vec![
            "crates/lunarlight-redact/tests/vectors.rs defines a `Vector` of its own; read each vector as `lunarlight_testkit::vectors::Vector<Input, Expect>`, with the runner's own types for what it holds, so every runner reads the one format alike".to_owned(),
        ])
    );
}

#[test]
fn a_component_whose_runner_reads_its_vectors_breaks_nothing() {
    let scratch = Scratch::new("kept");
    scratch.write("vectors/README.md", b"Not a component.\n");
    scratch.write("vectors/redact/README.md", b"What a vector holds.\n");
    scratch.write("vectors/redact/text/a.json", b"{}");
    scratch.write(
        "crates/lunarlight-redact/tests/vectors.rs",
        RUNNER.as_bytes(),
    );
    // No vector, so no runner is asked for.
    scratch.write("vectors/webhook/README.md", b"To come.\n");
    scratch.write("vectors/statement/camt/export.xml", b"<Document/>");
    assert_eq!(scratch.check(), Ok(Vec::new()));
}

#[test]
fn a_runner_that_lists_its_files_is_named() {
    let scratch = Scratch::new("listed");
    scratch.write("vectors/redact/deep/er/a.json", b"{}");
    scratch.write(
        "crates/lunarlight-redact/tests/vectors.rs",
        b"const A: &str = include_str!(\"../../../vectors/redact/deep/er/a.json\");\n",
    );
    assert_eq!(
        scratch.check(),
        Ok(vec![
            "crates/lunarlight-redact/tests/vectors.rs does not read vectors/redact when it runs; answer every vector with `lunarlight_testkit::vectors::answer_vectors(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/../../vectors/redact\"), \"redact\", …)`, so none is passed over for not being listed or built".to_owned(),
        ])
    );
}

#[test]
fn a_component_with_vectors_and_no_runner_is_named() {
    let scratch = Scratch::new("none");
    scratch.write("vectors/webhook/stripe/a.json", b"{}");
    scratch.write(
        "crates/lunarlight-webhook/tests/other.rs",
        RUNNER.as_bytes(),
    );
    let found = scratch.check().expect("the directories are read");
    assert_eq!(found.len(), 1, "no runner where one is looked for");
    assert!(found[0].starts_with("crates/lunarlight-webhook/tests/vectors.rs "));
    // The table is read for its prefix and the directories it lets the
    // crate alone answer, which this tree holds none of.
    let table = &crate::table::TABLE;
    let through_table = check(table, &scratch.0).expect("the directories are read");
    assert_eq!(
        through_table,
        check_by(table.prefix, table.crate_only, &scratch.0).expect("the directories are read")
    );
    assert!(through_table.contains(&found[0]), "{through_table:?}");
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

#[test]
fn only_a_directory_the_table_names_may_be_answered_by_the_crate_alone() {
    let scratch = Scratch::new("crate-only");
    scratch.write("vectors/redact/text/a.json", b"{}");
    scratch.write("vectors/redact/alone/b.json", b"{}");
    scratch.write(
        "crates/lunarlight-redact/tests/vectors.rs",
        RUNNER.as_bytes(),
    );
    assert_eq!(
        scratch.allowing(&[]),
        Ok(Vec::new()),
        "no marker, none asked for"
    );
    assert_eq!(
        scratch.allowing(&["redact/alone"]),
        Ok(vec![
            "the table's `crate_only` names vectors/redact/alone, which holds no CRATE-ONLY.md; take it out of the list, or say there why the crate alone answers it".to_owned(),
        ])
    );
    scratch.write(
        "vectors/redact/alone/CRATE-ONLY.md",
        b"# The crate's alone\n",
    );
    assert_eq!(scratch.allowing(&["redact/alone"]), Ok(Vec::new()));
    assert_eq!(
        scratch.allowing(&[]),
        Ok(vec![
            "vectors/redact/alone/CRATE-ONLY.md has every binding and twin pass over vectors/redact/alone, which the table does not let the crate alone answer; answer its vectors in every language, or name it in the table's `crate_only` where no twin carries what they ask".to_owned(),
        ])
    );
    scratch.write("vectors/CRATE-ONLY.md", b"# Everything\n");
    let found = scratch
        .allowing(&["redact/alone"])
        .expect("the directories are read");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0]
            .starts_with("vectors/CRATE-ONLY.md has every binding and twin pass over vectors, "),
        "{found:?}"
    );
}
