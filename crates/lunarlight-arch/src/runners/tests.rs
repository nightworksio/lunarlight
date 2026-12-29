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
struct Scratch(lunarlight_testkit::Scratch);

impl Scratch {
    fn new(name: &str) -> Self {
        Self(
            lunarlight_testkit::Scratch::new(&format!("lunarlight-arch-runners-{name}"))
                .expect("the directory is made"),
        )
    }

    fn write(&self, path: &str, contents: &[u8]) {
        self.0.write(path, contents).expect("the file is written");
    }

    fn check(&self) -> Result<Vec<String>, String> {
        self.allowing(&[])
    }

    /// [`check`] of this directory, where the crate alone may answer the
    /// vectors of `crate_only`.
    fn allowing(&self, crate_only: &[&str]) -> Result<Vec<String>, String> {
        self.letting(crate_only, &[])
    }

    /// [`check`] of this directory, where the crate alone may answer the
    /// vectors of `crate_only`, and a carrier pass over those `passed_over`
    /// names for it.
    fn letting(
        &self,
        crate_only: &[&str],
        passed_over: &[(&str, &str)],
    ) -> Result<Vec<String>, String> {
        check_by(crate::table::TABLE.prefix, crate_only, passed_over, &self.0)
            .map_err(|error| error.to_string())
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
        check_by(
            table.prefix,
            table.crate_only,
            table.passed_over,
            &scratch.0
        )
        .expect("the directories are read")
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

#[test]
fn only_a_directory_the_table_names_for_a_carrier_may_be_passed_over_by_it() {
    let scratch = Scratch::new("passed-over");
    scratch.write("vectors/redact/text/a.json", b"{}");
    scratch.write("vectors/redact/apart/b.json", b"{}");
    scratch.write(
        "crates/lunarlight-redact/tests/vectors.rs",
        RUNNER.as_bytes(),
    );
    assert_eq!(
        scratch.letting(&[], &[("redact/apart", "PHP")]),
        Ok(vec![
            "the table's `passed_over` names vectors/redact/apart for PHP, which holds no PASSED-OVER-BY-PHP.md; take it out of the list, or say there why PHP passes over it".to_owned(),
        ])
    );
    scratch.write(
        "vectors/redact/apart/PASSED-OVER-BY-PHP.md",
        b"# Not PHP's\n",
    );
    assert_eq!(
        scratch.letting(&[], &[("redact/apart", "PHP")]),
        Ok(Vec::new())
    );
    assert_eq!(
        scratch.letting(&[], &[]),
        Ok(vec![
            "vectors/redact/apart/PASSED-OVER-BY-PHP.md has PHP pass over vectors/redact/apart, which the table does not let it; answer its vectors there, or name it in the table's `passed_over` where PHP carries no form of what they ask".to_owned(),
        ])
    );
    // Let for one carrier, a directory is not let for another, nor is it
    // the crate's alone.
    assert_eq!(
        scratch.letting(&["redact/apart"], &[("redact/apart", "TS")]),
        Ok(vec![
            "vectors/redact/apart/PASSED-OVER-BY-PHP.md has PHP pass over vectors/redact/apart, which the table does not let it; answer its vectors there, or name it in the table's `passed_over` where PHP carries no form of what they ask".to_owned(),
            "the table's `crate_only` names vectors/redact/apart, which holds no CRATE-ONLY.md; take it out of the list, or say there why the crate alone answers it".to_owned(),
            "the table's `passed_over` names vectors/redact/apart for TS, which holds no PASSED-OVER-BY-TS.md; take it out of the list, or say there why TS passes over it".to_owned(),
        ])
    );
}

#[test]
fn a_marker_names_a_carrier_a_reader_is() {
    let scratch = Scratch::new("carrier");
    scratch.write("vectors/redact/apart/b.json", b"{}");
    scratch.write(
        "crates/lunarlight-redact/tests/vectors.rs",
        RUNNER.as_bytes(),
    );
    scratch.write("vectors/redact/apart/PASSED-OVER-BY-COBOL.md", b"# No\n");
    assert_eq!(
        scratch.letting(&[], &[("redact/apart", "COBOL")]),
        Ok(vec![
            "vectors/redact/apart/PASSED-OVER-BY-COBOL.md names COBOL, which is no carrier; a carrier is one of BRIDGE, PHP, TS".to_owned(),
        ])
    );
    // A file that only starts like a marker is none.
    scratch.write("vectors/redact/apart/PASSED-OVER-BY-PHP.txt", b"no\n");
    assert_eq!(marker("PASSED-OVER-BY-PHP.txt"), None);
    assert_eq!(
        marker("PASSED-OVER-BY-PHP.md"),
        Some(Marker::By("PHP".to_owned()))
    );
    assert_eq!(marker("CRATE-ONLY.md"), Some(Marker::CrateOnly));
    assert_eq!(marker("README.md"), None);
}
