use proc_macro2::TokenStream;

use super::*;
use crate::layout::Row;
use crate::shape::items;
use crate::shape::tests::{Scratch, TABLE};

const ROWS: &[Row<u8>] = &[
    Row::new("ll-core", 0, Role::Core),
    Row::new("ll-adapter", 0, Role::Adapter { of: "ll-core" }),
    Row::new("ll-moth", 1, Role::Core),
    Row::new("ll-host", 1, Role::Host),
];

/// A kit below a framework of one layer, a crate of each role in it.
const HANDING: Table<u8> = Table {
    rows: ROWS,
    framework: &[1],
    ..TABLE
};

/// What the `use` items of `text` hand on: each path, its name and whether
/// it is a `*`.
fn handed_in(text: &str) -> Vec<(String, String, bool)> {
    let stream: TokenStream = text.parse().expect("the text is Rust");
    items("src/lib.rs", &trees(stream))
        .iter()
        .flat_map(handed)
        .map(|handed| (handed.path.join("::"), handed.name, handed.glob))
        .collect()
}

/// The findings of `rule`, as sentences.
fn said_by(rule: Rule, found: Result<Vec<Finding>, ReadError>) -> Vec<String> {
    found
        .expect("every file is read")
        .iter()
        .filter(|finding| finding.rule == rule)
        .map(ToString::to_string)
        .collect()
}

/// A package of the scratch workspace for each of `names`.
fn packages(scratch: &Scratch, names: &[&str]) -> Vec<crate::workspace::Package> {
    names.iter().map(|name| scratch.package(name)).collect()
}

#[test]
fn every_leaf_of_a_use_tree_is_a_name_handed_on() {
    let text = "pub use a::b;\n\
        pub use ::c::{d as e, f::{self, g}, h::*};\n\
        pub use i as j;\n\
        pub(crate) use k::l;\n\
        use m::n;\n\
        #[cfg(test)]\n\
        pub use o::p;\n\
        pub fn q() {}\n";
    let owned = |(path, name, glob): (&str, &str, bool)| (path.to_owned(), name.to_owned(), glob);
    let expected: Vec<(String, String, bool)> = [
        ("a::b", "b", false),
        ("c::d", "e", false),
        ("c::f", "f", false),
        ("c::f::g", "g", false),
        ("c::h", "h", true),
        ("i", "j", false),
    ]
    .into_iter()
    .map(owned)
    .collect();
    assert_eq!(handed_in(text), expected);
}

/// The sentence the framework's rule says of `path` of `component`.
fn handed_by_the_framework(at: &str, path: &str, component: &str) -> String {
    format!(
        "{at}: hands on `{path}` of `{component}`, a component; a crate of the framework hands on none, so that its caller names `{component}` itself and a type has one name, and only a host hands on an adapter it is built on"
    )
}

#[test]
fn a_crate_of_the_framework_hands_on_no_component_but_a_host_its_adapters() {
    let scratch = Scratch::new("handed-framework");
    scratch.write(
        "crates/ll-moth/src/lib.rs",
        "pub use ll_core::Thing;\n\
         pub use ll_adapter::Fast;\n\
         pub use crate::own::Kept;\n\
         pub use std::fmt;\n\
         pub(crate) use ll_core::Inner;\n\
         #[cfg(test)]\n\
         pub use ll_core::Tested;\n\
         mod own;\n",
    );
    scratch.write(
        "crates/ll-moth/src/own.rs",
        "pub use ll_core::{Deep, More as Alias};\n",
    );
    scratch.write(
        "crates/ll-host/src/lib.rs",
        "pub use ll_adapter as fast;\n\
         pub use ll_adapter::{Fast, Faster};\n\
         pub use ll_core::Thing;\n",
    );
    scratch.write("crates/ll-core/src/lib.rs", "pub use ll_adapter::Fast;\n");
    scratch.write("crates/unplaced/src/lib.rs", "pub use ll_core::Thing;\n");
    let names = ["ll-core", "ll-adapter", "ll-moth", "ll-host", "unplaced"];
    let found = findings(&HANDING, &scratch.workspace(packages(&scratch, &names)));
    assert_eq!(
        said_by(Rule::Framework, found),
        [
            handed_by_the_framework("crates/ll-moth/src/lib.rs:1", "ll_core::Thing", "ll-core"),
            handed_by_the_framework(
                "crates/ll-moth/src/lib.rs:2",
                "ll_adapter::Fast",
                "ll-adapter"
            ),
            handed_by_the_framework("crates/ll-moth/src/own.rs:1", "ll_core::Deep", "ll-core"),
            handed_by_the_framework("crates/ll-moth/src/own.rs:1", "ll_core::More", "ll-core"),
            handed_by_the_framework("crates/ll-host/src/lib.rs:3", "ll_core::Thing", "ll-core"),
        ],
        "a crate of the kit, or one the table does not place, is not asked"
    );
}
