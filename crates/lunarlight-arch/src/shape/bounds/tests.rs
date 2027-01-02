use super::*;
use crate::shape::findings as shape_findings;
use crate::shape::tests::{Scratch, TABLE, read};

fn found(text: &str) -> Vec<String> {
    findings(&read("src/lib.rs", text), &["MOST_PAGE"])
        .iter()
        .map(ToString::to_string)
        .collect()
}

#[test]
fn a_fixed_bound_is_named_most() {
    for (name, named) in [
        ("MAX_BYTES", Some("MOST_BYTES")),
        ("LIMIT_DEPTH", Some("MOST_DEPTH")),
        ("BYTES_MAX", Some("MOST_BYTES")),
        ("NESTING_LIMIT", Some("MOST_NESTING")),
        ("LONGEST_LINE", Some("MOST_LINE")),
        ("DEEPEST_NESTING", Some("MOST_NESTING")),
        ("LARGEST_EXPONENT", Some("MOST_EXPONENT")),
        ("FURTHEST_STEP", Some("MOST_STEP")),
        ("LINE_MOST", Some("MOST_LINE")),
        ("BODY_CEILING", Some("MOST_BODY")),
        ("GITHUB_MOST_FILES", Some("MOST_GITHUB_FILES")),
        ("LONGEST", None),
        ("DEEPEST", None),
        ("MOST", None),
        ("CEILING", None),
        ("ALMOST", None),
        ("MAX_", None),
        ("_LIMIT", None),
        ("MAX", None),
        ("MOST_BYTES", None),
        ("MOST_MAX_AGE", None),
        ("MOST_RATE_LIMIT", None),
        ("MAXIMUM", None),
        ("LIMITS", None),
    ] {
        assert_eq!(most(name).as_deref(), named, "{name}");
    }
}

#[test]
fn a_bound_named_as_a_maximum_is_named_wherever_it_is_declared() {
    let text = "pub const MAX_BYTES: usize = 1;\n\
        pub const MOST_DEPTH: usize = 1;\n\
        const LIMIT_INNER: usize = 1;\n\
        const LIMIT_TOLD: &str = \"a limit\";\n\
        pub static NESTING_LIMIT: usize = 1;\n\
        pub struct Money;\n\
        impl Money {\n    pub const MAX_MINOR: i64 = 1;\n    pub const MOST: i64 = 1;\n    pub const fn max_minor_now() -> i64 { 1 }\n}\n\
        impl Bounded for Money {\n    const LIMIT_SIZE: usize = 1;\n}\n\
        pub trait Bounded {\n    const SIZE_LIMIT: usize;\n}\n\
        trait Inner {\n    const INNER_MAX: usize;\n}\n";
    let told = |line: usize, name: &str, most: &str| {
        format!(
            "src/lib.rs:{line}: `{name}` is a fixed bound named as a maximum or a limit; name it `{most}`, as every component names one"
        )
    };
    assert_eq!(
        found(text),
        [
            told(1, "MAX_BYTES", "MOST_BYTES"),
            told(3, "LIMIT_INNER", "MOST_INNER"),
            told(8, "MAX_MINOR", "MOST_MINOR"),
            told(16, "SIZE_LIMIT", "MOST_SIZE"),
        ]
    );
    let scratch = Scratch::new("bounds");
    scratch.write(
        "crates/core/src/lib.rs",
        "#![deny(clippy::arithmetic_side_effects)]\npub const MAX_BYTES: usize = 1;\n",
    );
    let found = shape_findings(&TABLE, &scratch.workspace(vec![scratch.package("core")]))
        .expect("every file is read");
    assert_eq!(
        found.first().map(|finding| finding.rule),
        Some(Rule::Bounds)
    );
}

#[test]
fn a_bound_that_says_nothing_of_what_it_bounds_is_named_at_the_crate_alone() {
    assert_eq!(
        found(
            "const MOST: usize = 1;\nconst LONGEST: Duration = A;\nconst MAX: &str = \"\";\nimpl Size { const MOST: usize = 1; }\n"
        ),
        [
            "src/lib.rs:1: `MOST` says no bound of its own; name what it is the most of, `MOST_<WHAT>`",
            "src/lib.rs:2: `LONGEST` says no bound of its own; name what it is the most of, `MOST_<WHAT>`",
        ]
    );
}

#[test]
fn a_default_named_after_the_method_that_sets_it_is_no_bound() {
    assert_eq!(
        found(
            "const LONGEST_LINE: usize = 1;\nimpl Stream { pub fn longest_line(self, most: usize) -> Self { self } }\n"
        ),
        Vec::<String>::new()
    );
}

#[test]
fn a_default_of_a_limits_has_its_bounds_name_alone() {
    let text = "const MOST_ITEMS: usize = 1;\n\
        const MOST_PAGE: usize = 1;\n\
        const MOST_NAME: usize = 1;\n\
        const PAGES: usize = 1;\n\
        impl EventLimits {\n    pub const fn new() -> Self { Self { items: MOST_ITEMS, page: MOST_PAGE, pages: PAGES } }\n\
        pub const fn names(self) -> usize { MOST_NAME }\n}\n\
        impl Client {\n    pub fn new() -> Self { Self { name: MOST_NAME } }\n}\n";
    assert_eq!(
        found(text),
        [
            "src/lib.rs:1: `MOST_ITEMS` is a default a caller changes by a `Limits`; name it `ITEMS`, as `MOST_` is the word of a bound that is fixed"
        ]
    );
}

#[test]
fn a_default_a_caller_cannot_raise_is_a_ceiling() {
    assert!(
        CEILINGS
            .iter()
            .all(|(owner, name)| !owner.is_empty() && name.starts_with("MOST_"))
    );
}

#[test]
fn a_refusal_says_its_bound_as_its_most() {
    let text = "pub enum Kind {\n    TooLarge { limit: usize },\n    TooDeep { most: usize },\n\
        RateLimited { limit: String },\n    TooMany(usize),\n}\n\
        enum Hidden { TooLarge { limit: usize } }\n";
    assert_eq!(
        found(text),
        [
            "src/lib.rs:2: `Kind` says the bound it refused at as `limit`; name the field `most`, as a `Limits` answers it from `most_<bound>()`"
        ]
    );
}
