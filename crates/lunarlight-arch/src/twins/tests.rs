use super::*;

const TS: Packages = Packages {
    directory: "packages/ts",
    manifest: "package.json",
    extension: "ts",
};

const GO: Packages = Packages {
    directory: "packages/go",
    manifest: "doc.go",
    extension: "go",
};

/// Where the list of components without constants is written, in these
/// trees.
const LIST: &str = "arch/table.rs";

/// A directory of this test's own, removed when the test ends however it
/// ends.
struct Scratch(lunarlight_testkit::Scratch);

impl Scratch {
    fn new(name: &str) -> Self {
        Self(
            lunarlight_testkit::Scratch::new(&format!("lunarlight-arch-twins-{name}"))
                .expect("the directory is made"),
        )
    }

    fn write(&self, path: &str, contents: &[u8]) {
        self.0.write(path, contents).expect("the file is written");
    }

    /// A crate with a library that declares `source`, and its package in
    /// TypeScript.
    fn twin(&self, component: &str, source: &str) {
        self.write(
            &format!("crates/lunarlight-{component}/src/lib.rs"),
            source.as_bytes(),
        );
        self.write(&format!("packages/ts/{component}/package.json"), b"{}");
    }

    /// [`check_by`] of this directory, with `without` as the components
    /// listed as having no constants.
    fn check(&self, without: &[&str]) -> Result<Vec<String>, String> {
        self.exempt(without, &[])
    }

    /// The same, with `repeats_none` as the packages listed as repeating no
    /// constant too.
    fn exempt(&self, without: &[&str], repeats_none: &[&str]) -> Result<Vec<String>, String> {
        let exempt = Exempt {
            without,
            repeats_none,
        };
        check_by("lunarlight-", LIST, &[TS, GO], exempt, &self.0).map_err(|error| error.to_string())
    }

    /// A test of the package in TypeScript that reads its crate's tables.
    fn reads(&self, component: &str) {
        self.write(
            &format!("packages/ts/{component}/test/tables.test.ts"),
            format!("const crate = tables('{component}');\n").as_bytes(),
        );
    }
}

#[test]
fn a_public_constant_is_found_by_its_name_in_a_module_or_in_a_type() {
    assert_eq!(
        constant("/// The most bytes read.\npub const MOST_BYTES: usize = 1024;\n"),
        Some("MOST_BYTES".to_owned())
    );
    assert_eq!(
        constant("impl Tag {\n    const A: u8 = 1;\n    pub const LEAST_1: u8 = 1;\n}\n"),
        Some("LEAST_1".to_owned()),
        "in a type, past one it keeps to itself"
    );
    assert_eq!(
        constant("pub const FIRST: u8 = 1;\npub const SECOND: u8 = 2;\n"),
        Some("FIRST".to_owned()),
        "the first of two"
    );
    assert_eq!(
        constant("mod inner { pub const X: u8 = 1; }"),
        Some("X".to_owned()),
        "a name of one letter, nested"
    );
}

#[test]
fn what_is_no_public_constant_is_passed_over() {
    for source in [
        "",
        "const MOST_BYTES: usize = 1024;",
        "pub(crate) const MOST_BYTES: usize = 1024;",
        "pub(super) const MOST_BYTES: usize = 1024;",
        "pub const fn most() -> usize { 1024 }",
        "pub static MOST_BYTES: usize = 1024;",
        "/// As `pub const MOST_BYTES: usize` says.\nfn read() {}",
        "fn said() -> &'static str { \"pub const MOST_BYTES: usize\" }",
        "// pub const MOST_BYTES: usize = 1024;",
        "pub const most: usize = 1024;",
        "pub const _: () = ();",
        "pub const MESSAGES: [(&str, &str); 1] = [];",
        "pub fn most<const N: usize>() -> usize { N }",
        "pub struct Const; pub struct MOST;",
        "pub const MOST_BYTES: usize = {",
    ] {
        assert_eq!(constant(source), None, "{source}");
    }
}

#[test]
fn a_twin_whose_crate_writes_its_tables_breaks_nothing() {
    let scratch = Scratch::new("kept");
    scratch.twin("pace", "pub const TRIES: usize = 8;\n");
    scratch.write("crates/lunarlight-pace/tables.json", b"{}\n");
    scratch.reads("pace");
    // A package no crate is named as has no crate to read.
    scratch.write("packages/ts/tools/package.json", b"{}");
    // A crate with no package in another language has no twin.
    scratch.write(
        "crates/lunarlight-store/src/lib.rs",
        b"pub const MOST: usize = 1;\n",
    );
    // A directory without the file that makes it a package is none.
    scratch.write("packages/ts/store/README.md", b"To come.\n");
    scratch.write("packages/ts/eslint.config.js", b"");
    assert_eq!(scratch.check(&[]), Ok(Vec::new()));
}

#[test]
fn a_language_whose_directory_is_not_there_has_no_package() {
    let scratch = Scratch::new("absent");
    scratch.write("crates/lunarlight-pace/src/lib.rs", b"");
    assert_eq!(scratch.check(&[]), Ok(Vec::new()));
}

#[test]
fn a_twin_whose_crate_has_no_tables_is_named() {
    let scratch = Scratch::new("missing");
    scratch.twin("pace", "pub const TRIES: usize = 8;\n");
    // A directory of that name is no file a test reads.
    scratch.write("crates/lunarlight-pace/tables.json/README.md", b"");
    scratch.twin("lines", "");
    scratch.write("crates/lunarlight-lines/tables.json", b"{}\n");
    scratch.reads("lines");
    assert_eq!(
        scratch.check(&[]),
        Ok(vec![
            "crates/lunarlight-pace/tables.json is missing, and packages/ts/pace is the crate's twin; write the constants the twin repeats into it from a unit test of the crate, with `lunarlight_testkit::tables::Tables`, for a test of the twin to read, or name `pace` in the list of arch/table.rs where the crate declares no public constant".to_owned(),
        ])
    );
}

#[test]
fn a_package_of_any_language_is_a_twin_and_a_component_is_named_once() {
    let scratch = Scratch::new("languages");
    scratch.write("crates/lunarlight-locale/src/lib.rs", b"");
    scratch.write("packages/go/locale/doc.go", b"package locale\n");
    scratch.twin("doctor", "");
    scratch.write("packages/go/doctor/doc.go", b"package doctor\n");
    // The file that makes a package of one language makes none of another.
    scratch.write("crates/lunarlight-trace/src/lib.rs", b"");
    scratch.write("packages/go/trace/package.json", b"{}");
    scratch.write("packages/ts/trace/doc.go", b"package trace\n");
    let found = scratch.check(&[]).expect("the directories are read");
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(
        found[0].starts_with(
            "crates/lunarlight-doctor/tables.json is missing, and packages/ts/doctor is the crate's twin;"
        ),
        "{found:?}"
    );
    assert!(
        found[1].starts_with(
            "crates/lunarlight-locale/tables.json is missing, and packages/go/locale is the crate's twin;"
        ),
        "{found:?}"
    );
}

/// A twin is held to read its crate's tables in each language it has a
/// package in, wherever that language keeps its tests.
#[test]
fn a_package_whose_tests_read_no_tables_is_named() {
    let scratch = Scratch::new("unheld");
    scratch.twin("pace", "");
    scratch.write("packages/go/pace/doc.go", b"package pace\n");
    scratch.write("crates/lunarlight-pace/tables.json", b"{}\n");
    let owed = |language: &str| {
        format!(
            "packages/{language}/pace has no test that reads crates/lunarlight-pace/tables.json; read the constants it repeats there, with its language's `tables`, or name `packages/{language}/pace` in the list of arch/table.rs where it repeats none"
        )
    };
    assert_eq!(scratch.check(&[]), Ok(vec![owed("ts"), owed("go")]));

    scratch.write(
        "packages/go/all_test.go",
        b"a := vectors.Tables(t, \"pace\")[\"A\"]\n",
    );
    assert_eq!(scratch.check(&[]), Ok(vec![owed("ts")]));
    for other in [
        (
            "test/a.test.ts",
            "tables('pac');\ntables(pace);\nvariables('pace');\n",
        ),
        ("test/b.js", "tables('pace');\n"),
        ("node_modules/c.ts", "tables('pace');\n"),
        ("test/d.ts", "tables('pace'"),
        // The end of another function's name.
        ("test/e.ts", "my_tables('pace');\nvegetables('pace');\n"),
    ] {
        scratch.write(&format!("packages/ts/pace/{}", other.0), other.1.as_bytes());
    }
    assert_eq!(scratch.check(&[]), Ok(vec![owed("ts")]));
    assert_eq!(scratch.exempt(&[], &["packages/ts/pace"]), Ok(Vec::new()));
    scratch.reads("pace");
    assert_eq!(scratch.check(&[]), Ok(Vec::new()));
}

#[test]
fn a_package_listed_as_repeating_nothing_is_one_and_reads_nothing() {
    let scratch = Scratch::new("repeats");
    scratch.twin("pace", "");
    scratch.write("crates/lunarlight-pace/tables.json", b"{}\n");
    scratch.reads("pace");
    assert_eq!(
        scratch.exempt(&[], &["packages/ts/pace", "packages/go/pace"]),
        Ok(vec![
            "arch/table.rs lists `packages/ts/pace` as repeating no constant of its crate, and a test reads crates/lunarlight-pace/tables.json for it; take it off the list".to_owned(),
            "arch/table.rs lists `packages/go/pace` as repeating no constant of its crate, and there is no such package of a crate; take it off the list".to_owned(),
        ])
    );
}

#[test]
fn a_listed_twin_that_declares_no_public_constant_breaks_nothing() {
    let scratch = Scratch::new("listed");
    scratch.twin(
        "clock",
        "const HEARTBEAT: u64 = 30;\npub(crate) const WAIT: u64 = 1;\npub const fn seconds() -> u64 { 1 }\n",
    );
    scratch.write(
        "crates/lunarlight-clock/README.md",
        b"pub const A: u8 = 1;\n",
    );
    assert_eq!(scratch.check(&["clock"]), Ok(Vec::new()));
}

#[test]
fn a_listed_component_with_no_twin_is_named() {
    let scratch = Scratch::new("untwinned");
    scratch.write("crates/lunarlight-store/src/lib.rs", b"");
    scratch.write("packages/ts/tools/package.json", b"{}");
    assert_eq!(
        scratch.check(&["store", "tools"]),
        Ok(vec![
            "arch/table.rs lists `store` as a twin with no constants, and crates/lunarlight-store has no package in another language; take it off the list".to_owned(),
            "arch/table.rs lists `tools` as a twin with no constants, and crates/lunarlight-tools has no package in another language; take it off the list".to_owned(),
        ])
    );
}

#[test]
fn a_listed_twin_whose_crate_has_its_tables_is_named() {
    let scratch = Scratch::new("written");
    scratch.twin("clock", "pub const WAIT: u64 = 1;\n");
    scratch.write("crates/lunarlight-clock/tables.json", b"{}\n");
    scratch.reads("clock");
    assert_eq!(
        scratch.check(&["clock"]),
        Ok(vec![
            "arch/table.rs lists `clock` as having no constants, and crates/lunarlight-clock/tables.json holds them; take it off the list".to_owned(),
        ])
    );
}

#[test]
fn a_listed_twin_that_declares_a_public_constant_is_named() {
    let scratch = Scratch::new("declared");
    scratch.twin("clock", "mod timer;\n");
    scratch.write(
        "crates/lunarlight-clock/src/timer/beat.rs",
        b"pub const HEARTBEAT: u64 = 30;\npub const OTHER: u64 = 1;\n",
    );
    // What is not Rust source declares nothing.
    scratch.write(
        "crates/lunarlight-clock/src/notes.md",
        b"pub const NOTE: u8 = 1;\n",
    );
    // Only what the crate ships is read, and not its tests' directory.
    scratch.write(
        "crates/lunarlight-clock/tests/all.rs",
        b"pub const ASKED: u8 = 1;\n",
    );
    assert_eq!(
        scratch.check(&["clock"]),
        Ok(vec![
            "crates/lunarlight-clock/src/timer/beat.rs declares `HEARTBEAT`, a public constant, and arch/table.rs lists `clock` as having none; write the crate's constants into crates/lunarlight-clock/tables.json and take it off the list".to_owned(),
        ])
    );
}

#[test]
fn a_source_that_cannot_be_read_is_an_error() {
    let scratch = Scratch::new("unread");
    scratch.twin("clock", "");
    scratch.write("crates/lunarlight-clock/src/lib.rs", &[0xff, 0xfe]);
    let said = scratch
        .check(&["clock"])
        .expect_err("the source is not UTF-8");
    assert!(said.contains("lib.rs could not be read"), "{said}");
    // A twin that is not listed is asked for its file alone, and its
    // sources are not read.
    assert_eq!(scratch.check(&[]).map(|found| found.len()), Ok(1));
}

#[test]
fn the_table_is_read_for_its_prefix_and_its_file() {
    let scratch = Scratch::new("table");
    scratch.twin("pace", "");
    scratch.twin("clock", "pub const WAIT: u64 = 1;\n");
    let table = &crate::table::TABLE;
    let exempt = Exempt {
        without: &["clock"],
        repeats_none: &[],
    };
    let through_table = check(table, &[TS], exempt, &scratch.0).expect("the directories are read");
    assert_eq!(
        through_table,
        check_by(table.prefix, table.file, &[TS], exempt, &scratch.0)
            .expect("the directories are read")
    );
    assert_eq!(through_table.len(), 2, "{through_table:?}");
    assert!(
        through_table[0].starts_with("crates/lunarlight-pace/tables.json is missing"),
        "{through_table:?}"
    );
    assert!(
        through_table[1].starts_with(
            "crates/lunarlight-clock/src/lib.rs declares `WAIT`, a public constant, and crates/lunarlight-arch/src/table.rs lists `clock`"
        ),
        "{through_table:?}"
    );
}
