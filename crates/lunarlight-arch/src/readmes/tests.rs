use super::*;
use crate::table::TABLE;
use crate::workspace::Package;

const CLOSING: &str = "## Lunarlight\n\nOne of [Lunarlight](../../README.md)'s independent components: take it alone,\nand it brings only the components below it. It is open source under the\n[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),\nas you choose.\n";

/// The README of a crate two directories down whose crate doc is `doc`,
/// between its title and its closing section.
fn body(doc: &str) -> String {
    let readme = from_doc("lunarlight-a", doc, "crates/a", false);
    let rest = readme
        .strip_prefix("# lunarlight-a\n\n")
        .expect("the title is the package's name");
    rest.strip_suffix(&format!("\n{CLOSING}"))
        .expect("the closing section is fixed")
        .to_owned()
}

#[test]
fn a_readme_is_the_title_the_crate_doc_and_the_closing_section() {
    let lib =
        "//! What it is.\n//!\n//! More.\n\n//! Not the crate doc.\n#![forbid(unsafe_code)]\n";
    assert_eq!(
        from_doc("lunarlight-a", lib, "crates/a", false),
        format!("# lunarlight-a\n\nWhat it is.\n\nMore.\n\n{CLOSING}")
    );
    let up = from_doc("a", "//! A.\n", "a", false);
    assert!(up.contains("[Lunarlight](../README.md)"));
    assert!(up.contains("(../LICENSE-MIT)") && up.contains("(../LICENSE-APACHE)"));
    assert!(from_doc("a", "//! A.\n", "", false).contains("[Lunarlight](README.md)"));
}

#[test]
fn a_crate_of_the_framework_closes_with_whose_it_is() {
    let readme = from_doc("moth-a", "//! What it is.\n", "crates/a", true);
    assert_eq!(
        readme,
        "# moth-a\n\nWhat it is.\n\n## Moth\n\nA crate of [Moth](../../.docs/spec/moth.md), the framework built over\n[Lunarlight](../../README.md)'s components, none of which names it. It is\nopen source under the [MIT licence](../../LICENSE-MIT) or the\n[Apache License 2.0](../../LICENSE-APACHE), as you choose.\n"
    );
    assert!(!readme.contains("independent components"));
}

#[test]
fn the_crate_doc_is_the_leading_lines_without_their_marks_and_one_space() {
    assert_eq!(
        body("//! One.\n//!  Two.\n//!Three.\n//!\n//! Four.\nfn a() {}\n//! Five.\n"),
        "One.\n Two.\nThree.\n\nFour.\n"
    );
    assert_eq!(
        body("//!\n//!\n//! One.\n//!\n//!\n"),
        "One.\n",
        "the blank lines at either end go"
    );
    assert_eq!(body("fn a() {}\n"), "\n");
}

#[test]
fn a_heading_outside_a_fence_gains_one_mark() {
    assert_eq!(
        body(
            "//! # Ports\n//! ## Errors\n//! Not # one.\n//!  # Indented.\n//! ```text\n//! # in a fence\n//! ```\n"
        ),
        "## Ports\n### Errors\nNot # one.\n # Indented.\n```text\n# in a fence\n```\n"
    );
}

#[test]
fn a_fence_of_rustdoc_s_opens_as_rust_and_loses_its_hidden_lines() {
    for word in [
        "",
        "rust",
        "ignore",
        "no_run",
        "should_panic",
        "compile_fail",
        " rust ",
    ] {
        assert_eq!(
            body(&format!(
                "//! ```{word}\n//! # use a::B;\n//! #\n//! let b = B;\n//!   # hidden();\n//! #[derive(Debug)]\n//! #not hidden\n//! ```\n"
            )),
            "```rust\nlet b = B;\n#[derive(Debug)]\n#not hidden\n```\n",
            "{word:?}"
        );
    }
    assert_eq!(
        body("//!   ```no_run\n//!   # hidden\n//!   kept\n//!   ```\n"),
        "  ```rust\n  kept\n  ```\n",
        "a fence keeps what it is indented by"
    );
}

#[test]
fn any_other_fence_is_kept_as_it_is_written() {
    for word in ["text", "toml", "rust,ignore", "php"] {
        let doc = format!("//! ```{word}\n//! # kept\n//! [`Kv`] and [put](Kv::put)\n//! ```\n");
        assert_eq!(
            body(&doc),
            format!("```{word}\n# kept\n[`Kv`] and [put](Kv::put)\n```\n")
        );
    }
    assert_eq!(
        body("//!  ``` text \n//! a\n//!  ```\n"),
        " ``` text\na\n ```\n"
    );
}

#[test]
fn a_link_into_the_documentation_keeps_its_text_alone() {
    for (doc, written) in [
        ("[`Kv`]", "`Kv`"),
        ("[`Kv`](crate::Kv)", "`Kv`"),
        (
            "[`Kv`](lunarlight_store::Kv) and [`Key`].",
            "`Kv` and `Key`.",
        ),
        ("[put](Document::put)", "put"),
        ("[a port](crate::Kv), [SPEC](SPEC.md)", "a port, SPEC"),
        ("[two\nlines](crate::Kv)", "two\nlines"),
        ("[`Kv`](\ncrate::Kv)", "`Kv`"),
    ] {
        assert_eq!(
            body(&format!("//! {}\n", doc.replace('\n', "\n//! "))),
            format!("{written}\n"),
            "{doc}"
        );
    }
}

#[test]
fn a_link_to_an_address_and_what_is_no_link_are_kept() {
    for kept in [
        "[RFC 9421](https://www.rfc-editor.org/rfc/rfc9421)",
        "[`serde`](http://serde.rs)",
        "[`Kv`][kv] and [text][ref]",
        "[`Kv`][]",
        "[plain]",
        "[]()",
        "[``](a)",
        "[`a]`](b)",
        "[`open",
        "[open",
        "[a](never closed",
        "[a`b](c)",
        "a[0] = b[1]",
        "[`a`] (spaced)".trim_end_matches(" (spaced)"),
    ] {
        let expected = if kept == "[`a`]" { "`a`" } else { kept };
        assert_eq!(
            body(&format!("//! {kept}\n")),
            format!("{expected}\n"),
            "{kept}"
        );
    }
    assert_eq!(body("//! [`a`] (b)\n"), "`a` (b)\n");
    assert_eq!(
        body("//! [`a`](https://b) [`c`]\n"),
        "[`a`](https://b) `c`\n"
    );
    assert_eq!(body("//! [x [`a`](b)](c)\n"), "[x `a`](c)\n");
}

#[test]
fn a_bracket_within_code_starts_no_link() {
    assert_eq!(
        body("//! `[`, `]`, `{`, `!` and `\\` stand for themselves\n"),
        "`[`, `]`, `{`, `!` and `\\` stand for themselves\n"
    );
    assert_eq!(body("//! `a[0]` and [`b`]\n"), "`a[0]` and `b`\n");
    assert_eq!(
        body("//! [`a`] then `[` then [`b`](c)\n"),
        "`a` then `[` then `b`\n"
    );
    // A span of two backticks ends with its closing two.
    assert_eq!(body("//! x ``a`` [`b`]\n"), "x ``a`` `b`\n");
}

#[test]
fn links_are_kept_between_fences_wherever_the_marks_are() {
    assert_eq!(
        body("//! [`a`] ```[`b`]``` [`c`]\n//! [`d`] ``` [`e`]\n"),
        "`a` ```[`b`]``` `c`\n`d` ``` `e`\n",
        "a fence that is never closed is no fence"
    );
}

/// A directory of this test's own, removed when the test ends however it
/// ends.
struct Scratch(lunarlight_testkit::Scratch);

impl Scratch {
    fn new(name: &str) -> Self {
        Self(
            lunarlight_testkit::Scratch::new(&format!("lunarlight-arch-readmes-{name}"))
                .expect("the directory is made"),
        )
    }

    fn write(&self, path: &str, contents: &str) {
        self.0.write(path, contents).expect("the file is written");
    }

    /// A crate in `crates/<directory>` with a library whose crate doc is
    /// "What it is.", and `readme` as its README when one is given.
    fn member(&self, directory: &str, name: &str, readme: Option<&str>) -> Package {
        let lib = format!("crates/{directory}/src/lib.rs");
        self.write(&lib, "//! What it is.\n");
        if let Some(readme) = readme {
            self.write(&format!("crates/{directory}/README.md"), readme);
        }
        Package {
            name: name.to_owned(),
            directory: self.0.join("crates").join(directory),
            library: Some(self.0.join(lib)),
            ..Package::default()
        }
    }

    fn findings(&self, packages: Vec<Package>) -> Vec<String> {
        let workspace = Workspace {
            root: self.0.to_path_buf(),
            packages,
        };
        findings(&TABLE, &workspace).expect("every file is read")
    }
}

#[test]
fn a_crate_s_readme_is_what_its_crate_doc_says() {
    let scratch = Scratch::new("crates");
    let written = from_doc("lunarlight-http", "//! What it is.\n", "crates/a", false);
    let kept = scratch.member("http", "lunarlight-http", Some(&written));
    assert_eq!(scratch.findings(vec![kept]), [] as [String; 0]);

    let stale = scratch.member(
        "http",
        "lunarlight-http",
        Some(&written.replace("is.", "was.")),
    );
    let named = scratch.member("json", "lunarlight-json", Some(&written));
    let missing = scratch.member("xml", "lunarlight-xml", None);
    assert_eq!(
        scratch.findings(vec![stale, named, missing]),
        [
            "crates/http/README.md is not what the crate doc of crates/http/src/lib.rs says; write it again with `cargo run -p lunarlight-arch -- readme crates/http`",
            "crates/json/README.md is not what the crate doc of crates/json/src/lib.rs says; write it again with `cargo run -p lunarlight-arch -- readme crates/json`",
            "crates/xml/README.md is missing; every crate with a library has a README",
        ]
    );
}

#[test]
fn a_readme_written_by_hand_is_only_asked_to_be_there_and_a_program_for_none() {
    let scratch = Scratch::new("by-hand");
    let by_hand = scratch.member("arch", "lunarlight-arch", Some("# Anything\n"));
    let mut program = scratch.member("fuzz", "lunarlight-fuzz", None);
    program.library = None;
    assert_eq!(scratch.findings(vec![by_hand, program]), [] as [String; 0]);
    let gone = scratch.member("php", "lunarlight-php", None);
    assert_eq!(
        scratch.findings(vec![gone]),
        ["crates/php/README.md is missing; every crate with a library has a README"]
    );
}

#[test]
fn a_file_that_cannot_be_read_is_an_error_naming_it() {
    let scratch = Scratch::new("unread");
    let mut package = scratch.member("http", "lunarlight-http", Some(""));
    package.library = Some(scratch.0.join("crates/http/src/gone.rs"));
    let workspace = Workspace {
        root: scratch.0.to_path_buf(),
        packages: vec![package],
    };
    let error = findings(&TABLE, &workspace).expect_err("there is no source to read");
    assert!(error.to_string().contains("gone.rs could not be read: "));
}

#[test]
fn a_package_that_is_installed_has_a_readme() {
    let scratch = Scratch::new("packages");
    assert_eq!(
        packages(&scratch.0).expect("there is nothing to read"),
        [] as [String; 0]
    );
    for (path, text) in [
        ("packages/php/lunarlight/composer.json", "not json"),
        (
            "packages/php/bare/composer.json",
            r#"{ "type": "library" }"#,
        ),
        ("packages/ts/kept/package.json", r#"{ "name": "a" }"#),
        ("packages/ts/kept/README.md", "# Kept\n"),
        ("packages/ts/bare/package.json", r#"{ "private": false }"#),
        ("packages/ts/named/package.json", r#"{ "name": "a" }"#),
        ("packages/ts/private/package.json", r#"{ "private": true }"#),
        ("packages/ts/odd/package.json", r#"{ "private": "true" }"#),
        ("packages/ts/broken/package.json", "not json"),
        ("packages/ts/empty/notes.txt", ""),
        ("packages/ts/composer.json", r#"{ "type": "library" }"#),
        ("packages/go/bare/package.json", "{}"),
    ] {
        scratch.write(path, text);
    }
    assert_eq!(
        packages(&scratch.0).expect("every file is read"),
        [
            "packages/php/lunarlight/README.md is missing; every package that is installed has a README",
            "packages/ts/bare/README.md is missing; every package that is installed has a README",
            "packages/ts/named/README.md is missing; every package that is installed has a README",
            "packages/ts/odd/README.md is missing; every package that is installed has a README",
        ]
    );
    scratch.write("packages/php/lunarlight/README.md", "# Stubs\n");
    assert_eq!(packages(&scratch.0).expect("every file is read").len(), 3);
    std::fs::write(
        scratch.0.join("packages/ts/bare/package.json"),
        [0xff, 0xfe],
    )
    .expect("the file is written");
    let error = packages(&scratch.0).expect_err("the file is not UTF-8");
    assert!(
        error
            .to_string()
            .contains("package.json could not be read: ")
    );
}

/// A crate of Moth is read with Moth's closing section, which the
/// component's is not.
#[test]
fn a_crate_of_moth_s_readme_closes_with_moth() {
    let scratch = Scratch::new("moth");
    let moth = from_doc("lunarlight-moth", "//! What it is.\n", "crates/a", true);
    let kept = scratch.member("lunarlight-moth", "lunarlight-moth", Some(&moth));
    assert_eq!(scratch.findings(vec![kept]), [] as [String; 0]);

    let component = from_doc("lunarlight-moth", "//! What it is.\n", "crates/a", false);
    let closed = scratch.member("lunarlight-moth", "lunarlight-moth", Some(&component));
    assert_eq!(scratch.findings(vec![closed]).len(), 1);
}
