use super::*;
use crate::layout::{Allows, Reach, Row};
use crate::table::{self, CASSETTE, PROBLEM, RUNTIMES, TABLE, TESTKIT};

/// The real table's crates, with no edge between them.
fn placed() -> Workspace {
    Workspace {
        root: "/workspace".into(),
        packages: table::COMPONENTS
            .iter()
            .map(|row| Package {
                name: row.name.to_owned(),
                ..Package::default()
            })
            .collect(),
    }
}

fn dependency(name: &str, kind: Kind) -> Dependency {
    Dependency {
        name: name.to_owned(),
        kind,
        optional: false,
    }
}

/// The placed workspace with one more dependency on `from`.
fn with(from: &str, dependency: Dependency) -> Workspace {
    let mut workspace = placed();
    let package = workspace
        .packages
        .iter_mut()
        .find(|package| package.name == from)
        .expect("the crate is in the table");
    package.dependencies.push(dependency);
    workspace
}

fn upward(from: &str, to: &str) -> Violation {
    Violation::Upward {
        from: from.to_owned(),
        to: to.to_owned(),
    }
}

fn sideways(from: &str, to: &str) -> Violation {
    Violation::Sideways {
        from: from.to_owned(),
        to: to.to_owned(),
    }
}

#[test]
fn a_workspace_with_no_edges_breaks_nothing() {
    assert_eq!(violations(&TABLE, &placed()), []);
}

#[test]
fn a_lower_layer_may_be_named() {
    let workspace = with(
        "lunarlight-http",
        dependency("lunarlight-secret", Kind::Normal),
    );
    assert_eq!(violations(&TABLE, &workspace), []);
    let workspace = with(
        "lunarlight-cassette",
        dependency("lunarlight-redact", Kind::Normal),
    );
    assert_eq!(violations(&TABLE, &workspace), []);
}

#[test]
fn a_higher_layer_may_not() {
    let workspace = with(
        "lunarlight-secret",
        dependency("lunarlight-http", Kind::Normal),
    );
    assert_eq!(
        violations(&TABLE, &workspace),
        [upward("lunarlight-secret", "lunarlight-http")]
    );
}

#[test]
fn a_higher_layer_may_not_be_named_by_a_test_or_a_build_script_either() {
    for kind in [Kind::Dev, Kind::Build] {
        let workspace = with("lunarlight-redact", dependency("lunarlight-egress", kind));
        assert_eq!(
            violations(&TABLE, &workspace),
            [upward("lunarlight-redact", "lunarlight-egress")]
        );
    }
}

#[test]
fn a_crate_of_the_same_layer_may_not_be_named() {
    let workspace = with(
        "lunarlight-redact",
        dependency("lunarlight-webhook", Kind::Normal),
    );
    assert_eq!(
        violations(&TABLE, &workspace),
        [sideways("lunarlight-redact", "lunarlight-webhook")]
    );
}

#[test]
fn an_adapter_may_name_the_component_it_adapts_and_no_other_sibling() {
    let adapter = "lunarlight-egress-reqwest";
    let workspace = with(adapter, dependency("lunarlight-egress", Kind::Normal));
    assert_eq!(violations(&TABLE, &workspace), []);
    let workspace = with(adapter, dependency("lunarlight-egress-spin", Kind::Normal));
    assert_eq!(
        violations(&TABLE, &workspace),
        [sideways(adapter, "lunarlight-egress-spin")]
    );
    let workspace = with("lunarlight-egress", dependency(adapter, Kind::Normal));
    assert_eq!(
        violations(&TABLE, &workspace),
        [sideways("lunarlight-egress", adapter)]
    );
}

#[test]
fn http_may_name_problem_behind_a_feature_and_problem_may_not_name_http() {
    let optional = Dependency {
        optional: true,
        ..dependency(PROBLEM, Kind::Normal)
    };
    assert_eq!(violations(&TABLE, &with("lunarlight-http", optional)), []);
    let workspace = with(PROBLEM, dependency("lunarlight-http", Kind::Normal));
    assert_eq!(
        violations(&TABLE, &workspace),
        [sideways(PROBLEM, "lunarlight-http")]
    );
}

#[test]
fn problem_is_never_a_required_dependency() {
    let workspace = with("lunarlight-webhook", dependency(PROBLEM, Kind::Normal));
    assert_eq!(
        violations(&TABLE, &workspace),
        [Violation::Required {
            from: "lunarlight-webhook".to_owned(),
            to: PROBLEM.to_owned()
        }]
    );
    let workspace = with("lunarlight-webhook", dependency(PROBLEM, Kind::Dev));
    assert_eq!(violations(&TABLE, &workspace), []);
}

#[test]
fn the_fakes_may_be_a_dev_dependency_of_any_layer() {
    for from in [
        "lunarlight-secret",
        "lunarlight-egress",
        "lunarlight-doctor",
    ] {
        let workspace = with(from, dependency(TESTKIT, Kind::Dev));
        assert_eq!(violations(&TABLE, &workspace), [], "{from}");
    }
}

#[test]
fn the_recordings_may_be_a_dev_dependency_of_any_layer() {
    for from in [
        "lunarlight-secret",
        "lunarlight-http",
        "lunarlight-oci",
        "lunarlight-egress",
        "lunarlight-doctor",
    ] {
        let workspace = with(from, dependency(CASSETTE, Kind::Dev));
        assert_eq!(violations(&TABLE, &workspace), [], "{from}");
    }
}

#[test]
fn the_recordings_keep_to_their_layer_as_any_other_kind_of_dependency() {
    for kind in [Kind::Normal, Kind::Build] {
        let workspace = with("lunarlight-oci", dependency(CASSETTE, kind));
        assert_eq!(
            violations(&TABLE, &workspace),
            [upward("lunarlight-oci", CASSETTE)],
            "{kind}"
        );
        let workspace = with("lunarlight-doctor", dependency(CASSETTE, kind));
        assert_eq!(
            violations(&TABLE, &workspace),
            [sideways("lunarlight-doctor", CASSETTE)],
            "{kind}"
        );
    }
    // Unlike the fakes, they may be shipped by what stands above them.
    let workspace = with("lunarlight-wasm", dependency(CASSETTE, Kind::Normal));
    assert_eq!(violations(&TABLE, &workspace), []);
}

#[test]
fn the_fakes_are_never_shipped() {
    let workspace = with("lunarlight-cassette", dependency(TESTKIT, Kind::Normal));
    assert_eq!(
        violations(&TABLE, &workspace),
        [
            Violation::Shipped {
                from: "lunarlight-cassette".to_owned(),
                to: TESTKIT.to_owned(),
                kind: Kind::Normal
            },
            sideways("lunarlight-cassette", TESTKIT),
        ]
    );
    let optional = Dependency {
        optional: true,
        ..dependency(TESTKIT, Kind::Build)
    };
    let found = violations(&TABLE, &with("lunarlight-http", optional));
    assert!(found.contains(&Violation::Shipped {
        from: "lunarlight-http".to_owned(),
        to: TESTKIT.to_owned(),
        kind: Kind::Build
    }));
}

#[test]
fn the_tooling_names_no_component_and_no_component_names_it() {
    let workspace = with(
        "lunarlight-arch",
        dependency("lunarlight-secret", Kind::Normal),
    );
    assert_eq!(
        violations(&TABLE, &workspace),
        [Violation::Tooling {
            from: "lunarlight-arch".to_owned(),
            to: "lunarlight-secret".to_owned()
        }]
    );
    let workspace = with(
        "lunarlight-doctor",
        dependency("lunarlight-arch", Kind::Dev),
    );
    assert_eq!(
        violations(&TABLE, &workspace),
        [Violation::Tooling {
            from: "lunarlight-doctor".to_owned(),
            to: "lunarlight-arch".to_owned()
        }]
    );
}

#[test]
fn a_core_crate_reaches_no_runtime_and_an_adapter_may() {
    for Reach {
        name: runtime,
        what,
    } in RUNTIMES
    {
        let chain = vec!["some-client".to_owned(), (*runtime).to_owned()];
        let mut workspace = placed();
        for package in &mut workspace.packages {
            package.reaches.insert((*runtime).to_owned(), chain.clone());
        }
        let found = violations(&TABLE, &workspace);
        let core: Vec<&str> = table::core_crates().collect();
        assert_eq!(found.len(), core.len(), "{runtime}");
        for name in core {
            assert!(found.contains(&Violation::Runtime {
                from: name.to_owned(),
                what,
                chain: chain.clone()
            }));
        }
    }
}

#[test]
fn a_crate_the_table_does_not_place_is_named() {
    let mut workspace = placed();
    workspace.packages.push(Package {
        name: "lunarlight-new".to_owned(),
        ..Package::default()
    });
    assert_eq!(
        violations(&TABLE, &workspace),
        [Violation::Unplaced {
            name: "lunarlight-new".to_owned(),
            table: "crates/lunarlight-arch/src/table.rs"
        }]
    );
}

#[test]
fn a_row_whose_crate_is_gone_is_named() {
    let mut workspace = placed();
    workspace
        .packages
        .retain(|package| package.name != "lunarlight-rand");
    assert_eq!(
        violations(&TABLE, &workspace),
        [Violation::Stale {
            name: "lunarlight-rand".to_owned()
        }]
    );
}

#[test]
fn every_violation_says_what_to_do() {
    let workspace = with(
        "lunarlight-secret",
        dependency("lunarlight-http", Kind::Normal),
    );
    let message = violations(&TABLE, &workspace)
        .first()
        .map(ToString::to_string)
        .unwrap_or_default();
    assert_eq!(
        message,
        "lunarlight-secret depends on lunarlight-http, which is in a higher layer; move what it needs into a lower layer"
    );
}

#[test]
fn a_crate_may_name_itself_as_its_tests_do_to_turn_a_feature_on() {
    let workspace = with("lunarlight-http", dependency("lunarlight-http", Kind::Dev));
    assert_eq!(violations(&TABLE, &workspace), []);
}

#[test]
fn each_violation_names_its_crates_and_the_fix() {
    let from = || "lunarlight-a".to_owned();
    let to = || "lunarlight-b".to_owned();
    let said = [
        (
            Violation::Unplaced {
                name: from(),
                table: "crates/lunarlight-arch/src/table.rs",
            },
            "lunarlight-a is in no layer; give it a row in crates/lunarlight-arch/src/table.rs",
        ),
        (
            Violation::Stale { name: from() },
            "the table places lunarlight-a, which is not in the workspace; remove its row",
        ),
        (
            Violation::Upward {
                from: from(),
                to: to(),
            },
            "lunarlight-a depends on lunarlight-b, which is in a higher layer; move what it needs into a lower layer",
        ),
        (
            Violation::Sideways {
                from: from(),
                to: to(),
            },
            "lunarlight-a depends on lunarlight-b, which is in its own layer; move what they share into a lower layer",
        ),
        (
            Violation::Tooling {
                from: from(),
                to: to(),
            },
            "lunarlight-a depends on lunarlight-b, and the tooling neither names nor is named by a component",
        ),
        (
            Violation::Runtime {
                from: from(),
                what: "an async runtime",
                chain: vec![to(), "tokio".to_owned()],
            },
            "lunarlight-a is a core crate and reaches an async runtime through lunarlight-b -> tokio; move that code into a runtime adapter",
        ),
        (
            Violation::Outside {
                from: from(),
                to: to(),
                table: "crates/lunarlight-arch/src/table.rs",
            },
            "lunarlight-a names lunarlight-b, an outside crate its layer does not list; do without it, or list it for the layer in crates/lunarlight-arch/src/table.rs",
        ),
        (
            Violation::Refused {
                from: from(),
                to: to(),
                what: "an HTTP client",
            },
            "lunarlight-a names lunarlight-b, an HTTP client, which no crate names but as a dev-dependency; reach it through the crate that wraps it",
        ),
        (
            Violation::Shipped {
                from: from(),
                to: to(),
                kind: Kind::Build,
            },
            "lunarlight-a names lunarlight-b as a build-dependency; it is only ever a dev-dependency",
        ),
        (
            Violation::Required {
                from: from(),
                to: to(),
            },
            "lunarlight-a names lunarlight-b as a required dependency; put it behind a feature that is off by default",
        ),
        (
            Violation::Publishable { name: from() },
            "lunarlight-a could be published, and no crate of the workspace may be; set `publish = false`",
        ),
    ];
    for (violation, message) in said {
        assert_eq!(violation.to_string(), message);
    }
}

/// The layers of a workspace that is not Lunarlight's, lowest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Tier {
    Model,
    Work,
    Binary,
}

/// A table of another workspace: its own layers, a host crate, the
/// tooling written in the lowest layer, one outside crate its lowest layer
/// may name, an HTTP client no crate may name, and nothing that may be
/// published.
const FOREIGN: Table<Tier> = Table {
    rows: &[
        Row::new("model", Tier::Model, Role::Core),
        Row::new("work", Tier::Work, Role::Host),
        Row::new("cli", Tier::Binary, Role::Host),
        Row::new("arch", Tier::Model, Role::Tooling),
    ],
    workspaces: &[],
    file: "crates/arch/src/table.rs",
    prefix: "",
    runtimes: &[Reach {
        name: "tokio",
        what: "an async runtime",
    }],
    allows: &[Allows {
        layer: Tier::Model,
        outside: &["serde"],
    }],
    refused: &[Reach {
        name: "reqwest",
        what: "an HTTP client",
    }],
    dev_only: &[],
    tested_with: &[],
    optional_only: &[],
    unpublished: true,
};

/// A workspace of `FOREIGN`'s crates, each with the dependencies given.
fn foreign(edges: &[(&str, Dependency)]) -> Workspace {
    Workspace {
        root: "/elsewhere".into(),
        packages: FOREIGN
            .rows
            .iter()
            .map(|row| Package {
                name: row.name.to_owned(),
                dependencies: edges
                    .iter()
                    .filter(|(from, _)| *from == row.name)
                    .map(|(_, dependency)| dependency.clone())
                    .collect(),
                ..Package::default()
            })
            .collect(),
    }
}

#[test]
fn another_workspace_is_judged_by_its_own_layers() {
    let downward = foreign(&[
        ("cli", dependency("work", Kind::Normal)),
        ("work", dependency("model", Kind::Normal)),
    ]);
    assert_eq!(violations(&FOREIGN, &downward), []);
    let upward = foreign(&[("model", dependency("cli", Kind::Dev))]);
    assert_eq!(
        violations(&FOREIGN, &upward),
        [self::upward("model", "cli")]
    );
}

#[test]
fn the_tooling_is_known_by_its_role_whatever_its_layer() {
    let workspace = foreign(&[
        ("cli", dependency("arch", Kind::Dev)),
        ("arch", dependency("model", Kind::Normal)),
    ]);
    assert_eq!(
        violations(&FOREIGN, &workspace),
        [
            Violation::Tooling {
                from: "cli".to_owned(),
                to: "arch".to_owned()
            },
            Violation::Tooling {
                from: "arch".to_owned(),
                to: "model".to_owned()
            },
        ]
    );
}

#[test]
fn a_host_crate_may_reach_a_runtime_and_a_core_crate_may_not() {
    let mut workspace = foreign(&[]);
    let chain = vec!["tokio".to_owned()];
    for package in &mut workspace.packages {
        package.reaches.insert("tokio".to_owned(), chain.clone());
    }
    assert_eq!(
        violations(&FOREIGN, &workspace),
        [Violation::Runtime {
            from: "model".to_owned(),
            what: "an async runtime",
            chain
        }]
    );
}

#[test]
fn a_refused_crate_is_named_by_no_crate_but_as_a_dev_dependency() {
    let refused = Violation::Refused {
        from: "work".to_owned(),
        to: "reqwest".to_owned(),
        what: "an HTTP client",
    };
    for kind in [Kind::Normal, Kind::Build] {
        let workspace = foreign(&[("work", dependency("reqwest", kind))]);
        assert_eq!(
            violations(&FOREIGN, &workspace),
            std::slice::from_ref(&refused),
            "{kind}"
        );
    }
    let tested = foreign(&[("work", dependency("reqwest", Kind::Dev))]);
    assert_eq!(violations(&FOREIGN, &tested), []);
    let other = foreign(&[("work", dependency("ureq", Kind::Normal))]);
    assert_eq!(violations(&FOREIGN, &other), []);
}

#[test]
fn a_crate_cargo_would_publish_is_named_where_none_may_be() {
    let mut workspace = foreign(&[]);
    for package in &mut workspace.packages {
        package.publishable = package.name == "cli";
    }
    assert_eq!(
        violations(&FOREIGN, &workspace),
        [Violation::Publishable {
            name: "cli".to_owned()
        }]
    );
    let mut lunarlight = placed();
    for package in &mut lunarlight.packages {
        package.publishable = true;
    }
    assert_eq!(
        violations(&TABLE, &lunarlight),
        [],
        "Lunarlight's table leaves publishing to the root manifest"
    );
}

#[test]
fn a_crate_another_table_does_not_place_names_that_table_s_file() {
    let mut workspace = foreign(&[]);
    workspace.packages.push(Package {
        name: "new".to_owned(),
        ..Package::default()
    });
    let said: Vec<String> = violations(&FOREIGN, &workspace)
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        said,
        ["new is in no layer; give it a row in crates/arch/src/table.rs"]
    );
}

fn outside(from: &str, to: &str) -> Violation {
    Violation::Outside {
        from: from.to_owned(),
        to: to.to_owned(),
        table: "crates/lunarlight-arch/src/table.rs",
    }
}

#[test]
fn a_core_crate_names_only_the_outside_crates_its_layer_lists() {
    // `regex` is on the engines' list and not on the base's.
    let workspace = with("lunarlight-redact", dependency("regex", Kind::Normal));
    assert_eq!(violations(&TABLE, &workspace), []);
    for kind in [Kind::Normal, Kind::Build] {
        let workspace = with("lunarlight-secret", dependency("regex", kind));
        assert_eq!(
            violations(&TABLE, &workspace),
            [outside("lunarlight-secret", "regex")],
            "{kind}"
        );
    }
    let optional = Dependency {
        optional: true,
        ..dependency("regex", Kind::Normal)
    };
    assert_eq!(
        violations(&TABLE, &with("lunarlight-secret", optional)),
        [outside("lunarlight-secret", "regex")],
        "a feature that is off by default is still what the crate may bring"
    );
}

#[test]
fn a_test_an_adapter_a_binding_and_the_tooling_may_name_any_outside_crate() {
    let tested = with("lunarlight-secret", dependency("regex", Kind::Dev));
    assert_eq!(violations(&TABLE, &tested), []);
    for free in [
        "lunarlight-egress-reqwest",
        "lunarlight-wasm",
        "lunarlight-arch",
    ] {
        let workspace = with(free, dependency("no-such-crate", Kind::Normal));
        assert_eq!(violations(&TABLE, &workspace), [], "{free}");
    }
}

#[test]
fn every_core_crate_is_held_to_a_list() {
    for name in table::core_crates() {
        let workspace = with(name, dependency("no-such-crate", Kind::Normal));
        assert_eq!(
            violations(&TABLE, &workspace),
            [outside(name, "no-such-crate")]
        );
    }
}

#[test]
fn a_layer_the_table_does_not_list_is_held_to_no_list() {
    let listed = foreign(&[
        ("model", dependency("serde", Kind::Normal)),
        ("model", dependency("regex", Kind::Normal)),
        ("work", dependency("regex", Kind::Normal)),
    ]);
    assert_eq!(
        violations(&FOREIGN, &listed),
        [Violation::Outside {
            from: "model".to_owned(),
            to: "regex".to_owned(),
            table: "crates/arch/src/table.rs",
        }],
        "`work` is a host crate, and the tooling shares the model's layer"
    );
    let tooling = foreign(&[("arch", dependency("regex", Kind::Normal))]);
    assert_eq!(violations(&FOREIGN, &tooling), []);
    let unlisted = Table {
        allows: &[],
        ..FOREIGN
    };
    assert_eq!(violations(&unlisted, &listed), []);
}
