use super::*;
use crate::workspace::Package;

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
    assert_eq!(violations(&placed()), []);
}

#[test]
fn a_lower_layer_may_be_named() {
    let workspace = with(
        "lunarlight-http",
        dependency("lunarlight-secret", Kind::Normal),
    );
    assert_eq!(violations(&workspace), []);
    let workspace = with(
        "lunarlight-cassette",
        dependency("lunarlight-redact", Kind::Normal),
    );
    assert_eq!(violations(&workspace), []);
}

#[test]
fn a_higher_layer_may_not() {
    let workspace = with(
        "lunarlight-secret",
        dependency("lunarlight-http", Kind::Normal),
    );
    assert_eq!(
        violations(&workspace),
        [upward("lunarlight-secret", "lunarlight-http")]
    );
}

#[test]
fn a_higher_layer_may_not_be_named_by_a_test_or_a_build_script_either() {
    for kind in [Kind::Dev, Kind::Build] {
        let workspace = with("lunarlight-redact", dependency("lunarlight-egress", kind));
        assert_eq!(
            violations(&workspace),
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
        violations(&workspace),
        [sideways("lunarlight-redact", "lunarlight-webhook")]
    );
}

#[test]
fn an_adapter_may_name_the_component_it_adapts_and_no_other_sibling() {
    let adapter = "lunarlight-egress-reqwest";
    let workspace = with(adapter, dependency("lunarlight-egress", Kind::Normal));
    assert_eq!(violations(&workspace), []);
    let workspace = with(adapter, dependency("lunarlight-egress-spin", Kind::Normal));
    assert_eq!(
        violations(&workspace),
        [sideways(adapter, "lunarlight-egress-spin")]
    );
    let workspace = with("lunarlight-egress", dependency(adapter, Kind::Normal));
    assert_eq!(
        violations(&workspace),
        [sideways("lunarlight-egress", adapter)]
    );
}

#[test]
fn http_may_name_problem_behind_a_feature_and_problem_may_not_name_http() {
    let optional = Dependency {
        optional: true,
        ..dependency(PROBLEM, Kind::Normal)
    };
    assert_eq!(violations(&with("lunarlight-http", optional)), []);
    let workspace = with(PROBLEM, dependency("lunarlight-http", Kind::Normal));
    assert_eq!(
        violations(&workspace),
        [sideways(PROBLEM, "lunarlight-http")]
    );
}

#[test]
fn problem_is_never_a_required_dependency() {
    let workspace = with("lunarlight-webhook", dependency(PROBLEM, Kind::Normal));
    assert_eq!(
        violations(&workspace),
        [Violation::ProblemRequired {
            from: "lunarlight-webhook".to_owned()
        }]
    );
    let workspace = with("lunarlight-webhook", dependency(PROBLEM, Kind::Dev));
    assert_eq!(violations(&workspace), []);
}

#[test]
fn the_fakes_may_be_a_dev_dependency_of_any_layer() {
    for from in [
        "lunarlight-secret",
        "lunarlight-egress",
        "lunarlight-doctor",
    ] {
        let workspace = with(from, dependency(TESTKIT, Kind::Dev));
        assert_eq!(violations(&workspace), [], "{from}");
    }
}

#[test]
fn the_fakes_are_never_shipped() {
    let workspace = with("lunarlight-cassette", dependency(TESTKIT, Kind::Normal));
    assert_eq!(
        violations(&workspace),
        [
            Violation::TestkitShipped {
                from: "lunarlight-cassette".to_owned(),
                kind: Kind::Normal
            },
            sideways("lunarlight-cassette", TESTKIT),
        ]
    );
    let optional = Dependency {
        optional: true,
        ..dependency(TESTKIT, Kind::Build)
    };
    let found = violations(&with("lunarlight-http", optional));
    assert!(found.contains(&Violation::TestkitShipped {
        from: "lunarlight-http".to_owned(),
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
        violations(&workspace),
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
        violations(&workspace),
        [Violation::Tooling {
            from: "lunarlight-doctor".to_owned(),
            to: "lunarlight-arch".to_owned()
        }]
    );
}

#[test]
fn a_core_crate_reaches_no_runtime_and_an_adapter_may() {
    for runtime in RUNTIMES {
        let chain = vec!["some-client".to_owned(), (*runtime).to_owned()];
        let mut workspace = placed();
        for package in &mut workspace.packages {
            package.reaches.insert((*runtime).to_owned(), chain.clone());
        }
        let found = violations(&workspace);
        let core: Vec<&str> = table::core_crates().collect();
        assert_eq!(found.len(), core.len(), "{runtime}");
        for name in core {
            assert!(found.contains(&Violation::Runtime {
                from: name.to_owned(),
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
        violations(&workspace),
        [Violation::Unplaced {
            name: "lunarlight-new".to_owned()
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
        violations(&workspace),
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
    let message = violations(&workspace)
        .first()
        .map(ToString::to_string)
        .unwrap_or_default();
    assert_eq!(
        message,
        "lunarlight-secret depends on lunarlight-http, which is in a higher layer; move what it needs into a lower layer"
    );
}
