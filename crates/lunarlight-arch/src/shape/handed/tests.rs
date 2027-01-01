use super::*;
use crate::layout::Row;
use crate::shape::tests::{Scratch, TABLE};
use crate::umbrella::Carrier;

const ROWS: &[Row<u8>] = &[
    Row::new("ll-port", 0, Role::Core),
    Row::new("ll-core", 0, Role::Core),
    Row::new("ll-adapter", 0, Role::Adapter { of: "ll-core" }),
    Row::new("ll-backend", 0, Role::Backend { of: "ll-core" }),
    Row::new("ll-other", 0, Role::Core),
    Row::new("ll-moth", 1, Role::Core),
    Row::new("ll-host", 1, Role::Host),
    Row::new("ll-shared", 1, Role::Host),
    Row::new("ll-carrier", 2, Role::Host),
    Row::new("ll-tool", 2, Role::Tooling),
];

/// A kit below a framework of one layer, a crate of each role in it, and
/// a carrier and tooling beside them.
const HANDING: Table<u8> = Table {
    rows: ROWS,
    prefix: "ll-",
    framework: &[1],
    ..TABLE
};

/// The one carrier of [`HANDING`].
const CARRIED: Carriers<u8> = Carriers {
    crates: &[Carrier {
        name: "ll-carrier",
        whole: true,
    }],
    layers: &[],
    across: &[],
    native: &[],
    opt_in: &[],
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
        pub use ::c::{d as e, f::{self, g}, h::*,};\n\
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
        "{at}: hands on `{path}` of `{component}`, a component; a crate of the framework hands on none, so that its caller names `{component}` itself and a type has one name, and only a host hands on what it is built on, an adapter, a backend or a host crate of the framework"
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
        "pub use ll_core::{Deep, More as Alias};\npub use ll_shared::Served;\n",
    );
    scratch.write(
        "crates/ll-host/src/lib.rs",
        "pub use ll_adapter as fast;\n\
         pub use ll_adapter::{Fast, Faster};\n\
         pub use ll_backend as kept;\n\
         pub use ll_core::Thing;\n\
         pub use ll_shared::Served;\n\
         pub use ll_moth::App;\n",
    );
    scratch.write("crates/ll-core/src/lib.rs", "pub use ll_adapter::Fast;\n");
    scratch.write("crates/unplaced/src/lib.rs", "pub use ll_core::Thing;\n");
    let names = ["ll-core", "ll-moth", "ll-host", "unplaced"];
    let workspace = scratch.workspace(packages(&scratch, &names));
    assert_eq!(
        said_by(Rule::Framework, findings(&HANDING, &workspace, &CARRIED)),
        [
            handed_by_the_framework("crates/ll-moth/src/lib.rs:1", "ll_core::Thing", "ll-core"),
            handed_by_the_framework(
                "crates/ll-moth/src/lib.rs:2",
                "ll_adapter::Fast",
                "ll-adapter"
            ),
            handed_by_the_framework("crates/ll-moth/src/own.rs:1", "ll_core::Deep", "ll-core"),
            handed_by_the_framework("crates/ll-moth/src/own.rs:1", "ll_core::More", "ll-core"),
            handed_by_the_framework(
                "crates/ll-moth/src/own.rs:2",
                "ll_shared::Served",
                "ll-shared"
            ),
            handed_by_the_framework("crates/ll-host/src/lib.rs:4", "ll_core::Thing", "ll-core"),
            handed_by_the_framework("crates/ll-host/src/lib.rs:6", "ll_moth::App", "ll-moth"),
        ],
        "a crate of the kit, or one the table does not place, is not asked"
    );
}

/// The names `text`'s signatures hold, as a file of a crate.
fn named_in(text: &str) -> BTreeSet<String> {
    let stream: TokenStream = text.parse().expect("the text is Rust");
    signatures(&items("src/lib.rs", &trees(stream)))
}

#[test]
fn a_signature_of_the_public_api_names_what_it_holds() {
    let text = "pub fn run(flow: Flow) -> Step { body(Hidden) }\n\
        pub fn bounded<T>(t: T) where path::Constrained: Bound2 { todo() }\n\
        fn private(kept: Private) -> Returned { todo() }\n\
        pub struct Open<T: Bound> { pub field: Field<A, B>, #[doc = \"x\"] pub(crate) shut: Shut, #[doc = \"y\"] pub other: Other, pub call: Map<fn() -> Ret, Value2>, pub after: After }\n\
        pub struct Pair(pub Left, Right);\n\
        pub struct Lone;\n\
        pub union Both { pub one: Unioned }\n\
        pub enum Kind { One(Inside) }\n\
        pub type Alias = Aliased;\n\
        pub const MOST: Most = Value;\n\
        pub static ALL: All = Every;\n\
        pub trait Port<P>: Super { fn ask(&self) -> Asked { done() } type Out: Bounded; }\n\
        impl Open<Generic> { pub fn open(&self) -> Opened { inner() } fn shut(&self) -> Closed { todo() } }\n\
        impl Convert<Source> for Pair { fn convert(&self) -> Converted { todo() } }\n\
        pub enum Marked { Mark }\n\
        impl Marked { pub fn kind(&self) -> Kinded { todo() } }\n\
        pub union Joined { pub joined: u8 }\n\
        impl Joined { pub fn both(&self) -> Bothered { todo() } }\n\
        pub type Named = u8;\n\
        impl Named { pub fn alias() -> Aliasing { todo() } }\n\
        pub trait Asking {}\n\
        impl dyn Asking { pub fn port(&self) -> Ported { todo() } }\n\
        impl Hidden { pub fn hidden(&self) -> Hid { todo() } }\n\
        struct Hidden;\n\
        enum Shut { Down(Downed) }\n\
        mod inner { pub fn deep() -> Deep { todo() } }\n\
        pub mod declared {}\n\
        pub use elsewhere::Used;\n";
    let named = named_in(text);
    for name in [
        "Flow",
        "Step",
        "path",
        "Constrained",
        "Bound2",
        "Bound",
        "Field",
        "A",
        "B",
        "Other",
        "Ret",
        "Value2",
        "After",
        "Left",
        "Unioned",
        "One",
        "Inside",
        "Aliased",
        "Most",
        "All",
        "Super",
        "Asked",
        "Bounded",
        "Generic",
        "Opened",
        "Source",
        "Converted",
        "Kinded",
        "Bothered",
        "Aliasing",
        "Ported",
        "Deep",
    ] {
        assert!(named.contains(name), "{name} is named");
    }
    for name in [
        "run",
        "bounded",
        "Hidden",
        "Private",
        "Returned",
        "field",
        "Shut",
        "shut",
        "Right",
        "Lone",
        "Both",
        "Kind",
        "Alias",
        "Value",
        "Every",
        "Port",
        "ask",
        "done",
        "Out",
        "Closed",
        "Hid",
        "Downed",
        "inner",
        "declared",
        "Used",
        "elsewhere",
    ] {
        assert!(!named.contains(name), "{name} is not named");
    }
}

#[test]
fn a_crate_of_the_kit_hands_on_once_only_what_its_signatures_name() {
    let scratch = Scratch::new("handed-kit");
    scratch.write(
        "crates/ll-core/src/lib.rs",
        "//! A crate.\n\
         \n\
         mod own;\n\
         \n\
         pub use own::Mine;\n\
         \n\
         // Handed on, as the crate's signatures name them.\n\
         /// The flow.\n\
         pub use ll_adapter::Flow;\n\
         pub use ll_adapter::{Step as Stepped, Unnamed, Plain as Renamed};\n\
         pub fn run(flow: Flow, plain: Plain) -> Stepped { todo() }\n\
         pub use ll_port::Boxed;\n\
         pub use ll_adapter as whole;\n\
         pub use ll_adapter::all::*;\n\
         pub use ll_adapter::Boxed;\n\
         #[cfg(test)]\n\
         pub use ll_adapter::Tested;\n\
         mod inline {\n\
             pub use ll_adapter::Flow as Again;\n\
         }\n",
    );
    scratch.write(
        "crates/ll-core/src/own.rs",
        "pub struct Mine;\npub fn mine(flow: Flow) {}\npub use ll_adapter::Flow;\n",
    );
    scratch.write(
        "crates/ll-adapter/src/lib.rs",
        "//! A crate.\npub use ll_core::Thing;\npub fn thing() -> Thing { todo() }\n",
    );
    scratch.write(
        "crates/ll-port/src/lib.rs",
        "//! The port.\n// Handed on.\npub use ll_core::Thing;\npub fn thing() -> Thing { todo() }\n",
    );
    scratch.write(
        "crates/ll-other/src/lib.rs",
        "pub fn thing() -> Thing { todo() }\npub use ll_core::Thing;\n",
    );
    scratch.write("crates/ll-moth/src/lib.rs", "pub use ll_core::Thing;\n");
    for name in ["ll-carrier", "ll-tool", "unplaced"] {
        scratch.write(
            &format!("crates/{name}/src/lib.rs"),
            "pub use ll_core::*;\n",
        );
    }
    let names = [
        "ll-core",
        "ll-adapter",
        "ll-port",
        "ll-other",
        "ll-moth",
        "ll-carrier",
        "ll-tool",
        "unplaced",
    ];
    let mut binary = scratch.package("ll-port");
    binary.library = None;
    let mut every = packages(&scratch, &names);
    every.push(binary);
    let workspace = scratch.workspace(every);
    let core = "crates/ll-core/src/lib.rs";
    let away = "away from the top level of lib.rs; list it there, with the rest the crate hands on of the components";
    let uncommented = "is the first of what the crate hands on of the components, with no `//` comment directly above it; say there once why they are handed on";
    let expected = [
        format!(
            "{core}:10: hands on `ll_adapter::Unnamed`, which no signature of the crate's public API names; a caller names it from `ll-adapter`, so that a type has one name"
        ),
        format!(
            "{core}:12: hands on `ll_port::Boxed`, which `port!` names in full; a caller names it from `ll-port`, so that it has one name"
        ),
        format!(
            "{core}:13: hands on all of `ll_adapter`; hand on only what the crate's own signatures name of `ll-adapter`, each by its name"
        ),
        format!(
            "{core}:14: hands on all of `ll_adapter::all`; hand on only what the crate's own signatures name of `ll-adapter`, each by its name"
        ),
        format!(
            "{core}:15: hands on `ll_adapter::Boxed`, which no signature of the crate's public API names; a caller names it from `ll-adapter`, so that a type has one name"
        ),
        format!("{core}:19: hands on `ll_adapter::Flow` of `ll-adapter` {away}"),
        format!("crates/ll-core/src/own.rs:3: hands on `ll_adapter::Flow` of `ll-adapter` {away}"),
        format!(
            "{core}:11: stands among what the crate hands on of the components; list those as one run in lib.rs, under the one comment that says why"
        ),
        format!("crates/ll-adapter/src/lib.rs:2: {uncommented}"),
        format!("crates/ll-other/src/lib.rs:2: {uncommented}"),
        format!("crates/ll-port/src/lib.rs:3: hands on `ll_core::Thing` of `ll-core` {away}"),
    ];
    assert_eq!(
        said_by(Rule::Handed, findings(&HANDING, &workspace, &CARRIED)),
        expected,
        "a carrier, tooling, the framework and a crate the table does not place are not asked"
    );
}
