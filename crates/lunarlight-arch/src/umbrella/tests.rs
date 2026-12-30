use std::collections::BTreeMap;
use std::path::PathBuf;

use super::*;
use crate::layout::{Reach, Role, Row};
use crate::workspace::Dependency;

const ROWS: &[Row<u8>] = &[
    Row::new("x-a", 0, Role::Core),
    Row::new("x-b", 1, Role::Core),
    Row::new("x-b-host", 1, Role::Adapter { of: "x-b" }),
    Row::new("x-fake", 1, Role::Core),
    Row::new("x-far", 1, Role::Core),
    Row::new("x", 2, Role::Host),
    // A core crate of the umbrella's own layer, which it does not carry.
    Row::new("x-peer", 2, Role::Core),
    Row::new("x-bind", 3, Role::Host),
    // A binding over `x-bind`, which carries through it.
    Row::new("x-over", 3, Role::Host),
    Row::new("x-tool", 4, Role::Tooling),
];

const TABLE: Table<u8> = Table {
    rows: ROWS,
    workspaces: &[],
    file: "table.rs",
    prefix: "x-",
    runtimes: &[] as &[Reach],
    allows: &[],
    framework: &[],
    refused: &[],
    dev_only: &["x-fake"],
    runs_fakes: &[],
    tested_with: &["x-fake"],
    optional_only: &[],
    unpublished: false,
    crate_only: &[],
    passed_over: &[],
};

const WHOLE: Carrier = Carrier {
    name: "x",
    whole: true,
};

const BINDING: Carrier = Carrier {
    name: "x-bind",
    whole: false,
};

const LAYERS: &[(u8, &str)] = &[(0, "base"), (1, "values")];

const CARRIERS: Carriers<u8> = Carriers {
    crates: &[WHOLE, BINDING],
    layers: LAYERS,
    across: &["problem"],
    native: &["x-b-host"],
    opt_in: &[],
};

const LIBRARY: &str = "//! Everything.\n#![forbid(unsafe_code)]\n\
#[cfg(feature = \"a\")]\npub use x_a as a;\n\
#[cfg(feature = \"b\")]\npub use x_b as b;\n\
#[cfg(all(feature = \"b-host\", not(target_family = \"wasm\")))]\npub use x_b_host as b_host;\n";

/// A directory of this test's own, removed when the test ends however it
/// ends.
struct Scratch(lunarlight_testkit::Scratch);

impl Scratch {
    fn new(name: &str) -> Self {
        let scratch = lunarlight_testkit::Scratch::new(&format!("lunarlight-arch-umbrella-{name}"))
            .expect("the directory is made");
        std::fs::create_dir_all(scratch.join("x/src")).expect("the directory is made");
        Self(scratch)
    }

    fn library(&self, text: &str) -> PathBuf {
        let path = self.0.join("x/src/lib.rs");
        std::fs::write(&path, text).expect("the file is written");
        path
    }
}

fn features(pairs: &[(&str, &[&str])]) -> BTreeMap<String, Vec<String>> {
    pairs
        .iter()
        .map(|(name, turns)| {
            (
                (*name).to_owned(),
                turns.iter().map(|turned| (*turned).to_owned()).collect(),
            )
        })
        .collect()
}

fn needs(name: &str, kind: Kind) -> Dependency {
    Dependency {
        name: name.to_owned(),
        kind,
        optional: true,
    }
}

fn member(name: &str, of: &str, declared: &[(&str, &[&str])]) -> Package {
    Package {
        name: name.to_owned(),
        workspace: PathBuf::from(of),
        features: features(declared),
        ..Package::default()
    }
}

/// The umbrella `x` as it should be, with its library at `library`.
fn umbrella(library: Option<PathBuf>) -> Package {
    Package {
        dependencies: vec![
            needs("x-a", Kind::Normal),
            needs("x-b", Kind::Normal),
            needs("x-b-host", Kind::Normal),
            needs("serde_json", Kind::Dev),
            needs("x-fake", Kind::Dev),
        ],
        library,
        ..member(
            "x",
            "/root",
            &[
                ("default", &["base", "values", "b-host", "b-extra"]),
                ("base", &["a"]),
                ("values", &["b"]),
                ("a", &["dep:x-a"]),
                ("b", &["dep:x-b"]),
                ("b-extra", &["b", "x-b?/extra"]),
                ("b-host", &["dep:x-b-host"]),
                ("problem", &["x-b?/problem", "x-b-host?/problem"]),
            ],
        )
    }
}

/// The binding `x-bind`, which carries `b` alone.
fn binding() -> Package {
    member(
        "x-bind",
        "/root/bind",
        &[
            ("default", &["values", "guard"]),
            ("values", &["b"]),
            ("b", &["dep:x-b", "dep:serde_json"]),
            ("guard", &[]),
        ],
    )
}

fn workspace(umbrella: Package, binding: Package) -> Workspace {
    Workspace {
        root: PathBuf::from("/root"),
        packages: vec![
            // A crate with a default, which the umbrella names without it.
            member("x-a", "/root", &[("default", &[])]),
            member("x-b", "/root", &[("problem", &[]), ("extra", &[])]),
            member("x-b-host", "/root", &[("problem", &[])]),
            member("x-fake", "/root", &[("problem", &[])]),
            member("x-far", "/root/far", &[("problem", &[])]),
            umbrella,
            binding,
            member("x-tool", "/root", &[]),
            member("x-peer", "/root", &[("problem", &[])]),
        ],
    }
}

fn found(umbrella: Package, binding: Package) -> Vec<String> {
    findings(&TABLE, &workspace(umbrella, binding), &CARRIERS).expect("the library is read")
}

#[test]
fn carriers_that_carry_what_they_say_are_held_to_nothing() {
    let scratch = Scratch::new("held");
    let library = scratch.library(LIBRARY);
    assert_eq!(found(umbrella(Some(library)), binding()), [] as [String; 0]);
}

#[test]
fn a_component_the_umbrella_leaves_out_is_named_in_every_list_it_is_missing_from() {
    let scratch = Scratch::new("left-out");
    let library = scratch.library("pub use x_b as b;\npub use x_b_host as b_host;\n");
    let mut left_out = umbrella(Some(library));
    left_out.dependencies.remove(0);
    left_out.features.remove("a");
    left_out.features.insert("base".to_owned(), Vec::new());
    assert_eq!(
        found(left_out, binding()),
        [
            "x has no feature `a` that turns x-a on; add `a = [\"dep:x-a\"]`",
            "x does not turn `a` on by default; everything it carries is in its default",
            "x's feature `base` does not turn `a` on, a core crate of its layer",
            "x does not re-export x-a; add `pub use x_a as a;` to x/src/lib.rs",
        ]
        .map(|sentence| sentence.replace("x/src/lib.rs", &scratch_label(&scratch)))
    );
}

/// How a message names the library in `scratch`, which is outside the
/// workspace's root.
fn scratch_label(scratch: &Scratch) -> String {
    scratch.0.join("x/src/lib.rs").display().to_string()
}

#[test]
fn a_feature_that_turns_on_something_else_is_named() {
    let scratch = Scratch::new("else");
    let library = scratch.library(LIBRARY);
    let mut other = umbrella(Some(library));
    other
        .features
        .insert("a".to_owned(), vec!["dep:x-b".to_owned()]);
    other.features.insert(
        "values".to_owned(),
        vec!["b".to_owned(), "b-host".to_owned(), "a".to_owned()],
    );
    other.features.insert(
        "default".to_owned(),
        vec!["base".to_owned(), "values".to_owned(), "b-extra".to_owned()],
    );
    assert_eq!(
        found(other, binding()),
        [
            "x has no feature `a` that turns x-a on; add `a = [\"dep:x-a\"]`",
            "x's feature `values` turns on `b-host`, which is not a core crate of the layer that it carries; a layer's feature turns on the layer's components alone",
            "x's feature `values` turns on `a`, which is not a core crate of the layer that it carries; a layer's feature turns on the layer's components alone",
        ],
        "`b-host` is still on by default, through `values`"
    );
}

#[test]
fn the_umbrella_names_nothing_but_the_components() {
    let scratch = Scratch::new("names");
    let library = scratch.library(LIBRARY);
    let mut more = umbrella(Some(library));
    for (name, kind) in [
        ("serde", Kind::Normal),
        ("cc", Kind::Build),
        ("x-fake", Kind::Normal),
        ("x-bind", Kind::Normal),
        ("x-tool", Kind::Normal),
        ("x-peer", Kind::Normal),
    ] {
        more.dependencies.push(needs(name, kind));
    }
    assert_eq!(
        found(more, binding()),
        ["serde", "cc", "x-fake", "x-bind", "x-tool", "x-peer"].map(|name| format!(
            "x names {name}, which is not a component; it names the components and nothing else"
        ))
    );
}

#[test]
fn a_feature_across_the_components_reaches_each_that_has_it() {
    let scratch = Scratch::new("across");
    let library = scratch.library(LIBRARY);
    let mut short = umbrella(Some(library.clone()));
    short
        .features
        .insert("problem".to_owned(), vec!["x-b?/problem".to_owned()]);
    assert_eq!(
        found(short, binding()),
        ["x's feature `problem` does not turn on `x-b-host?/problem`"]
    );
    let mut none = umbrella(Some(library));
    none.features.remove("problem");
    assert_eq!(
        found(none, binding()),
        [
            "x's feature `problem` does not turn on `x-b?/problem`",
            "x's feature `problem` does not turn on `x-b-host?/problem`",
        ]
    );
}

/// A component whose short name is the feature's is the component itself:
/// it does not turn its own feature on.
#[test]
fn a_feature_across_the_components_passes_over_the_component_of_its_name() {
    let scratch = Scratch::new("itself");
    let library = scratch.library(LIBRARY);
    let carriers = Carriers {
        across: &["b"],
        ..CARRIERS
    };
    let mut packages = workspace(umbrella(Some(library)), binding());
    for package in &mut packages.packages {
        if package.name == "x-b" {
            package.features.insert("b".to_owned(), Vec::new());
        }
    }
    assert_eq!(
        findings(&TABLE, &packages, &carriers).expect("the library is read"),
        [] as [String; 0]
    );
}

#[test]
fn a_component_that_is_not_re_exported_by_its_short_name_is_named() {
    let scratch = Scratch::new("exports");
    let library = scratch.library(
        "pub use x_a as b;\npub use x_b;\n// pub use x_b as b;\npub use x_b_host as b_host\n",
    );
    let label = scratch_label(&scratch);
    assert_eq!(
        found(umbrella(Some(library)), binding()),
        [
            format!("x does not re-export x-a; add `pub use x_a as a;` to {label}"),
            format!("x does not re-export x-b; add `pub use x_b as b;` to {label}"),
            format!("x does not re-export x-b-host; add `pub use x_b_host as b_host;` to {label}"),
        ]
    );
}

#[test]
fn a_library_that_is_not_rust_re_exports_nothing() {
    assert_eq!(re_exports("pub use x_a as a; \""), BTreeSet::new());
    assert_eq!(
        re_exports(
            "pub use x_a as a;\npub use crate::b as c;\npub use \"d\" as d;\npub(crate) use x_e as e;\nuse x_f as f;\n"
        ),
        BTreeSet::from([("x_a".to_owned(), "a".to_owned())])
    );
}

#[test]
fn an_umbrella_without_a_library_is_named_and_one_that_cannot_be_read_fails() {
    assert_eq!(
        found(umbrella(None), binding()),
        ["x has no library to re-export the components from"]
    );
    let missing = PathBuf::from("/nowhere/lunarlight-arch/umbrella/lib.rs");
    let failed = findings(
        &TABLE,
        &workspace(umbrella(Some(missing)), binding()),
        &CARRIERS,
    );
    assert!(matches!(failed, Err(ReadError::Io { .. })));
}

#[test]
fn a_binding_carries_the_components_it_has_a_feature_for() {
    let scratch = Scratch::new("binding");
    let library = scratch.library(LIBRARY);
    let mut wrong = binding();
    wrong
        .features
        .insert("default".to_owned(), vec!["guard".to_owned()]);
    wrong.features.insert("values".to_owned(), Vec::new());
    wrong
        .features
        .insert("a".to_owned(), vec!["dep:x-a".to_owned()]);
    wrong
        .features
        .insert("base".to_owned(), vec!["b".to_owned()]);
    assert_eq!(
        found(umbrella(Some(library.clone())), wrong),
        [
            "x-bind does not turn `a` on by default; everything it carries is in its default",
            "x-bind's feature `base` does not turn `a` on, a core crate of its layer",
            "x-bind does not turn `b` on by default; everything it carries is in its default",
            "x-bind's feature `values` does not turn `b` on, a core crate of its layer",
            "x-bind's feature `base` turns on `b`, which is not a core crate of the layer that it carries; a layer's feature turns on the layer's components alone",
        ],
        "a binding may name what it likes, but is held to the rest"
    );
    let mut no_layer = binding();
    no_layer.features.remove("values");
    no_layer
        .features
        .insert("default".to_owned(), vec!["b".to_owned()]);
    assert_eq!(
        found(umbrella(Some(library)), no_layer),
        ["x-bind's feature `values` does not turn `b` on, a core crate of its layer"]
    );
}

#[test]
fn a_whole_carrier_has_a_part_for_every_feature_a_component_s_crate_makes_optional() {
    /// What the rules find of `umbrella` where `x-b` declares `declared`
    /// too.
    fn judged(umbrella: Package, declared: &[(&str, &[&str])]) -> Vec<String> {
        let mut tree = workspace(umbrella, binding());
        for package in &mut tree.packages {
            if package.name == "x-b" {
                package.features.extend(features(declared));
            }
        }
        findings(&TABLE, &tree, &CARRIERS).expect("the library is read")
    }
    let scratch = Scratch::new("every-part");
    let library = scratch.library(LIBRARY);
    let mut partless = umbrella(Some(library.clone()));
    partless.features.remove("b-extra");
    partless.features.insert(
        "default".to_owned(),
        vec!["base".to_owned(), "values".to_owned(), "b-host".to_owned()],
    );
    assert_eq!(
        judged(partless, &[]),
        [
            "x has no feature `b-extra` for the feature `extra` of x-b; add `b-extra = [\"b\", \"x-b?/extra\"]` and turn it on by default"
        ],
        "the binding carries `b` without the part, and is held to no part it does not name"
    );
    // Its default and its fakes are no parts, and neither is `problem`,
    // which reaches across the components.
    assert_eq!(
        judged(
            umbrella(Some(library.clone())),
            &[("default", &["extra"]), ("testing", &[])]
        ),
        [] as [String; 0]
    );
    assert_eq!(
        judged(umbrella(Some(library)), &[("host", &[])]),
        [
            "x-b's feature `host` would be the part `b-host` of x, which is the name of x-b-host; rename the feature"
        ]
    );
}

#[test]
fn a_part_a_build_asks_for_by_name_is_had_and_left_out_of_the_default() {
    /// What the rules find of `umbrella` where `x-b` declares `weak` too,
    /// a part a build asks for by name.
    fn judged(umbrella: Package) -> Vec<String> {
        let carriers = Carriers {
            opt_in: &["weak"],
            ..CARRIERS
        };
        let mut tree = workspace(umbrella, binding());
        for package in &mut tree.packages {
            if package.name == "x-b" {
                package.features.extend(features(&[("weak", &[])]));
            }
        }
        findings(&TABLE, &tree, &carriers).expect("the library is read")
    }
    let scratch = Scratch::new("opt-in");
    let library = scratch.library(LIBRARY);
    let weak = || -> Vec<String> { vec!["b".to_owned(), "x-b?/weak".to_owned()] };
    let mut kept_out = umbrella(Some(library.clone()));
    kept_out.features.insert("b-weak".to_owned(), weak());
    assert_eq!(judged(kept_out.clone()), [] as [String; 0]);
    let mut asked = kept_out;
    asked
        .features
        .entry("default".to_owned())
        .or_default()
        .push("b-weak".to_owned());
    assert_eq!(
        judged(asked),
        [
            "x turns `b-weak` on by default; `weak` is a part a build asks for by name, so it stays out of the default"
        ]
    );
    assert_eq!(
        judged(umbrella(Some(library))),
        [
            "x has no feature `b-weak` for the feature `weak` of x-b; add `b-weak = [\"b\", \"x-b?/weak\"]` and leave it out of the default, as a part a build asks for by name"
        ]
    );
}

/// The binding with the feature `feature`, turning on `turns`, and in its
/// default where `default` says so.
fn with_part(feature: &str, turns: &[&str], default: bool) -> Package {
    let mut parted = binding();
    parted.features.insert(
        feature.to_owned(),
        turns.iter().map(|turned| (*turned).to_owned()).collect(),
    );
    if default {
        parted
            .features
            .entry("default".to_owned())
            .or_default()
            .push(feature.to_owned());
    }
    parted
}

#[test]
fn a_part_of_a_component_is_a_feature_of_its_crate_turned_on_with_it_by_default() {
    let scratch = Scratch::new("parts");
    let library = scratch.library(LIBRARY);
    let carried = |binding: Package| found(umbrella(Some(library.clone())), binding);
    for turns in [["b", "x-b/extra"], ["b", "x-b?/extra"]] {
        assert_eq!(
            carried(with_part("b-extra", &turns, true)),
            [] as [String; 0]
        );
    }
    assert_eq!(
        carried(with_part("b-other", &["b", "x-b/other"], true)),
        [
            "x-bind's feature `b-other` is named as a part of x-b, which has no feature `other`; a feature under a component's name turns on a feature of its crate"
        ]
    );
    let turned = "x-bind's feature `b-extra` does not turn on `b` and `x-b/extra`, the component and the part it is named after";
    assert_eq!(
        carried(with_part("b-extra", &["x-b/extra"], true)),
        [turned]
    );
    assert_eq!(carried(with_part("b-extra", &["b"], true)), [turned]);
    assert_eq!(
        carried(with_part("b-extra", &["b", "x-b/extra"], false)),
        ["x-bind does not turn `b-extra` on by default; everything it carries is in its default"]
    );
    // A feature named after no component it carries is its own, as `guard`
    // is, and a component of its own name is a component and no part.
    assert_eq!(carried(with_part("a-extra", &[], false)), [] as [String; 0]);
    assert_eq!(
        carried(with_part("b-host", &[], false)),
        [
            "x-bind has no feature `b-host` that turns x-b-host on; add `b-host = [\"dep:x-b-host\"]`",
            "x-bind does not turn `b-host` on by default; everything it carries is in its default",
        ]
    );
}

/// The binding `x-over`, which carries `b` and its part through `x-bind`,
/// with its feature `b` turning on `b`.
fn over(b: &[&str]) -> Package {
    member(
        "x-over",
        "/root/over",
        &[
            ("default", &["values", "b-extra"]),
            ("values", &["b"]),
            ("b", b),
            ("b-extra", &["b", "x-bind?/b-extra"]),
        ],
    )
}

#[test]
fn a_binding_carries_a_component_through_a_carrier_it_names() {
    let scratch = Scratch::new("over");
    let library = scratch.library(LIBRARY);
    let carriers = Carriers {
        crates: &[
            WHOLE,
            BINDING,
            Carrier {
                name: "x-over",
                whole: false,
            },
        ],
        ..CARRIERS
    };
    let found = |b: &[&str]| {
        let mut packages = workspace(
            umbrella(Some(library.clone())),
            with_part("b-extra", &["b", "x-b/extra"], true),
        );
        packages.packages.push(over(b));
        findings(&TABLE, &packages, &carriers).expect("the library is read")
    };
    assert_eq!(found(&["x-bind/b"]), [] as [String; 0]);
    let missing = [
        "x-over has no feature `b` that turns x-b on; add `b = [\"dep:x-b\"]`",
        "x-over's feature `b-extra` does not turn on `b` and `x-b/extra`, the component and the part it is named after",
    ];
    // A feature of the carrier beneath that turns on something else, and a
    // crate beneath that carries nothing, reach nothing.
    assert_eq!(found(&["x-bind/guard"]), missing[..1]);
    // A crate beneath that carries nothing turns no carrier on, so the
    // part's weak `x-bind?/b-extra` reaches nothing either.
    assert_eq!(found(&["x-b-host/b"]), missing);
    // The weak form turns the carrier beneath on in no build: with only it,
    // `--no-default-features --features b` leaves `x-bind` off, and so
    // carries nothing. It reaches the carrier's feature where something
    // else the feature turns on turns the carrier on.
    assert_eq!(found(&["x-bind?/b"]), missing);
    assert_eq!(found(&["x-bind?/b", "x-bind?/guard"]), missing);
    assert_eq!(found(&["dep:x-bind", "x-bind?/b"]), [] as [String; 0]);
    assert_eq!(found(&["x-bind", "x-bind?/b"]), [] as [String; 0]);
    assert_eq!(found(&["x-bind?/b", "x-bind/guard"]), [] as [String; 0]);
    // A crate that is no carrier is not read through, whatever its feature
    // turns on.
    let mut packages = workspace(
        umbrella(Some(library.clone())),
        with_part("b-extra", &["b", "x-b/extra"], true),
    );
    packages
        .packages
        .iter_mut()
        .find(|package| package.name == "x-tool")
        .expect("x-tool is in the workspace")
        .features = features(&[("b", &["dep:x-b"])]);
    packages.packages.push(over(&["x-tool/b"]));
    assert_eq!(
        findings(&TABLE, &packages, &carriers).expect("the library is read"),
        missing
    );
    let mut own = over(&["x-bind/b"]);
    own.features
        .insert("b-extra".to_owned(), vec!["x-bind/b-extra".to_owned()]);
    let mut packages = workspace(
        umbrella(Some(library.clone())),
        with_part("b-extra", &["b", "x-b/extra"], true),
    );
    packages.packages.push(own);
    assert_eq!(
        findings(&TABLE, &packages, &carriers).expect("the library is read"),
        missing[1..],
        "the component is a feature of its own, which the part turns on"
    );
}

#[test]
fn a_core_crate_in_a_layer_with_no_feature_is_named() {
    let scratch = Scratch::new("layerless");
    let library = scratch.library(LIBRARY);
    let carriers = Carriers {
        layers: &[(0, "base")],
        ..CARRIERS
    };
    let mut umbrella = umbrella(Some(library));
    umbrella.features.remove("values");
    umbrella.features.insert(
        "default".to_owned(),
        vec![
            "base".to_owned(),
            "b".to_owned(),
            "b-host".to_owned(),
            "b-extra".to_owned(),
        ],
    );
    assert_eq!(
        findings(&TABLE, &workspace(umbrella, binding()), &carriers).expect("the library is read"),
        ["x-b is in a layer with no feature of its own; name one in table.rs"; 2]
    );
}

#[test]
fn a_carrier_that_is_not_placed_or_not_there_is_named() {
    let carriers = Carriers {
        crates: &[Carrier {
            name: "x-gone",
            whole: true,
        }],
        ..CARRIERS
    };
    let sentence = "x-gone carries components, and is not a placed crate of the workspace; give it a row in table.rs, or take it out of the carriers there";
    assert_eq!(
        findings(&TABLE, &workspace(umbrella(None), binding()), &carriers)
            .expect("nothing is read"),
        [sentence]
    );
    let mut unplaced = workspace(umbrella(None), binding());
    unplaced.packages.push(member("x-gone", "/root", &[]));
    assert_eq!(
        findings(&TABLE, &unplaced, &carriers).expect("nothing is read"),
        [sentence]
    );
}

#[test]
fn the_default_is_every_feature_it_reaches_through_features() {
    let package = member(
        "x",
        "/root",
        &[
            ("default", &["one", "dep:x-a", "x-b/two", "x-b?/three"]),
            ("one", &["four", "default"]),
            ("four", &["one"]),
            ("five", &[]),
        ],
    );
    assert_eq!(
        default_features(&package),
        BTreeSet::from(["default", "one", "four"])
    );
    assert_eq!(
        default_features(&member("x", "/root", &[])),
        BTreeSet::from(["default"])
    );
}

/// [`ROWS`] with a framework's core crate in a layer of its own between the
/// components and the umbrella, as Moth's crates stand.
const FRAMED_ROWS: &[Row<u8>] = &[
    Row::new("x-a", 0, Role::Core),
    Row::new("x-b", 2, Role::Core),
    Row::new("x-b-host", 2, Role::Adapter { of: "x-b" }),
    Row::new("x-fake", 2, Role::Core),
    Row::new("x-far", 2, Role::Core),
    Row::new("x-frame", 3, Role::Core),
    Row::new("x", 4, Role::Host),
    Row::new("x-peer", 4, Role::Core),
    Row::new("x-bind", 6, Role::Host),
    Row::new("x-over", 6, Role::Host),
    Row::new("x-tool", 8, Role::Tooling),
];

#[test]
fn a_crate_of_the_framework_is_no_component_a_carrier_carries() {
    let scratch = Scratch::new("framed");
    let library = scratch.library(LIBRARY);
    let carriers = Carriers {
        layers: &[(0, "base"), (2, "values")],
        ..CARRIERS
    };
    let mut workspace = workspace(umbrella(Some(library)), binding());
    workspace.packages.push(member("x-frame", "/root", &[]));
    let framed = Table {
        rows: FRAMED_ROWS,
        framework: &[3],
        ..TABLE
    };
    assert_eq!(
        findings(&framed, &workspace, &carriers).expect("the library is read"),
        [] as [String; 0]
    );
    let unframed = Table {
        framework: &[],
        ..framed
    };
    assert_eq!(
        findings(&unframed, &workspace, &carriers).expect("the library is read"),
        [
            "x has no feature `frame` that turns x-frame on; add `frame = [\"dep:x-frame\"]`",
            "x does not turn `frame` on by default; everything it carries is in its default",
            "x-frame is in a layer with no feature of its own; name one in table.rs",
            "x does not re-export x-frame; add `pub use x_frame as frame;` to x/src/lib.rs",
        ]
        .map(|sentence| sentence.replace("x/src/lib.rs", &scratch_label(&scratch))),
        "without the framework, the umbrella would be asked to carry it"
    );
}

/// [`ROWS`] with `x-b-host` a backend of `x-b`, and a host crate beside
/// them that reaches its host for itself.
const BACKED_ROWS: &[Row<u8>] = &[
    Row::new("x-a", 0, Role::Core),
    Row::new("x-b", 1, Role::Core),
    Row::new("x-b-host", 1, Role::Backend { of: "x-b" }),
    Row::new("x-fake", 1, Role::Core),
    Row::new("x-far", 1, Role::Core),
    Row::new("x-hosted", 1, Role::Host),
    Row::new("x", 2, Role::Host),
    Row::new("x-peer", 2, Role::Core),
    Row::new("x-bind", 3, Role::Host),
    Row::new("x-over", 3, Role::Host),
    Row::new("x-tool", 4, Role::Tooling),
];

#[test]
fn a_backend_is_in_its_layer_s_feature_and_a_host_crate_is_carried_by_none() {
    let scratch = Scratch::new("backed");
    let library = scratch.library(LIBRARY);
    let backed = Table {
        rows: BACKED_ROWS,
        ..TABLE
    };
    let judged = |umbrella: Package| {
        let mut tree = workspace(umbrella, binding());
        tree.packages.push(member("x-hosted", "/root", &[]));
        findings(&backed, &tree, &CARRIERS).expect("the library is read")
    };
    assert_eq!(
        judged(umbrella(Some(library.clone()))),
        ["x's feature `values` does not turn `b-host` on, a core crate of its layer"],
        "a backend is built with its layer's core crates, for wasm32 too"
    );
    let mut layered = umbrella(Some(library));
    layered.features.insert(
        "values".to_owned(),
        vec!["b".to_owned(), "b-host".to_owned()],
    );
    assert_eq!(judged(layered.clone()), [] as [String; 0]);
    layered.dependencies.push(needs("x-hosted", Kind::Normal));
    assert_eq!(
        judged(layered),
        ["x names x-hosted, which is not a component; it names the components and nothing else"]
    );
}

#[test]
fn a_name_off_wasm32_that_is_no_component_carried_is_named() {
    let scratch = Scratch::new("native");
    let library = scratch.library(LIBRARY);
    let carriers = Carriers {
        native: &["x-b-host", "x-gone", "x-fake"],
        ..CARRIERS
    };
    assert_eq!(
        findings(
            &TABLE,
            &workspace(umbrella(Some(library)), binding()),
            &carriers
        )
        .expect("the library is read"),
        ["x-gone", "x-fake"].map(|name| format!(
            "{name} is named off wasm32 alone in table.rs, and is no component x carries; take it out of that list"
        ))
    );
}

/// What `lunarlight-arch umbrella --write` writes below its line in the
/// manifest of the umbrella `x`.
const MANIFEST_BELOW: &str = r#"
[features]
default = [
  "base",
  "values",
  "b-host",
  "b-extra",
]
base = ["a"]
values = ["b"]
problem = [
  "x-b?/problem",
  "x-b-host?/problem",
]
a = ["dep:x-a"]
b = ["dep:x-b"]
b-extra = [
  "b",
  "x-b?/extra",
]
b-host = ["dep:x-b-host"]

[dependencies]
x-a = { workspace = true, optional = true, default-features = false }
x-b = { workspace = true, optional = true }

# The components that reach a runtime or a C library no wasm32 target has,
# named off wasm32 alone, so the default builds on every target.
[target.'cfg(not(target_family = "wasm"))'.dependencies]
x-b-host = { workspace = true, optional = true }
"#;

/// What it writes below its line in the library of the umbrella `x`.
const LIBRARY_BELOW: &str = r#"
#[cfg(feature = "a")]
pub use x_a as a;

#[cfg(feature = "b")]
pub use x_b as b;

#[cfg(all(feature = "b-host", not(target_family = "wasm")))]
pub use x_b_host as b_host;
"#;

/// What the manifest of the umbrella `x` keeps of its own.
const PACKAGE: &str = "[package]\nname = \"x\"\n\n# Its features.\n";

/// What its library keeps of its own.
const DOC: &str = "//! Everything.\n#![forbid(unsafe_code)]\n\n";

/// The workspace of the umbrella `x` at `scratch`, its manifest `manifest`
/// and its library `library` there.
fn written_at(scratch: &Scratch, manifest: &str, library: &str) -> Workspace {
    let mut carrier = umbrella(Some(scratch.library(library)));
    carrier.directory = scratch.0.join("x");
    scratch
        .0
        .write("x/Cargo.toml", manifest)
        .expect("the manifest is written");
    Workspace {
        root: scratch.0.to_path_buf(),
        ..workspace(carrier, binding())
    }
}

fn as_written(own: &str, mark: &str, below: &str) -> String {
    format!("{own}{mark}\n{below}")
}

#[test]
fn the_umbrella_s_lists_are_written_from_the_table_below_what_it_keeps() {
    let scratch = Scratch::new("written");
    let manifest = as_written(PACKAGE, written::MANIFEST, MANIFEST_BELOW);
    let library = as_written(DOC, written::LIBRARY, LIBRARY_BELOW);
    let tree = written_at(&scratch, &manifest, &library);
    assert_eq!(
        written::stale(&TABLE, &tree, &CARRIERS).expect("the files are read"),
        Vec::new(),
        "the binding, which is not whole, has no file written either"
    );
    assert!(written::check(&TABLE, &tree, &CARRIERS).is_ok());
    assert_eq!(
        written::findings(&TABLE, &tree, &CARRIERS).expect("the files are read"),
        [] as [String; 0]
    );

    // A list edited by hand, and a library without the line, which keeps
    // all it has and is written below it.
    let edited = manifest.replace("b-extra = [", "b-extra = [\n  \"a\",");
    let tree = written_at(&scratch, &edited, DOC);
    let files = ["x/Cargo.toml", "x/src/lib.rs"];
    assert_eq!(
        written::findings(&TABLE, &tree, &CARRIERS).expect("the files are read"),
        files.map(|file| format!(
            "{file} is not what the table and the components' manifests write; write it again with `cargo run -p lunarlight-arch -- umbrella --write`"
        ))
    );
    assert_eq!(
        written::check(&TABLE, &tree, &CARRIERS).map_err(|error| error.to_string()),
        Err(
            "not what `lunarlight-arch umbrella --write` writes: x/Cargo.toml, x/src/lib.rs"
                .to_owned()
        )
    );
    assert_eq!(
        written::write(&TABLE, &tree, &CARRIERS).map_err(|error| error.to_string()),
        Ok(files.map(str::to_owned).to_vec())
    );
    let read = |file: &str| std::fs::read_to_string(scratch.0.join(file)).expect("it is read");
    assert_eq!(read("x/Cargo.toml"), manifest);
    assert_eq!(read("x/src/lib.rs"), library);
    assert_eq!(
        written::write(&TABLE, &tree, &CARRIERS).map_err(|error| error.to_string()),
        Ok(Vec::new())
    );
}

#[test]
fn an_umbrella_without_a_library_has_its_manifest_written_alone() {
    let scratch = Scratch::new("manifest-alone");
    let mut tree = written_at(
        &scratch,
        &as_written(PACKAGE, written::MANIFEST, MANIFEST_BELOW),
        DOC,
    );
    for package in &mut tree.packages {
        if package.name == "x" {
            package.library = None;
        }
    }
    assert_eq!(
        written::stale(&TABLE, &tree, &CARRIERS).expect("the manifest is read"),
        Vec::new()
    );
    let unplaced = Carriers {
        crates: &[Carrier {
            name: "x-gone",
            whole: true,
        }],
        ..CARRIERS
    };
    assert_eq!(
        written::stale(&TABLE, &tree, &unplaced).expect("nothing is read"),
        Vec::new(),
        "a carrier that is no placed crate is named by the rule, and has nothing written"
    );
}

#[test]
fn a_file_of_the_umbrella_that_cannot_be_read_or_written_is_named() {
    let scratch = Scratch::new("unwritten");
    let manifest = as_written(PACKAGE, written::MANIFEST, MANIFEST_BELOW);
    let mut tree = written_at(&scratch, &manifest, DOC);
    let path = scratch.0.join("x/src/lib.rs");
    let mut permissions = std::fs::metadata(&path)
        .expect("the file is there")
        .permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(&path, permissions).expect("the file is made read-only");
    let error = written::write(&TABLE, &tree, &CARRIERS).expect_err("it cannot be written");
    assert!(
        error
            .to_string()
            .starts_with(&format!("{} could not be written: ", path.display()))
    );
    assert!(matches!(error, written::Error::Write { .. }));

    for package in &mut tree.packages {
        if package.name == "x" {
            package.directory = scratch.0.join("nowhere");
        }
    }
    let read = format!(
        "{} could not be read: ",
        scratch.0.join("nowhere/Cargo.toml").display()
    );
    assert!(matches!(
        written::stale(&TABLE, &tree, &CARRIERS),
        Err(ReadError::Io { .. })
    ));
    assert!(matches!(
        written::check(&TABLE, &tree, &CARRIERS),
        Err(written::Error::Read(_))
    ));
    let error = written::write(&TABLE, &tree, &CARRIERS).expect_err("it is not there");
    assert!(error.to_string().starts_with(&read));
    assert!(matches!(
        written::findings(&TABLE, &tree, &CARRIERS),
        Err(ReadError::Io { .. })
    ));
}

#[test]
fn what_was_written_is_said_a_file_to_a_line_or_that_none_was() {
    assert_eq!(
        written::said(&["x/Cargo.toml".to_owned(), "x/src/lib.rs".to_owned()]),
        "x/Cargo.toml\nx/src/lib.rs\n"
    );
    assert_eq!(
        written::said(&[]),
        "nothing to write: every whole carrier's manifest and library are as written\n"
    );
}

/// [`ROWS`] with the adapter of `x-b` before it, so the table's order is
/// not the order of the short names.
const SHUFFLED_ROWS: &[Row<u8>] = &[
    Row::new("x-a", 0, Role::Core),
    Row::new("x-b-host", 1, Role::Adapter { of: "x-b" }),
    Row::new("x-b", 1, Role::Core),
    Row::new("x-fake", 1, Role::Core),
    Row::new("x-far", 1, Role::Core),
    Row::new("x", 2, Role::Host),
    Row::new("x-peer", 2, Role::Core),
    Row::new("x-bind", 3, Role::Host),
    Row::new("x-over", 3, Role::Host),
    Row::new("x-tool", 4, Role::Tooling),
];

#[test]
fn the_lists_are_written_by_short_name_and_a_component_reaches_not_itself() {
    let scratch = Scratch::new("shuffled");
    let manifest = as_written(PACKAGE, written::MANIFEST, MANIFEST_BELOW);
    let library = as_written(DOC, written::LIBRARY, LIBRARY_BELOW);
    let shuffled = Table {
        rows: SHUFFLED_ROWS,
        ..TABLE
    };
    let tree = written_at(&scratch, &manifest, &library);
    assert_eq!(
        written::stale(&shuffled, &tree, &CARRIERS).expect("the files are read"),
        Vec::new()
    );

    // `b` is a feature that reaches across, and the component of that name
    // declares it: its feature turns on its crate and no feature of it.
    let carriers = Carriers {
        across: &["problem", "b"],
        ..CARRIERS
    };
    let mut tree = written_at(&scratch, PACKAGE, DOC);
    for package in &mut tree.packages {
        if package.name == "x-b" {
            package.features.insert("b".to_owned(), Vec::new());
        }
    }
    let stale = written::stale(&shuffled, &tree, &carriers).expect("the files are read");
    let written = stale
        .first()
        .map(|(_, text)| text.as_str())
        .unwrap_or_default();
    assert!(written.contains("\nb = [\"dep:x-b\"]\n"), "{written}");
}
