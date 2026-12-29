//! A framework over another workspace's table: nothing outside it names
//! it, it names what is below it, and its own rows' lists stand in place
//! of its layers'.

use super::*;

/// A table of another workspace with a framework over it: `frame`, its
/// core, which keeps a list of its own with no runtime on it, and
/// `frame-host`, whose list names its runtime, between the workspace's
/// work and its binary. `kept` is a core crate of the lowest layer that
/// keeps a list of its own in place of its layer's.
const FRAMED: Table<Tier> = Table {
    rows: &[
        Row::new("model", Tier::Model, Role::Core),
        Row {
            outside: Some(&["regex"]),
            ..Row::new("kept", Tier::Model, Role::Core)
        },
        Row::new("work", Tier::Work, Role::Host),
        Row {
            outside: Some(&["http"]),
            ..Row::new("frame", Tier::Frame, Role::Core)
        },
        Row {
            outside: Some(&["http", "tokio"]),
            ..Row::new("frame-host", Tier::FrameHost, Role::Host)
        },
        Row::new("cli", Tier::Binary, Role::Host),
    ],
    framework: &[Tier::Frame, Tier::FrameHost],
    file: "crates/arch/src/framed.rs",
    ..FOREIGN
};

fn framed(edges: &[(&str, Dependency)]) -> Workspace {
    members(&FRAMED, edges)
}

fn unlisted(from: &str, to: &str) -> Violation {
    Violation::Unlisted {
        from: from.to_owned(),
        to: to.to_owned(),
        table: "crates/arch/src/framed.rs",
    }
}

#[test]
fn nothing_outside_a_framework_names_a_crate_of_it() {
    for from in ["model", "work", "cli"] {
        for to in ["frame", "frame-host"] {
            for kind in [Kind::Normal, Kind::Dev, Kind::Build] {
                let workspace = framed(&[(from, dependency(to, kind))]);
                assert_eq!(
                    violations(&FRAMED, &workspace),
                    [Violation::Framework {
                        from: from.to_owned(),
                        to: to.to_owned(),
                    }],
                    "{from} -> {to} as {kind}"
                );
            }
        }
    }
}

#[test]
fn a_framework_names_what_is_below_it_and_its_own_lower_crates() {
    let workspace = framed(&[
        ("frame", dependency("model", Kind::Normal)),
        ("frame", dependency("kept", Kind::Normal)),
        ("frame", dependency("work", Kind::Dev)),
        ("frame-host", dependency("frame", Kind::Normal)),
        ("frame-host", dependency("model", Kind::Normal)),
        ("frame-host", dependency("work", Kind::Normal)),
    ]);
    assert_eq!(violations(&FRAMED, &workspace), []);
}

#[test]
fn a_core_crate_of_a_framework_names_a_host_below_it_for_its_tests_alone() {
    for kind in [Kind::Normal, Kind::Build] {
        let workspace = framed(&[("frame", dependency("work", kind))]);
        assert_eq!(
            violations(&FRAMED, &workspace),
            [Violation::Host {
                from: "frame".to_owned(),
                to: "work".to_owned(),
                kind,
            }],
            "{kind}"
        );
    }
}

#[test]
fn a_framework_names_nothing_above_it() {
    let workspace = framed(&[
        ("frame", dependency("cli", Kind::Normal)),
        ("frame", dependency("frame-host", Kind::Normal)),
    ]);
    assert_eq!(
        violations(&FRAMED, &workspace),
        [upward("frame", "cli"), upward("frame", "frame-host")]
    );
}

#[test]
fn a_row_s_own_list_holds_its_crate_whatever_its_role() {
    let listed = framed(&[
        ("frame", dependency("http", Kind::Normal)),
        ("frame-host", dependency("http", Kind::Normal)),
        ("frame-host", dependency("tokio", Kind::Normal)),
        ("kept", dependency("regex", Kind::Build)),
    ]);
    assert_eq!(violations(&FRAMED, &listed), []);
    for kind in [Kind::Normal, Kind::Build] {
        let left_out = framed(&[
            ("frame", dependency("tokio", kind)),
            ("frame-host", dependency("hyper", kind)),
        ]);
        assert_eq!(
            violations(&FRAMED, &left_out),
            [unlisted("frame", "tokio"), unlisted("frame-host", "hyper")],
            "{kind}"
        );
    }
    let optional = Dependency {
        optional: true,
        ..dependency("hyper", Kind::Normal)
    };
    assert_eq!(
        violations(&FRAMED, &framed(&[("frame-host", optional)])),
        [unlisted("frame-host", "hyper")],
        "a feature that is off by default is still what the crate may bring"
    );
    let tested = framed(&[
        ("frame", dependency("hyper", Kind::Dev)),
        ("frame-host", dependency("hyper", Kind::Dev)),
    ]);
    assert_eq!(violations(&FRAMED, &tested), [], "its tests may name any");
}

#[test]
fn a_row_s_own_list_stands_in_place_of_its_layer_s() {
    // `serde` is on the list of the lowest layer, and `kept` keeps its own.
    let workspace = framed(&[
        ("model", dependency("serde", Kind::Normal)),
        ("kept", dependency("serde", Kind::Normal)),
        ("model", dependency("regex", Kind::Normal)),
    ]);
    assert_eq!(
        violations(&FRAMED, &workspace),
        [
            Violation::Outside {
                from: "model".to_owned(),
                to: "regex".to_owned(),
                table: "crates/arch/src/framed.rs",
            },
            unlisted("kept", "serde"),
        ]
    );
}

#[test]
fn a_framework_s_core_reaches_no_runtime_and_its_host_may() {
    let mut workspace = framed(&[]);
    let chain = vec!["some-client".to_owned(), "tokio".to_owned()];
    for package in &mut workspace.packages {
        package.reaches.insert("tokio".to_owned(), chain.clone());
    }
    let runtime = |from: &str| Violation::Runtime {
        from: from.to_owned(),
        what: "an async runtime",
        chain: chain.clone(),
    };
    assert_eq!(
        violations(&FRAMED, &workspace),
        [runtime("model"), runtime("kept"), runtime("frame")]
    );
}
