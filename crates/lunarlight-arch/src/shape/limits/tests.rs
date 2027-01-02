use super::*;
use crate::shape::tests::{Scratch, TABLE};
use crate::shape::{findings as shape_findings, items};
use crate::source::trees;

fn found(text: &str) -> Vec<String> {
    let items = items(
        "src/lib.rs",
        &trees(text.parse().expect("the fixture is Rust")),
    );
    findings(&items).iter().map(ToString::to_string).collect()
}

/// A `Limits` of the one shape, with a bound that is no count, a method of
/// two inputs and what a binding hands over by name.
const SHAPED: &str = "pub struct Limits {\n    bytes: usize,\n    page: Option<usize>,\n    yaml: Options,\n}\n\
    impl Default for Limits {\n    fn default() -> Self { Self::new() }\n}\n\
    impl Limits {\n    pub const fn new() -> Self { todo() }\n\
    pub const fn bytes(mut self, bytes: usize) -> Self { self }\n\
    pub fn page(self, items: usize) -> Self { self }\n\
    pub const fn yaml(mut self, yaml: Options) -> Self { self }\n\
    pub const fn most_bytes(self) -> usize { self.bytes }\n\
    pub const fn most_page(&self) -> Option<usize> { self.page }\n\
    pub const fn yaml_options(&self) -> &Options { &self.yaml }\n\
    pub fn page_on(&self, forge: Forge) -> usize { 1 }\n\
    pub fn set(&mut self, name: &str, most: usize) -> Result<(), NoSuchLimit> { Ok(()) }\n\
    pub fn limit(given: Option<i64>) -> Result<usize, NotALimit> { Ok(0) }\n\
    fn hidden(self) -> usize { 1 }\n}\n";

#[test]
fn a_limits_of_the_one_shape_is_passed() {
    assert_eq!(found(SHAPED), Vec::<String>::new());
    assert_eq!(
        found(
            "pub struct Options {\n    pub bytes: usize,\n}\nimpl Options {\n    pub fn width(&self) -> usize { 1 }\n}\n"
        ),
        Vec::<String>::new(),
        "only a `Limits` is held to it"
    );
    assert_eq!(
        found("struct Limits {\n    pub bytes: usize,\n}\n"),
        Vec::<String>::new(),
        "a private one is the crate's own"
    );
}

#[test]
fn a_public_field_no_new_and_no_default_are_named() {
    let text = "pub struct Limits {\n    pub bytes: usize,\n    pub(crate) depth: usize,\n    lines: usize,\n}\n\
        impl Limits {\n    pub fn new(bytes: usize) -> Self { todo() }\n}\n\
        impl Clone for Limits {\n    fn clone(&self) -> Self { todo() }\n}\n";
    assert_eq!(
        found(text),
        [
            "src/lib.rs:2: `Limits` has a public field; keep each bound private, set by a method named after it and answered by its `most_`",
            "src/lib.rs:3: `Limits` has a public field; keep each bound private, set by a method named after it and answered by its `most_`",
            "src/lib.rs:1: `Limits` has no `new()` that takes nothing; give the reader's own limits from it, as every `Limits` does",
            "src/lib.rs:1: `Limits` has no `Default`; give what `new()` gives from it",
        ]
    );
}

#[test]
fn a_bound_set_and_not_answered_or_answered_by_another_name_is_named() {
    let text = "pub struct Limits {\n    bytes: usize,\n}\n\
        impl Default for Limits {\n    fn default() -> Self { Self::new() }\n}\n\
        impl Limits {\n    pub const fn new() -> Self { todo() }\n\
        pub const fn bytes(mut self, bytes: usize) -> Self { self }\n\
        pub const fn depth(self, depth: u32,) -> Self { self }\n\
        pub const fn most_depth(self) -> u32 { 1 }\n\
        pub const fn page_tags(&self) -> usize { 1 }\n\
        pub const fn most_keys(&self) -> Option<u64> { None }\n\
        pub const fn length(&self) -> usize { 1 }\n}\n";
    assert_eq!(
        found(text),
        [
            "src/lib.rs:9: `Limits::bytes` sets a bound that no `most_bytes()` answers; answer each bound with `most_` and the name of its setter",
            "src/lib.rs:12: `Limits::page_tags` answers a bound that is not named `most_` and the name of the method that sets it; name it so",
            "src/lib.rs:13: `Limits::most_keys` answers a bound that is not named `most_` and the name of the method that sets it; name it so",
            "src/lib.rs:14: `Limits::length` answers a bound that is not named `most_` and the name of the method that sets it; name it so",
        ]
    );
}

#[test]
fn a_signature_is_read_by_its_inputs_and_its_answer() {
    let method = |text: &str| {
        let items = items(
            "src/lib.rs",
            &trees(text.parse().expect("the fixture is Rust")),
        );
        items.first().map(kind)
    };
    assert_eq!(method("pub fn new() -> Self { todo() }"), Some(Method::New));
    assert_eq!(
        method("pub fn fresh() -> Self { todo() }"),
        Some(Method::Other)
    );
    assert_eq!(
        method("pub fn bytes(self, bytes: Vec<u8, usize>) -> Self { self }"),
        Some(Method::Other)
    );
    assert_eq!(
        method("pub fn bytes(bytes: usize, depth: usize) -> Self { todo() }"),
        Some(Method::Other),
        "a setter takes the limits"
    );
    assert_eq!(
        method("pub fn bytes(self, bytes: usize) -> Limits { self }"),
        Some(Method::Other)
    );
    assert_eq!(
        method("pub fn most(self) -> Option<i64> { None }"),
        Some(Method::Other)
    );
    assert_eq!(
        method("pub fn most(self) -> Result<usize, E> { Ok(1) }"),
        Some(Method::Other)
    );
    assert_eq!(
        method("pub fn most(self) -> usize where Self: Copy { 1 }"),
        Some(Method::Answers)
    );
    assert_eq!(method("pub const LIMIT: usize = 1;"), Some(Method::Other));
    assert_eq!(
        after_colon(&trees("bytes".parse().expect("Rust"))),
        Vec::<String>::new()
    );
}

#[test]
fn the_rule_runs_over_every_component() {
    let scratch = Scratch::new("limits");
    scratch.write(
        "crates/core/src/lib.rs",
        "#![deny(clippy::arithmetic_side_effects)]\n#[non_exhaustive] pub struct Limits {\n    pub bytes: usize,\n}\nimpl Default for Limits {\n    fn default() -> Self { Self::new() }\n}\nimpl Limits {\n    pub const fn new() -> Self { Self { bytes: 1 } }\n}\n",
    );
    let found = shape_findings(&TABLE, &scratch.workspace(vec![scratch.package("core")]))
        .expect("every file is read");
    assert_eq!(
        found
            .iter()
            .map(|finding| (finding.rule, finding.line))
            .collect::<Vec<_>>(),
        [(Rule::Limits, 3)]
    );
}

/// The inputs of a function are split at the commas of their own level,
/// never at one inside a type's angle brackets, however deep, and a level
/// closed opens the commas after it again.
#[test]
fn inputs_are_split_at_their_own_commas_alone() {
    let split_of = |text: &str| -> Vec<String> {
        let trees: Vec<TokenTree> = text
            .parse::<proc_macro2::TokenStream>()
            .expect("the fixture is Rust")
            .into_iter()
            .collect();
        parts(&trees)
            .iter()
            .map(|input| written(input).concat())
            .collect()
    };
    assert_eq!(
        split_of("self, by: Map<K, Vec<(A, B)>>, most: usize,"),
        ["self", "by:Map<K,Vec<(A , B)>>", "most:usize"]
    );
    assert_eq!(split_of("a: X<Y<Z>>, b: u8"), ["a:X<Y<Z>>", "b:u8"]);
    assert_eq!(
        split_of("call: Box<dyn Fn(u8) -> Vec<u8>>, most: usize"),
        ["call:Box<dynFn(u8)->Vec<u8>>", "most:usize"],
        "an arrow closes no bracket"
    );
    assert_eq!(
        split_of("call: Map<fn() -> A, B>, most: usize"),
        ["call:Map<fn()->A,B>", "most:usize"]
    );
}
