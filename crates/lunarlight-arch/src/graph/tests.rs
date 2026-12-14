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

fn adapter(from: &str, to: &str, kind: Kind) -> Violation {
    Violation::Adapter {
        from: from.to_owned(),
        to: to.to_owned(),
        kind,
        table: TABLE.file,
    }
}

/// The adapter of the crypto ports, which the engines take.
const RUSTCRYPTO: &str = "lunarlight-crypto-rustcrypto";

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
fn a_core_crate_names_an_adapter_only_for_its_tests() {
    let workspace = with("lunarlight-webhook", dependency(RUSTCRYPTO, Kind::Dev));
    assert_eq!(violations(&TABLE, &workspace), []);
    for kind in [Kind::Normal, Kind::Build] {
        let workspace = with("lunarlight-webhook", dependency(RUSTCRYPTO, kind));
        assert_eq!(
            violations(&TABLE, &workspace),
            [adapter("lunarlight-webhook", RUSTCRYPTO, kind)]
        );
    }
    // Behind a feature it is still carried by whoever turns the feature on.
    let optional = Dependency {
        optional: true,
        ..dependency("lunarlight-egress-reqwest", Kind::Normal)
    };
    assert_eq!(
        violations(&TABLE, &with("lunarlight-cassette", optional)),
        [adapter(
            "lunarlight-cassette",
            "lunarlight-egress-reqwest",
            Kind::Normal
        )]
    );
}

#[test]
fn a_sibling_adapter_is_named_by_the_tests_alone_too() {
    let workspace = with("lunarlight-crypto", dependency(RUSTCRYPTO, Kind::Dev));
    assert_eq!(violations(&TABLE, &workspace), []);
    let workspace = with("lunarlight-crypto", dependency(RUSTCRYPTO, Kind::Normal));
    assert_eq!(
        violations(&TABLE, &workspace),
        [adapter("lunarlight-crypto", RUSTCRYPTO, Kind::Normal)]
    );
}

#[test]
fn a_core_crate_may_name_an_adapter_its_row_lists_and_no_other() {
    let optional = |name: &str| Dependency {
        optional: true,
        ..dependency(name, Kind::Normal)
    };
    let workspace = with(TESTKIT, optional("lunarlight-store-spin"));
    assert_eq!(violations(&TABLE, &workspace), []);
    let workspace = with(TESTKIT, optional("lunarlight-store-sqlite"));
    assert_eq!(
        violations(&TABLE, &workspace),
        [adapter(TESTKIT, "lunarlight-store-sqlite", Kind::Normal)]
    );
}

#[test]
fn an_adapter_and_a_host_may_name_an_adapter() {
    for (from, to) in [
        (RUSTCRYPTO, "lunarlight-crypto"),
        ("lunarlight-store-d1", "lunarlight-store-js"),
        ("lunarlight", "lunarlight-egress-reqwest"),
        ("lunarlight-wasm", RUSTCRYPTO),
        ("lunarlight-php", RUSTCRYPTO),
        ("lunarlight-fuzz", RUSTCRYPTO),
    ] {
        let workspace = with(from, dependency(to, Kind::Normal));
        assert_eq!(violations(&TABLE, &workspace), [], "{from} -> {to}");
    }
}

#[test]
fn an_edge_the_layers_refuse_is_named_once_for_the_layers() {
    let workspace = with(RUSTCRYPTO, dependency("lunarlight-webhook", Kind::Normal));
    assert_eq!(
        violations(&TABLE, &workspace),
        [upward(RUSTCRYPTO, "lunarlight-webhook")]
    );
    let workspace = with(
        "lunarlight-egress",
        dependency("lunarlight-egress-spin", Kind::Normal),
    );
    assert_eq!(
        violations(&TABLE, &workspace),
        [sideways("lunarlight-egress", "lunarlight-egress-spin")]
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
fn the_fuzz_harness_runs_the_fakes_as_a_dependency_of_its_own() {
    let workspace = with("lunarlight-fuzz", dependency(TESTKIT, Kind::Normal));
    assert_eq!(violations(&TABLE, &workspace), []);
    // As a build-dependency it ships them no test runs.
    let workspace = with("lunarlight-fuzz", dependency(TESTKIT, Kind::Build));
    assert_eq!(
        violations(&TABLE, &workspace),
        [Violation::Shipped {
            from: "lunarlight-fuzz".to_owned(),
            to: TESTKIT.to_owned(),
            kind: Kind::Build
        }]
    );
    // Another program above every component does not.
    let workspace = with("lunarlight-redact-probe", dependency(TESTKIT, Kind::Normal));
    assert_eq!(
        violations(&TABLE, &workspace),
        [Violation::Shipped {
            from: "lunarlight-redact-probe".to_owned(),
            to: TESTKIT.to_owned(),
            kind: Kind::Normal
        }]
    );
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
fn the_tooling_s_tests_are_written_with_what_every_crate_s_are() {
    let workspace = with("lunarlight-arch", dependency(TESTKIT, Kind::Dev));
    assert_eq!(violations(&TABLE, &workspace), []);
    let workspace = with("lunarlight-arch", dependency(TESTKIT, Kind::Normal));
    assert_eq!(
        violations(&TABLE, &workspace),
        [
            Violation::Shipped {
                from: "lunarlight-arch".to_owned(),
                to: TESTKIT.to_owned(),
                kind: Kind::Normal
            },
            Violation::Tooling {
                from: "lunarlight-arch".to_owned(),
                to: TESTKIT.to_owned()
            }
        ]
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
            Violation::Adapter {
                from: from(),
                to: to(),
                kind: Kind::Normal,
                table: "crates/lunarlight-arch/src/table.rs",
            },
            "lunarlight-a is a core crate and names lunarlight-b, an adapter, as a normal dependency; take the port and let the caller hand over the adapter, or list it in the row of lunarlight-a in crates/lunarlight-arch/src/table.rs",
        ),
        (
            Violation::Framework {
                from: from(),
                to: to(),
            },
            "lunarlight-a depends on lunarlight-b, a crate of the framework above it; nothing outside the framework names one of its crates, so that what is below is whole without it",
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
            Violation::Unlisted {
                from: from(),
                to: to(),
                table: "crates/lunarlight-arch/src/table.rs",
            },
            "lunarlight-a names lunarlight-b, an outside crate its row does not list; do without it, or list it in the row of lunarlight-a in crates/lunarlight-arch/src/table.rs",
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

/// The layers of a workspace that is not Lunarlight's, lowest first. The
/// two of a framework stand above its work and below its binaries, as
/// Moth's stand above the five layers and below the umbrella.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Tier {
    Model,
    Work,
    Frame,
    FrameHost,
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
    framework: &[],
    refused: &[Reach {
        name: "reqwest",
        what: "an HTTP client",
    }],
    dev_only: &[],
    runs_fakes: &[],
    tested_with: &[],
    optional_only: &[],
    unpublished: true,
    crate_only: &[],
};

/// A workspace of `FOREIGN`'s crates, each with the dependencies given.
fn foreign(edges: &[(&str, Dependency)]) -> Workspace {
    members(&FOREIGN, edges)
}

/// A workspace of `table`'s crates, each with the dependencies given.
fn members(table: &Table<Tier>, edges: &[(&str, Dependency)]) -> Workspace {
    Workspace {
        root: "/elsewhere".into(),
        packages: table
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

/// A table of another workspace with a port, its adapter, two engines over
/// the port, one of whose rows lists the adapter, and a host crate.
const PORTED: Table<Tier> = Table {
    rows: &[
        Row::new("port", Tier::Model, Role::Core),
        Row::new("port-impl", Tier::Model, Role::Adapter { of: "port" }),
        Row::new("engine", Tier::Work, Role::Core),
        Row {
            adapters: &["port-impl"],
            ..Row::new("engine-listed", Tier::Work, Role::Core)
        },
        Row::new("cli", Tier::Binary, Role::Host),
    ],
    file: "crates/arch/src/ported.rs",
    ..FOREIGN
};

#[test]
fn another_workspace_lists_the_adapters_of_a_core_crate_in_its_own_rows() {
    let judged = |from: &str, kind: Kind| {
        let workspace = Workspace {
            root: "/elsewhere".into(),
            packages: PORTED
                .rows
                .iter()
                .map(|row| Package {
                    name: row.name.to_owned(),
                    dependencies: (row.name == from)
                        .then(|| dependency("port-impl", kind))
                        .into_iter()
                        .collect(),
                    ..Package::default()
                })
                .collect(),
        };
        violations(&PORTED, &workspace)
    };
    assert_eq!(
        judged("engine", Kind::Normal),
        [Violation::Adapter {
            from: "engine".to_owned(),
            to: "port-impl".to_owned(),
            kind: Kind::Normal,
            table: "crates/arch/src/ported.rs",
        }]
    );
    assert_eq!(judged("engine", Kind::Dev), []);
    assert_eq!(judged("engine-listed", Kind::Normal), []);
    assert_eq!(judged("cli", Kind::Normal), []);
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
        let own = table::component(name)
            .is_some_and(|row| row.outside.is_some());
        let expected = if own {
            unlisted_by_row(name, "no-such-crate")
        } else {
            outside(name, "no-such-crate")
        };
        assert_eq!(violations(&TABLE, &workspace), [expected]);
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
        ("frame", dependency("work", Kind::Normal)),
        ("frame-host", dependency("frame", Kind::Normal)),
        ("frame-host", dependency("model", Kind::Normal)),
    ]);
    assert_eq!(violations(&FRAMED, &workspace), []);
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
            [
                unlisted("frame", "tokio"),
                unlisted("frame-host", "hyper")
            ],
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

fn unlisted_by_row(from: &str, to: &str) -> Violation {
    Violation::Unlisted {
        from: from.to_owned(),
        to: to.to_owned(),
        table: "crates/lunarlight-arch/src/table.rs",
    }
}

/// The placed workspace with each dependency given, `(from, to)`, as a
/// normal one.
fn with_each(edges: &[(&str, &str)]) -> Workspace {
    let mut workspace = placed();
    for (from, to) in edges {
        workspace
            .packages
            .iter_mut()
            .find(|package| package.name == *from)
            .expect("the crate is in the table")
            .dependencies
            .push(dependency(to, Kind::Normal));
    }
    workspace
}

/// ADR-0012: no component, adapter, binding, harness or tool names a crate
/// of Moth, for its tests either: the kit is whole without it.
#[test]
fn no_crate_of_the_kit_names_a_crate_of_moth() {
    for from in [
        "lunarlight-secret",
        "lunarlight-redact",
        "lunarlight-egress-tokio",
        "lunarlight-testkit",
        "lunarlight",
        "lunarlight-php",
        "lunarlight-bridge",
        "lunarlight-wasm",
        "lunarlight-fuzz",
        "lunarlight-redact-probe",
        "lunarlight-check",
    ] {
        for to in [
            "lunarlight-moth",
            "lunarlight-moth-sql",
            "lunarlight-moth-tokio",
        ] {
            for kind in [Kind::Normal, Kind::Dev, Kind::Build] {
                let workspace = with(from, dependency(to, kind));
                assert_eq!(
                    violations(&TABLE, &workspace),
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

/// SPEC 2.4: Moth names the kit's components, its hosts the kit's adapters
/// for their host, and none of them the umbrella, a binding, a harness or
/// a tool; a feature crate names no other, and a host no other host.
#[test]
fn moth_names_the_components_and_nothing_above_them() {
    let named = with_each(&[
        ("lunarlight-moth", "lunarlight-http"),
        ("lunarlight-moth-sql", "lunarlight-moth"),
        ("lunarlight-moth-queue", "lunarlight-backoff"),
        ("lunarlight-moth-tokio", "lunarlight-moth"),
        ("lunarlight-moth-tokio", "lunarlight-moth-sql"),
        ("lunarlight-moth-tokio", "lunarlight-egress-tokio"),
        ("lunarlight-moth-tokio", "lunarlight-store-postgres"),
        ("lunarlight-moth-workers", "lunarlight-store-d1"),
    ]);
    assert_eq!(violations(&TABLE, &named), []);
    for above in [
        "lunarlight",
        "lunarlight-bridge",
        "lunarlight-fuzz",
        "lunarlight-check",
    ] {
        let workspace = with_each(&[
            ("lunarlight-moth", above),
            ("lunarlight-moth-tokio", above),
        ]);
        assert_eq!(
            violations(&TABLE, &workspace),
            [
                upward("lunarlight-moth", above),
                upward("lunarlight-moth-tokio", above),
            ]
        );
    }
    let beside = with_each(&[
        ("lunarlight-moth-sql", "lunarlight-moth-queue"),
        ("lunarlight-moth-sql", "lunarlight-moth-tokio"),
        ("lunarlight-moth-tokio", "lunarlight-moth-workers"),
        ("lunarlight-moth", "lunarlight-moth-sql"),
    ]);
    assert_eq!(
        violations(&TABLE, &beside),
        [
            upward("lunarlight-moth", "lunarlight-moth-sql"),
            sideways("lunarlight-moth-sql", "lunarlight-moth-queue"),
            upward("lunarlight-moth-sql", "lunarlight-moth-tokio"),
            sideways("lunarlight-moth-tokio", "lunarlight-moth-workers"),
        ]
    );
}

/// SPEC 2.4: Moth's core and its feature crates take a port and let the
/// host hand over the adapter, as a core crate of the kit does.
#[test]
fn moth_s_core_and_features_name_an_adapter_only_for_their_tests() {
    for from in ["lunarlight-moth", "lunarlight-moth-sql"] {
        let workspace = with(
            from,
            dependency("lunarlight-store-postgres", Kind::Normal),
        );
        assert_eq!(
            violations(&TABLE, &workspace),
            [adapter(from, "lunarlight-store-postgres", Kind::Normal)]
        );
        let tested = with(
            from,
            dependency("lunarlight-store-postgres", Kind::Dev),
        );
        assert_eq!(violations(&TABLE, &tested), []);
    }
}

/// ADR-0012, decision 3: Moth's core and its feature crates reach no
/// runtime, and its hosts may.
#[test]
fn moth_s_core_and_features_reach_no_runtime_and_its_hosts_may() {
    let chain = vec!["hyper".to_owned(), "tokio".to_owned()];
    let mut workspace = placed();
    for package in &mut workspace.packages {
        if package.name.starts_with("lunarlight-moth") {
            package.reaches.insert("tokio".to_owned(), chain.clone());
        }
    }
    let runtime = |from: &str| Violation::Runtime {
        from: from.to_owned(),
        what: "an async runtime",
        chain: chain.clone(),
    };
    assert_eq!(
        violations(&TABLE, &workspace),
        [
            "lunarlight-moth",
            "lunarlight-moth-sql",
            "lunarlight-moth-queue",
            "lunarlight-moth-workflow",
            "lunarlight-moth-auth",
            "lunarlight-moth-otel",
            "lunarlight-moth-contract",
            "lunarlight-moth-cli",
        ]
        .map(runtime)
    );
}

/// ADR-0012, decision 4: a crate of Moth names only the outside crates its
/// own row lists, whatever its layer's list says, and a host's list is the
/// one that names its runtime.
#[test]
fn a_crate_of_moth_names_only_the_outside_crates_its_row_lists() {
    let listed = with_each(&[
        ("lunarlight-moth", "http"),
        ("lunarlight-moth", "serde"),
        ("lunarlight-moth", "serde_json"),
        ("lunarlight-moth-cli", "clap"),
        ("lunarlight-moth-tokio", "http"),
        ("lunarlight-moth-tokio", "hyper"),
        ("lunarlight-moth-tokio", "tokio"),
        ("lunarlight-moth-workers", "worker"),
        ("lunarlight-moth-spin", "wasip2"),
        ("lunarlight-moth-spin", "wit-bindgen"),
        ("lunarlight-moth-fastly", "fastly"),
        ("lunarlight-moth-lambda", "jiff"),
        ("lunarlight-moth-lambda", "tokio"),
    ]);
    assert_eq!(violations(&TABLE, &listed), []);
    for kind in [Kind::Normal, Kind::Build] {
        for (from, to) in [
            ("lunarlight-moth", "regex"),
            ("lunarlight-moth", "tokio"),
            ("lunarlight-moth-sql", "http"),
            ("lunarlight-moth-cli", "tokio"),
            ("lunarlight-moth-tokio", "worker"),
            ("lunarlight-moth-workers", "tokio"),
            ("lunarlight-moth-lambda", "lambda_runtime"),
        ] {
            let workspace = with(from, dependency(to, kind));
            assert_eq!(
                violations(&TABLE, &workspace),
                [unlisted_by_row(from, to)],
                "{from} -> {to} as {kind}"
            );
        }
    }
    let tested = with("lunarlight-moth-sql", dependency("tokio", Kind::Dev));
    assert_eq!(violations(&TABLE, &tested), [], "its tests may name any");
}
