use super::*;
use crate::shape::findings as shape_findings;
use crate::shape::tests::{Scratch, TABLE};
use crate::source::trees;

/// What an error declares beside its name, so that no other rule names it.
fn error(keyword: &str, name: &str) -> String {
    format!(
        "#[non_exhaustive]\npub {keyword} {name} {{}}\nimpl {name} {{\n    pub fn kind(&self) -> &'static str {{ \"a\" }}\n}}\nimpl std::error::Error for {name} {{}}\n"
    )
}

fn named(files: &[(&str, String)]) -> Vec<String> {
    let scratch = Scratch::new("called");
    for (name, text) in files {
        scratch.write(
            &format!("crates/{name}/src/lib.rs"),
            &format!("#![deny(clippy::arithmetic_side_effects)]\n{text}"),
        );
    }
    let packages = files
        .iter()
        .map(|(name, _)| scratch.package(name))
        .collect();
    shape_findings(&TABLE, &scratch.workspace(packages))
        .expect("every file is read")
        .iter()
        .map(ToString::to_string)
        .filter(|told| !told.contains("convert into a problem"))
        .collect()
}

#[test]
fn an_error_of_several_kinds_is_named_an_error() {
    let text = [
        error("enum", "Error"),
        error("enum", "ReadError"),
        error("enum", "Refused"),
        error("struct", "NotAHost"),
        "#[non_exhaustive]\npub enum Kind {}\nimpl Kind {\n    pub fn name(self) -> &'static str { \"a\" }\n}\n".to_owned(),
        "enum Hidden {}\nimpl std::error::Error for Hidden {}\n".to_owned(),
    ]
    .concat();
    assert_eq!(
        named(&[("core", text)]),
        [
            "crates/core/src/lib.rs:15: `Refused` is an error of several kinds under a name of its own; name it `Error`, or `<What>Error` beside the crate's own"
        ]
    );
}

#[test]
fn a_refusal_with_a_name_of_its_own_has_one_no_other_component_gives() {
    assert_eq!(
        named(&[
            ("core", error("struct", "Strayed")),
            ("kept", error("struct", "Strayed")),
        ]),
        [
            "crates/core/src/lib.rs:3: `Strayed` is an error of `kept` too; a refusal with a name of its own has one no other component gives",
            "crates/kept/src/lib.rs:3: `Strayed` is an error of `core` too; a refusal with a name of its own has one no other component gives",
        ]
    );
    let apart = format!("{}mod inner {{\n{0}}}\n", error("struct", "Strayed"));
    for files in [
        [
            ("core", error("struct", "Strayed")),
            ("kept", error("struct", "Unread")),
        ],
        [("core", apart), ("kept", error("struct", "Unread"))],
    ] {
        assert_eq!(named(&files), Vec::<String>::new());
    }
}

fn ported(owner: &str, text: &str) -> Vec<String> {
    let declared = declared(
        "src/lib.rs",
        &trees(text.parse().expect("the fixture is Rust")),
    );
    ports(&declared, owner)
        .iter()
        .map(ToString::to_string)
        .collect()
}

#[test]
fn a_ports_error_is_named_an_error() {
    let text = "lunarlight_port::port! {\n\
        /// A store.\n\
        pub trait Kv {\n\
        fn get(&self, key: &str) -> impl Future<Output = Result<Option<Vec<u8>>, StoreError>> + Send;\n\
        fn put(&self) -> impl Future<Output = Result<(), crate::Unkept>> + Send;\n\
        fn all(&self, each: fn(u8) -> Result<u8, Unkept>) -> u8;\n}\n}\n\
        mod inner {\n    port! { pub trait Infer { fn ask(&self) -> Result<(), Error>; } }\n}\n\
        pub trait Plain { fn ask(&self) -> Result<(), Unkept>; }\n";
    assert_eq!(
        ported("core", text),
        [
            "src/lib.rs:3: the port `Kv` answers `Unkept`; name its error `KvError`, or after the family of ports that share it",
            "src/lib.rs:10: the port `Infer` answers `Error`; name its error `InferError`, or after the family of ports that share it",
        ]
    );
}

#[test]
fn a_trait_of_another_macro_is_no_port() {
    let declares = |by: &str| {
        let text = format!("{by} {{ pub trait Kv {{ fn get(&self) -> Result<(), Unkept>; }} }}");
        ported("core", &text).len()
    };
    assert_eq!(["port!", "mock!", "mod port"].map(declares), [1, 0, 0]);
}

#[test]
fn a_port_that_answers_no_error_is_listed() {
    let text = "port! { pub trait Before { fn ask(&self) -> Result<(), Answered>; } }\n";
    assert_eq!(ported("moth", text), Vec::<String>::new());
    assert_eq!(ported("core", text).len(), 1);
}
