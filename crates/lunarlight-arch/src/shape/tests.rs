use std::path::{Path, PathBuf};

use super::*;
use crate::layout::{Role, Row};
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
/// ends. The tests of the module's rules below it make theirs here too.
pub(super) struct Scratch(lunarlight_testkit::Scratch);

impl Scratch {
    pub(super) fn new(name: &str) -> Self {
        Self(
            lunarlight_testkit::Scratch::new(&format!("lunarlight-arch-shape-{name}"))
                .expect("the directory is made"),
        )
    }

    pub(super) fn write(&self, path: &str, contents: &str) -> PathBuf {
        self.0.write(path, contents).expect("the file is written");
        self.0.join(path)
    }

    /// A package of the workspace in `crates/<name>`.
    pub(super) fn package(&self, name: &str) -> Package {
        let directory = self.0.join("crates").join(name);
        Package {
            name: name.to_owned(),
            library: Some(directory.join("src/lib.rs")),
            roots: vec![directory.join("src/lib.rs")],
            directory,
            ..Package::default()
        }
    }

    pub(super) fn workspace(&self, packages: Vec<Package>) -> Workspace {
        Workspace {
            root: self.0.to_path_buf(),
            packages,
        }
    }
}

const ROWS: &[Row<u8>] = &[
    Row::new("core", 0, Role::Core),
    Row::new("kept", 0, Role::Core),
    Row::new("adapter", 1, Role::Adapter { of: "core" }),
    Row::new("host", 1, Role::Host),
    Row::new("backend", 1, Role::Backend { of: "core" }),
];

pub(super) const TABLE: Table<u8> = Table {
    rows: ROWS,
    workspaces: &[],
    file: "table.rs",
    prefix: "",
    runtimes: &[],
    allows: &[],
    framework: &[],
    refused: &[],
    dev_only: &[],
    runs_fakes: &[],
    tested_with: &[],
    optional_only: &[],
    unpublished: false,
    crate_only: &[],
    passed_over: &[],
};

pub(super) fn said(found: Result<Vec<Finding>, ReadError>) -> Vec<String> {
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
    for name in ["core", "adapter", "host", "backend", "unplaced"] {
        scratch.write(&format!("crates/{name}/src/lib.rs"), plain);
    }
    scratch.write(
        "crates/kept/src/lib.rs",
        "#![deny(clippy::arithmetic_side_effects)]\n",
    );
    let mut binary = scratch.package("core");
    binary.library = None;
    let packages = ["core", "kept", "adapter", "host", "backend", "unplaced"]
        .into_iter()
        .map(|name| scratch.package(name))
        .chain([binary])
        .collect();
    let found = findings(&TABLE, &scratch.workspace(packages));
    assert_eq!(
        said(found),
        [
            "crates/core/src/lib.rs:1: is a core crate's root without `#![deny(clippy::arithmetic_side_effects)]`; an overflow panics in a debug build and wraps in a release one, so deny it and check or saturate each sum",
            "crates/backend/src/lib.rs:1: is a core crate's root without `#![deny(clippy::arithmetic_side_effects)]`; an overflow panics in a debug build and wraps in a release one, so deny it and check or saturate each sum",
        ],
        "only the library of a core crate or a backend is asked"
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

fn read(file: &str, text: &str) -> Vec<Item> {
    items(file, &trees(text.parse().expect("the fixture is Rust")))
}

fn errors_in(files: &[(&str, &str)]) -> Vec<String> {
    let items: Vec<Item> = files
        .iter()
        .flat_map(|(file, text)| read(file, text))
        .collect();
    errors(&items, &[])
        .iter()
        .map(ToString::to_string)
        .collect()
}

#[test]
fn an_item_is_read_with_its_keyword_name_visibility_and_line() {
    let text = "#![forbid(unsafe_code)]\n\
        //! Doc.\n\
        /// An error.\n\
        #[derive(Debug)]\n\
        #[non_exhaustive]\n\
        pub enum Error { A }\n\
        pub(crate) struct Inner;\n\
        pub const fn kind() {}\n\
        const LIMIT: u8 = 1;\n\
        unsafe impl Send for Inner {}\n\
        lunarlight_port::port! { pub trait Hidden: Sync {} }\n\
        #[rustfmt::skip]\n\
        written! { pub struct Unread; }\n\
        mod nested {\n    pub async fn wait() {}\n}\n\
        #[cfg(test)]\n\
        mod tests {\n    pub struct Fake;\n}\n\
        #[must_use]\n\
        pub enum Open { A }\n";
    let found: Vec<(String, String, bool, bool, usize)> = read("src/lib.rs", text)
        .into_iter()
        .map(|item| {
            (
                item.keyword,
                item.name,
                item.public,
                item.non_exhaustive,
                item.line,
            )
        })
        .collect();
    let expected = [
        ("enum", "Error", true, true, 6),
        ("struct", "Inner", false, false, 7),
        ("fn", "kind", true, false, 8),
        ("const", "LIMIT", false, false, 9),
        ("impl", "Send", false, false, 10),
        ("fn", "wait", true, false, 15),
        ("mod", "nested", false, false, 14),
        ("enum", "Open", true, false, 22),
    ];
    let expected: Vec<(String, String, bool, bool, usize)> = expected
        .into_iter()
        .map(|(keyword, name, public, non_exhaustive, line)| {
            (
                keyword.to_owned(),
                name.to_owned(),
                public,
                non_exhaustive,
                line,
            )
        })
        .collect();
    assert_eq!(
        found, expected,
        "the test module and the macro's input are passed over"
    );
}

#[test]
fn an_impl_names_its_trait_and_its_type_by_their_last_names() {
    let read_one = |text: &str| {
        let item = read("src/lib.rs", text).pop().expect("one item");
        let implemented = implemented(&item);
        let body: Vec<String> = implemented.body.into_iter().map(|item| item.name).collect();
        (implemented.trait_name, implemented.self_name, body)
    };
    assert_eq!(
        read_one("impl std::error::Error for crate::Tag<'_> {}"),
        (Some("Error".to_owned()), "Tag".to_owned(), vec![])
    );
    assert_eq!(
        read_one(
            "impl<'a, F: Fn() -> u8> Tag<'a, F> where F: Clone { fn kind(&self) {} const A: u8 = 1; }"
        ),
        (
            None,
            "Tag".to_owned(),
            vec!["kind".to_owned(), "A".to_owned()]
        )
    );
    assert_eq!(
        read_one("impl<T: Into<String>> From<T> for Error where T: Copy {}"),
        (Some("From".to_owned()), "Error".to_owned(), vec![])
    );
}

#[test]
fn a_word_is_answered_by_a_method_of_self_that_returns_a_static_str() {
    let method = |text: &str| read("src/lib.rs", text).pop().expect("one item");
    for text in [
        "pub const fn kind(self) -> &'static str { \"a\" }",
        "pub fn kind(&self) -> &'static str { \"a\" }",
        "fn kind(mut self) -> &'static str where Self: Copy { \"a\" }",
    ] {
        assert!(answers_a_word(&method(text), "kind"), "{text}");
    }
    for text in [
        "pub fn name(&self) -> &'static str { \"a\" }",
        "pub fn kind(&self) -> Kind { Kind::A }",
        "pub fn kind(&self) -> &str { \"a\" }",
        "pub fn kind(&self, other: u8) -> &'static str { \"a\" }",
        "pub fn kind() -> &'static str { \"a\" }",
        "pub fn kind(this: &Self) -> &'static str { \"a\" }",
        "pub fn kind<T>(&self) -> &'static str { \"a\" }",
        "pub const KIND: &'static str = \"a\";",
    ] {
        assert!(!answers_a_word(&method(text), "kind"), "{text}");
    }
}

#[test]
fn a_shaped_error_and_kind_break_nothing() {
    let text = "#[non_exhaustive]\npub enum Error { A }\n\
        impl Error {\n    pub const fn kind(&self) -> &'static str { \"a\" }\n}\n\
        #[non_exhaustive]\npub enum ValueKind { A }\n\
        impl ValueKind {\n    pub const fn name(self) -> &'static str { \"a\" }\n}\n\
        pub struct Unread;\n\
        impl std::error::Error for Unread {}\n\
        impl Unread {\n    pub fn kind(&self) -> &'static str { \"unread\" }\n}\n\
        pub(crate) enum InnerError { A }\n\
        pub struct Kind;\n\
        enum OtherKind { A }\n";
    assert_eq!(errors_in(&[("src/lib.rs", text)]), Vec::<String>::new());
}

#[test]
fn an_error_or_a_kind_out_of_shape_is_named_at_its_keyword() {
    let text = "pub enum Error {\n    A,\n}\n\
        impl Error {\n    pub fn name(&self) -> &'static str { \"a\" }\n}\n\
        pub enum ErrorKind { A }\n\
        impl ErrorKind {\n    pub fn kind(self) -> &'static str { \"a\" }\n}\n\
        pub struct Refused;\n\
        impl core::error::Error for Refused {}\n";
    assert_eq!(
        errors_in(&[("src/error.rs", text)]),
        [
            "src/error.rs:1: `Error` is a public error enum without `#[non_exhaustive]`; a variant added later would break every match on it outside its crate",
            "src/error.rs:1: `Error` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
            "src/error.rs:7: `ErrorKind` is a public kind enum without `#[non_exhaustive]`; a variant added later would break every match on it outside its crate",
            "src/error.rs:7: `ErrorKind` is a public kind without `fn name(self) -> &'static str`; answer its word, in `snake_case`, which its error's `kind()` answers",
            "src/error.rs:11: `Refused` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`",
        ]
    );
}

#[test]
fn a_method_in_another_file_counts_unless_two_types_share_the_name() {
    let declared = "#[non_exhaustive]\npub struct TagError;\n";
    let answered = "impl crate::TagError {\n    pub fn kind(&self) -> &'static str { \"a\" }\n}\n";
    assert_eq!(
        errors_in(&[("src/lib.rs", declared), ("src/kind.rs", answered)]),
        Vec::<String>::new(),
        "one `TagError` in the crate"
    );
    let found = errors_in(&[
        ("src/lib.rs", declared),
        ("src/kind.rs", answered),
        ("src/other.rs", "pub struct TagError;\n"),
    ]);
    assert_eq!(
        found.len(),
        2,
        "neither is answered from a file of its own: {found:?}"
    );
    let shared = format!("{declared}{answered}");
    assert_eq!(
        errors_in(&[
            ("src/lib.rs", &shared),
            ("src/other.rs", "pub(crate) struct TagError;\n")
        ]),
        Vec::<String>::new(),
        "the impl beside the type is its own"
    );
}

#[test]
fn what_follows_cfg_test_in_a_module_is_no_item_of_what_is_shipped() {
    let names = |text: &str| -> Vec<String> {
        read("src/lib.rs", text)
            .into_iter()
            .map(|item| item.name)
            .collect()
    };
    assert_eq!(
        names(
            "pub mod testing {\n    #![cfg(test)]\n    pub struct Fake;\n    pub struct Other;\n}\npub struct Own;\n"
        ),
        ["testing", "Own"]
    );
    assert_eq!(
        names(
            "#[doc = \"a\"]\n#[cfg(test)]\n#[derive(Debug)]\npub struct Fake;\npub struct Own;\n"
        ),
        ["Own"],
        "the attribute marks the item wherever it stands before it"
    );
}

#[test]
fn the_rules_of_a_component_s_errors_are_held_over_its_shipped_files() {
    let scratch = Scratch::new("errors");
    scratch.write("crates/adapter/src/lib.rs", "#[cfg(test)]\nmod tests;\n");
    scratch.write("crates/adapter/src/broken.rs", "fn a( {\n");
    scratch.write("crates/adapter/src/tests.rs", "pub struct TestError;\n");
    scratch.write("crates/host/src/lib.rs", "pub struct HostError;\n");
    let mut adapter = scratch.package("adapter");
    adapter.roots = vec![];
    let found = findings(
        &TABLE,
        &scratch.workspace(vec![adapter, scratch.package("host")]),
    );
    assert_eq!(
        said(found),
        Vec::<String>::new(),
        "unreadable text holds no item, and a host is not asked"
    );
    scratch.write(
        "crates/adapter/src/lib.rs",
        "#[cfg(test)]\nmod tests;\npub struct AError;\n",
    );
    let found = findings(&TABLE, &scratch.workspace(vec![scratch.package("adapter")]))
        .expect("every file is read");
    assert_eq!(
        found
            .iter()
            .map(|finding| (finding.file.as_str(), finding.line, finding.rule))
            .collect::<Vec<_>>(),
        [("crates/adapter/src/lib.rs", 3, Rule::Errors)]
    );
    scratch.write(
        "crates/backend/src/lib.rs",
        "#![deny(clippy::arithmetic_side_effects)]\npub struct BError;\n",
    );
    let found = findings(&TABLE, &scratch.workspace(vec![scratch.package("backend")]))
        .expect("every file is read");
    assert_eq!(
        found
            .iter()
            .map(|finding| (finding.file.as_str(), finding.line, finding.rule))
            .collect::<Vec<_>>(),
        [("crates/backend/src/lib.rs", 2, Rule::Errors)],
        "a backend's errors are held as a core crate's are"
    );
}

fn ports_in(text: &str, port_crate: bool) -> Vec<String> {
    ports(&read("src/port.rs", text), port_crate)
        .iter()
        .map(ToString::to_string)
        .collect()
}

#[test]
fn a_port_declared_in_the_macro_breaks_nothing() {
    let text = "use std::future::Future;\n\
        pub use lunarlight_port::Boxed;\n\
        lunarlight_port::port! {\n    pub trait Timer: Sync {\n        fn sleep(&self) -> impl Future<Output = ()> + Send => sleep_boxed;\n    }\n    pub trait DynTimer;\n}\n\
        pub trait Named {\n    fn name(&self) -> &str;\n    fn wait(&self) { let _ = async {}; }\n}\n\
        trait Inner {\n    fn wait(&self) -> impl Future<Output = ()>;\n}\n\
        pub trait Hook {\n    type Waits: Into<Boxed<'static, ()>>;\n    fn name(&self) -> &str { \"a\" }\n    fn run(self) -> impl Future<Output = ()> + Send;\n}\n\
        pub type Running<'a> = Pin<Box<dyn Future<Output = ()> + 'a>>;\n\
        pub type Waiting = Boxed<'static, ()>;\n";
    assert_eq!(ports_in(text, false), Vec::<String>::new());
}

#[test]
fn a_port_written_by_hand_is_named_at_its_trait() {
    let text = "pub trait Http: Sync {\n    fn send(&self) -> impl Future<Output = ()> + Send;\n}\n\
        pub trait Store {\n    async fn get(&self) -> u8;\n}\n\
        pub trait Clock {\n    fn now(&self) -> impl core::future::Future<Output = u8> + Send;\n}\n\
        pub trait DynHttp {\n    fn send_boxed(&self) -> Boxed<'_, ()>;\n}\n\
        pub trait DynStore {\n    fn get_boxed(&self) -> Pin<Box<dyn std::future::Future<Output = u8> + Send + '_>>;\n}\n\
        pub trait Shown {\n    fn show(&self) -> impl Display;\n    fn each(&self) -> Box<dyn Iterator<Item = u8>>;\n}\n\
        pub trait Body {\n    type Pieces;\n    fn whole(self, most: usize) -> impl Future<Output = u8> + Send;\n    fn pieces(mut self) -> impl Future<Output = u8> + Send;\n}\n\
        pub trait Mixed {\n    fn whole(self) -> impl Future<Output = u8> + Send;\n    fn peek(&self) -> impl Future<Output = u8> + Send;\n}\n\
        pub trait Bare {\n    fn send(&self) -> impl Future;\n}\n";
    let found = ports_in(text, false);
    let lines: Vec<&str> = found
        .iter()
        .map(|sentence| sentence.split(' ').next().unwrap_or_default())
        .collect();
    assert_eq!(
        lines,
        [
            "src/port.rs:1:",
            "src/port.rs:4:",
            "src/port.rs:7:",
            "src/port.rs:10:",
            "src/port.rs:13:",
            "src/port.rs:25:",
            "src/port.rs:29:"
        ],
        "{found:#?}"
    );
    assert_eq!(
        found.first().map(String::as_str),
        Some(
            "src/port.rs:1: `Http` is a port written by hand; declare it in `lunarlight_port::port!`, which writes its `Dyn…` twin and its forwards for `&`, `Box` and `Arc`"
        )
    );
}

#[test]
fn a_boxed_future_of_a_crate_s_own_is_named_outside_the_port_crate() {
    let text = "pub type Boxed<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;\n\
        pub(crate) struct Boxed;\n\
        type Pending<T> = std::pin::Pin<Box<dyn Future<Output = T> + Send>>;\n\
        pub type Shown = Box<dyn Display + Send>;\n";
    let found = ports_in(text, false);
    assert_eq!(
        found,
        [
            "src/port.rs:1: `Boxed` is a boxed future of the crate's own; name `lunarlight_port::Boxed`, which every port's twin answers",
            "src/port.rs:2: `Boxed` is a boxed future of the crate's own; name `lunarlight_port::Boxed`, which every port's twin answers",
            "src/port.rs:3: `Pending` is a boxed future of the crate's own; name `lunarlight_port::Boxed`, which every port's twin answers",
        ]
    );
    assert_eq!(
        ports_in(text, true),
        Vec::<String>::new(),
        "the port crate writes it"
    );
}

#[test]
fn the_port_crate_is_known_by_the_table_s_prefix() {
    const PORTS: &[Row<u8>] = &[
        Row::new("core", 0, Role::Core),
        Row::new("port", 0, Role::Core),
    ];
    let scratch = Scratch::new("ports");
    let boxed = "#![deny(clippy::arithmetic_side_effects)]\npub type Boxed = ();\n";
    scratch.write("crates/core/src/lib.rs", boxed);
    scratch.write("crates/port/src/lib.rs", boxed);
    let table = Table {
        rows: PORTS,
        ..TABLE
    };
    let found = findings(
        &table,
        &scratch.workspace(vec![scratch.package("core"), scratch.package("port")]),
    )
    .expect("every file is read");
    assert_eq!(
        found
            .iter()
            .map(|finding| (finding.file.as_str(), finding.rule))
            .collect::<Vec<_>>(),
        [("crates/core/src/lib.rs", Rule::Ports)]
    );
}

fn quotes_in(text: &str) -> Vec<usize> {
    quotes(&read("src/error.rs", text))
        .into_iter()
        .map(|finding| finding.line)
        .collect()
}

#[test]
fn a_quote_withheld_by_hand_in_an_error_s_impl_is_named() {
    let text = "pub struct SeenError(String);\n\
        impl SeenError {\n    pub fn new(reason: &str) -> Self {\n        Self(withheld_text(reason))\n    }\n}\n\
        pub struct Unfit(String);\n\
        impl std::error::Error for Unfit {}\n\
        impl fmt::Display for Unfit {\n    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {\n        f.write_str(&withheld::withheld_text(&self.0))\n    }\n}\n\
        impl From<String> for Unfit {\n    fn from(reason: String) -> Self {\n        Self(reason.lines().map(withheld_text).collect())\n    }\n}\n\
        impl SeenError {\n    fn again(reason: &str) -> SeenError { SeenError(withheld_text(reason)) }\n}\n";
    assert_eq!(quotes_in(text), [4, 11, 16, 20], "each once");
    let found = quotes(&read("src/error.rs", text));
    assert_eq!(
        found.first().map(ToString::to_string).as_deref(),
        Some(
            "src/error.rs:4: `withheld_text` in an error's code; hold the other system's words as a `lunarlight_withheld::Quoted`, which withholds them as it is made"
        )
    );
    assert_eq!(
        found.first().map(|finding| finding.rule),
        Some(Rule::Quotes)
    );
}

#[test]
fn a_function_that_makes_an_error_is_an_error_s_code() {
    let text = "fn refused(reason: &str) -> Result<(), HttpError> {\n    let quoted = withheld_text(reason);\n    Err(HttpError::new(quoted))\n}\n\
        pub trait Port {\n    fn fail(&self, reason: &str) -> Unfit {\n        Unfit(withheld_text(reason))\n    }\n    fn shown(&self, reason: &str) -> String { withheld_text(reason) }\n}\n\
        struct Unfit(String);\n\
        impl core::error::Error for Unfit {}\n\
        struct Client;\n\
        impl Client {\n    fn send(&self) -> Result<(), StoreError> {\n        Err(StoreError::refused(withheld_text(\"a\")))\n    }\n    fn show(&self, text: &str) -> String {\n        withheld_text(text)\n    }\n}\n";
    assert_eq!(quotes_in(text), [2, 7, 16]);
}

#[test]
fn a_quote_withheld_where_no_error_is_made_is_not_named() {
    let text = "use lunarlight_withheld::withheld_text;\n\
        fn shown(texts: &[String]) -> String {\n    withheld_text(&texts.join(\"; \"))\n}\n\
        pub struct Problem { detail: String }\n\
        impl Problem {\n    pub fn with_detail(mut self, detail: &str) -> Self {\n        self.detail = withheld_text(detail);\n        self\n    }\n}\n\
        pub fn withheld_text(text: &str) -> String { text.to_owned() }\n\
        pub struct ReadError(Quoted);\n\
        impl ReadError {\n    pub fn new(said: &str) -> Self { Self(Quoted::new(said)) }\n}\n\
        #[cfg(test)]\nfn fake() -> Result<(), FakeError> { Err(FakeError(withheld_text(\"a\"))) }\n";
    assert_eq!(quotes_in(text), Vec::<usize>::new());
}

#[test]
fn only_the_secret_crate_closes_its_error() {
    const SECRET: &[Row<u8>] = &[
        Row::new("core", 0, Role::Core),
        Row::new("secret", 0, Role::Core),
    ];
    let scratch = Scratch::new("closed");
    let closed = "#![deny(clippy::arithmetic_side_effects)]\npub enum SecretError { A }\nimpl SecretError {\n    pub fn kind(&self) -> &'static str { \"a\" }\n}\npub enum OtherError { A }\nimpl OtherError {\n    pub fn kind(&self) -> &'static str { \"a\" }\n}\n";
    scratch.write("crates/core/src/lib.rs", closed);
    scratch.write("crates/secret/src/lib.rs", closed);
    let table = Table {
        rows: SECRET,
        ..TABLE
    };
    let found = findings(
        &table,
        &scratch.workspace(vec![scratch.package("core"), scratch.package("secret")]),
    )
    .expect("every file is read");
    assert_eq!(
        found
            .iter()
            .map(|finding| (finding.file.as_str(), finding.line, finding.rule))
            .collect::<Vec<_>>(),
        [
            ("crates/core/src/lib.rs", 2, Rule::Errors),
            ("crates/core/src/lib.rs", 6, Rule::Errors),
            ("crates/secret/src/lib.rs", 6, Rule::Errors),
        ]
    );
}

#[test]
fn the_crate_of_the_rules_alone_withholds_as_it_likes() {
    const SECRET: &[Row<u8>] = &[
        Row::new("core", 0, Role::Core),
        Row::new("secret", 0, Role::Core),
        Row::new("withheld", 0, Role::Core),
    ];
    let scratch = Scratch::new("quotes");
    let withholds = "#![deny(clippy::arithmetic_side_effects)]\npub struct SecretError(String);\nimpl SecretError {\n    pub fn kind(&self) -> &'static str { \"a\" }\n    pub fn new(a: &str) -> Self { Self(withheld_text(a)) }\n}\n";
    scratch.write("crates/core/src/lib.rs", withholds);
    scratch.write("crates/secret/src/lib.rs", withholds);
    scratch.write("crates/withheld/src/lib.rs", withholds);
    let table = Table {
        rows: SECRET,
        ..TABLE
    };
    let found = findings(
        &table,
        &scratch.workspace(vec![
            scratch.package("core"),
            scratch.package("secret"),
            scratch.package("withheld"),
        ]),
    )
    .expect("every file is read");
    assert_eq!(
        found
            .iter()
            .map(|finding| (finding.file.as_str(), finding.line, finding.rule))
            .collect::<Vec<_>>(),
        [
            ("crates/core/src/lib.rs", 5, Rule::Quotes),
            ("crates/secret/src/lib.rs", 5, Rule::Quotes),
        ]
    );
}

#[test]
fn an_error_answers_its_word_from_kind_and_its_reasons_from_reason() {
    let text = "#[non_exhaustive]\npub enum Reason { Short }\n\
        pub struct Error {\n    reason: Reason,\n    at: usize,\n}\n\
        impl Error {\n    pub fn kind(&self) -> Reason { self.reason }\n}\n\
        pub struct TagError(Option<Reason>);\n\
        impl TagError {\n    pub fn kind(&self) -> &'static str { \"a\" }\n}\n\
        pub struct Kept {\n    reason: Reason,\n}\n\
        impl std::error::Error for Kept {}\n\
        impl Kept {\n    pub fn kind(&self) -> &'static str { \"a\" }\n    pub fn reason(&self) -> Reason { self.reason }\n}\n\
        pub struct CauseError {\n    source: InnerError,\n    shown: Shown,\n}\n\
        impl CauseError {\n    pub fn kind(&self) -> &'static str { \"a\" }\n}\n\
        #[non_exhaustive]\npub enum InnerError { A }\n\
        impl InnerError {\n    pub fn kind(&self) -> &'static str { \"a\" }\n}\n\
        pub(crate) enum Shown { A }\n\
        pub struct Holder {\n    pub reason: Reason,\n}\n";
    assert_eq!(
        errors_in(&[("src/error.rs", text)]),
        [
            "src/error.rs:3: `Error::kind` does not answer a `&'static str`; answer the word its vectors expect from `kind()`, and an enum of its reasons from `reason()`",
            "src/error.rs:3: `Error` holds its reasons as `Reason`; answer it from `fn reason(&self) -> Reason`, beside `kind()`",
            "src/error.rs:10: `TagError` holds its reasons as `Reason`; answer it from `fn reason(&self) -> Reason`, beside `kind()`",
        ],
        "a cause that is an error, and a private enum, are no reasons"
    );
}

#[test]
fn an_error_s_fields_are_read_through_methods() {
    let text = "pub struct Unbalanced {\n    pub opening: u64,\n    pub(crate) closing: u64,\n    pub moved: Vec<u8>,\n}\n\
        impl std::error::Error for Unbalanced {}\n\
        pub struct NotAHost(pub String);\n\
        pub struct Unread(pub(crate) String);\n\
        impl Error for NotAHost {}\n\
        impl Error for Unread {}\n\
        pub struct Shown {\n    pub text: String,\n}\n";
    let found: Vec<String> = errors_in(&[("src/lib.rs", text)])
        .into_iter()
        .filter(|sentence| sentence.contains("public field"))
        .collect();
    assert_eq!(
        found,
        [
            "src/lib.rs:2: `Unbalanced` has a public field; read an error's what and where through methods, so a field can change without breaking its users",
            "src/lib.rs:4: `Unbalanced` has a public field; read an error's what and where through methods, so a field can change without breaking its users",
            "src/lib.rs:7: `NotAHost` has a public field; read an error's what and where through methods, so a field can change without breaking its users",
        ],
        "a narrower field, and a type that is no error, are passed over"
    );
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
        ("LINE_MOST", Some("MOST_LINE")),
        ("BODY_CEILING", Some("MOST_BODY")),
        ("LONGEST", None),
        ("DEEPEST", None),
        ("MOST", None),
        ("CEILING", None),
        ("ALMOST", None),
        ("MAX_", None),
        ("_LIMIT", None),
        ("MAX", None),
        ("MOST_BYTES", None),
        ("MAXIMUM", None),
        ("LIMITS", None),
    ] {
        assert_eq!(most(name).as_deref(), named, "{name}");
    }
}

#[test]
fn a_public_bound_named_as_a_maximum_is_named_wherever_it_is_declared() {
    let text = "pub const MAX_BYTES: usize = 1;\n\
        pub const MOST_DEPTH: usize = 1;\n\
        const LIMIT_INNER: usize = 1;\n\
        pub(crate) const DEPTH_MAX: usize = 1;\n\
        pub static NESTING_LIMIT: usize = 1;\n\
        pub struct Money;\n\
        impl Money {\n    pub const MAX_MINOR: i64 = 1;\n    const HIDDEN_MAX: i64 = 1;\n    pub const fn max_minor() -> i64 { 1 }\n}\n\
        impl Bounded for Money {\n    const LIMIT_SIZE: usize = 1;\n}\n\
        pub trait Bounded {\n    const SIZE_LIMIT: usize;\n}\n\
        trait Inner {\n    const INNER_MAX: usize;\n}\n";
    let found: Vec<String> = bounds(&read("src/lib.rs", text))
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        found,
        [
            "src/lib.rs:1: `MAX_BYTES` is a fixed bound named as a maximum or a limit; name it `MOST_BYTES`, as every component names one",
            "src/lib.rs:8: `MAX_MINOR` is a fixed bound named as a maximum or a limit; name it `MOST_MINOR`, as every component names one",
            "src/lib.rs:16: `SIZE_LIMIT` is a fixed bound named as a maximum or a limit; name it `MOST_SIZE`, as every component names one",
        ]
    );
    let scratch = Scratch::new("bounds");
    scratch.write(
        "crates/core/src/lib.rs",
        "#![deny(clippy::arithmetic_side_effects)]\npub const MAX_BYTES: usize = 1;\n",
    );
    let found = findings(&TABLE, &scratch.workspace(vec![scratch.package("core")]))
        .expect("every file is read");
    assert_eq!(
        found.first().map(|finding| finding.rule),
        Some(Rule::Bounds)
    );
}
