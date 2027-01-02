use super::*;
use crate::layout::{Role, Row, Table};
use crate::shape::tests::{Scratch, TABLE};
use crate::shape::{findings as shape_findings, items};
use crate::source::trees;

fn found(text: &str) -> Vec<String> {
    let items = items(
        "src/lib.rs",
        &trees(text.parse().expect("the fixture is Rust")),
    );
    findings(&items, &[])
        .iter()
        .map(ToString::to_string)
        .collect()
}

fn words(written: &[&str]) -> Vec<String> {
    written.iter().map(ToString::to_string).collect()
}

/// An error and an answer that name the wait and type the quote as every
/// client does, with what reads like another spelling and is none: a
/// private field, a method that is no wait, takes more, is not public or
/// stands in a trait's `impl`, and a type that is neither.
const SHAPED: &str = "pub struct Error {\n    retry_after: Option<Duration>,\n    wait: Option<Duration>,\n    pub(crate) after: Option<Duration>,\n}\n\
    impl Error {\n    pub const fn retry_after(&self) -> Option<Duration> { self.wait }\n\
    pub fn said(&self) -> Option<&Quoted> { None }\n\
    pub fn said_by(&self) -> Option<&str> { None }\n\
    pub fn said(&self, at: usize) -> Option<&str> { None }\n\
    pub fn wait(&self) -> Duration { todo() }\n\
    pub fn after(mut self, attempts: u32) -> Option<Duration> { None }\n\
    pub fn pause() -> Option<Duration> { None }\n\
    fn delay(&self) -> Option<Duration> { None }\n\
    pub(crate) fn again(&self) -> Option<Duration> { None }\n}\n\
    impl Waits for Error {\n    pub fn wait(&self) -> Option<Duration> { None }\n}\n\
    pub enum Answer {\n    Limited {\n        retry_after: Option<Duration>,\n        wait: Duration,\n    },\n    Other(Option<Duration>),\n    Gone,\n}\n\
    pub struct Taken {\n    pub wait: Option<Duration>,\n}\n\
    impl Taken {\n    pub fn wait(&self) -> Option<Duration> { None }\n    pub fn said(&self) -> Option<&str> { None }\n}\n\
    struct HiddenError {\n    pub wait: Option<Duration>,\n}\n\
    impl HiddenError {\n    pub fn wait(&self) -> Option<Duration> { None }\n}\n\
    pub type OtherError = Inner;\n\
    impl OtherError {\n    pub fn wait(&self) -> Option<Duration> { None }\n}\n";

#[test]
fn an_error_and_an_answer_named_as_every_client_s_break_nothing() {
    assert_eq!(found(SHAPED), Vec::<String>::new());
}

#[test]
fn a_wait_under_another_name_and_a_quote_as_a_text_are_named_at_the_method() {
    let text = "pub struct ReadError;\n\
        impl ReadError {\n\
        pub const fn wait(&self) -> Option<Duration> { None }\n\
        pub fn after(self) -> Option<core::time::Duration> { None }\n\
        pub fn said(&self) -> Option<&str> { None }\n\
        pub fn said(self) -> Option<String> { None }\n}\n";
    assert_eq!(
        found(text),
        [
            "src/lib.rs:3: `ReadError::wait` answers the wait a service asked for under a name of its own; name it `retry_after`, as every client of a service names it",
            "src/lib.rs:4: `ReadError::after` answers the wait a service asked for under a name of its own; name it `retry_after`, as every client of a service names it",
            "src/lib.rs:5: `ReadError::said` answers what a service said as a text; answer an `Option<&Quoted>`, which says it is withheld",
            "src/lib.rs:6: `ReadError::said` answers what a service said as a text; answer an `Option<&Quoted>`, which says it is withheld",
        ]
    );
}

#[test]
fn an_error_by_its_trait_and_a_type_named_as_an_answer_are_held() {
    let text = "pub struct Refused;\n\
        impl std::error::Error for Refused {}\n\
        impl Refused {\n    pub fn delay(&self) -> Option<Duration> { None }\n}\n\
        pub enum PushAnswer { A }\n\
        impl PushAnswer {\n    pub fn again(self) -> Option<Duration> { None }\n}\n\
        pub struct Answered;\n\
        impl Answered {\n    pub fn backoff(&self) -> Option<Duration> { None }\n}\n\
        pub enum Outcome { A }\n\
        impl Outcome {\n    pub fn pause(&self) -> Option<Duration> { None }\n}\n";
    let lines: Vec<(usize, bool)> = found(text)
        .iter()
        .zip(["delay", "again", "backoff", "pause"])
        .map(|(finding, name)| {
            let line = finding.split(':').nth(1).and_then(|line| line.parse().ok());
            (
                line.unwrap_or_default(),
                finding.contains(&format!("::{name}` answers the wait")),
            )
        })
        .collect();
    assert_eq!(lines, [(4, true), (8, true), (12, true), (16, true)]);
    assert_eq!(found(text).len(), 4);
}

#[test]
fn a_field_that_holds_a_wait_under_another_name_is_named_at_its_line() {
    let text = "pub struct SendError {\n\
        /// Doc.\n\
        pub wait: Option<Duration>,\n\
        pub(crate) after: Option<Duration>,\n\
        delay: Option<Duration>,\n\
        pub again: Duration,\n\
        pub retry_after: Option<Duration>,\n\
        pub pause: Option<std::time::Duration>\n\
        }\n\
        pub enum Outcome {\n\
        Delivered,\n\
        Later {\n\
        /// The wait.\n\
        after: Option<Duration>,\n\
        status: u16,\n\
        },\n\
        Limited { retry_after: Option<Duration>, backoff: Option<Duration> },\n\
        Other(Option<Duration>),\n\
        }\n\
        pub struct Verdict {\n    pub wait: Option<Duration>,\n}\n";
    assert_eq!(
        found(text),
        [
            "src/lib.rs:3: `SendError` holds the wait a service asked for as `wait`; name the field `retry_after`, as every client of a service names it",
            "src/lib.rs:8: `SendError` holds the wait a service asked for as `pause`; name the field `retry_after`, as every client of a service names it",
            "src/lib.rs:14: `Outcome` holds the wait a service asked for as `after`; name the field `retry_after`, as every client of a service names it",
            "src/lib.rs:17: `Outcome` holds the wait a service asked for as `backoff`; name the field `retry_after`, as every client of a service names it",
        ]
    );
}

#[test]
fn a_wait_is_an_option_of_a_duration_and_a_text_one_of_a_str_or_a_string() {
    assert!(is_wait(&words(&["Option", "<", "Duration", ">"])));
    assert!(is_wait(&words(&[
        "Option", "<", "core", ":", ":", "time", ":", ":", "Duration", ">"
    ])));
    for other in [
        &["Result", "<", "Duration", ">"][..],
        &["Option", "(", "Duration", ">"],
        &["Option", "<", "Timestamp", ">"],
        &["Option", "<", "Duration", ")"],
        &["Option", "<", "Duration"],
        &["Duration"],
        &[],
    ] {
        assert!(!is_wait(&words(other)), "{other:?}");
    }
    assert!(is_text(&words(&["Option", "<", "&", "str", ">"])));
    assert!(is_text(&words(&["Option", "<", "&", "'", "a", "str", ">"])));
    assert!(is_text(&words(&["Option", "<", "String", ">"])));
    for other in [
        &["Option", "<", "&", "Quoted", ">"][..],
        &["Result", "<", "&", "str", ">"],
        &["Option", "(", "&", "str", ">"],
        &["Option", "<", "&", "str", ")"],
        &["&", "str"],
        &[],
    ] {
        assert!(!is_text(&words(other)), "{other:?}");
    }
}

#[test]
fn a_finding_is_of_the_rule() {
    let items = items(
        "src/lib.rs",
        &trees(
            "pub struct Error;\nimpl Error {\n    pub fn wait(&self) -> Option<Duration> { None }\n}\n"
                .parse()
                .expect("the fixture is Rust"),
        ),
    );
    let found = findings(&items, &[]);
    assert_eq!(
        found
            .iter()
            .map(|finding| (finding.rule, finding.line))
            .collect::<Vec<_>>(),
        [(Rule::Answered, 3)]
    );
    assert_eq!(findings(&items, &["Error"]), Vec::new());
    assert_eq!(findings(&items, &["Other"]).len(), 1);
}

#[test]
fn an_error_a_server_answers_with_is_passed_over_in_its_crate_alone() {
    const ROWS: &[Row<u8>] = &[
        Row::new("core", 0, Role::Core),
        Row::new("moth", 0, Role::Core),
    ];
    let scratch = Scratch::new("answered");
    let serves = "#![deny(clippy::arithmetic_side_effects)]\n\
        #[non_exhaustive]\n\
        pub enum Refusal {\n\
        Limited { wait: Option<Duration> },\n\
        }\n\
        impl std::error::Error for Refusal {}\n\
        impl Refusal {\n\
        pub fn kind(&self) -> &'static str { \"a\" }\n\
        }\n\
        #[non_exhaustive]\n\
        pub enum OtherError {\n\
        Limited { after: Option<Duration> },\n\
        }\n\
        impl OtherError {\n\
        pub fn kind(&self) -> &'static str { \"a\" }\n\
        }\n";
    scratch.write("crates/core/src/lib.rs", serves);
    scratch.write("crates/moth/src/lib.rs", serves);
    let table = Table {
        rows: ROWS,
        ..TABLE
    };
    let found = shape_findings(
        &table,
        &scratch.workspace(vec![scratch.package("core"), scratch.package("moth")]),
    )
    .expect("every file is read");
    // `Refusal` is no name of an error in `core`, which another rule says.
    assert_eq!(
        found
            .iter()
            .filter(|finding| finding.rule == Rule::Answered)
            .map(|finding| (finding.file.as_str(), finding.line, finding.rule))
            .collect::<Vec<_>>(),
        [
            ("crates/core/src/lib.rs", 4, Rule::Answered),
            ("crates/core/src/lib.rs", 12, Rule::Answered),
            ("crates/moth/src/lib.rs", 12, Rule::Answered),
        ]
    );
}
