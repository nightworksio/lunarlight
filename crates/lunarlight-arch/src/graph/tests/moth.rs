//! Moth's crates against the table: the kit names none of them, Moth names
//! the kit below it, and each crate of Moth keeps to its own row's list.

use super::outside::unlisted_by_row;
use super::*;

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

/// ADR-0012: no component, adapter, binding, probe or tool names a crate of
/// Moth, for its tests either: the kit is whole without it. The fuzz
/// harness, a program of tests, runs what reads in any layer.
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
        "lunarlight-redact-probe",
        "lunarlight-check",
        "lunarlight-shots",
        "lunarlight-bundle",
        "lunarlight-ask",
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
/// a tool; a feature crate names no other but one its row lists, a host
/// no other host, and a crate the hosts of one runtime share names no host
/// and is named by no feature crate.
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
        ("lunarlight-moth-wasi-http", "lunarlight-moth-sql"),
        ("lunarlight-moth-spin", "lunarlight-moth-wasi-http"),
    ]);
    assert_eq!(violations(&TABLE, &named), []);
    for above in [
        "lunarlight",
        "lunarlight-bridge",
        "lunarlight-fuzz",
        "lunarlight-check",
        "lunarlight-shots",
        "lunarlight-bundle",
        "lunarlight-ask",
    ] {
        let workspace = with_each(&[("lunarlight-moth", above), ("lunarlight-moth-tokio", above)]);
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
        ("lunarlight-moth-wasi-http", "lunarlight-moth-spin"),
        ("lunarlight-moth-queue", "lunarlight-moth-wasi-http"),
    ]);
    assert_eq!(
        violations(&TABLE, &beside),
        [
            upward("lunarlight-moth", "lunarlight-moth-sql"),
            sideways("lunarlight-moth-sql", "lunarlight-moth-queue"),
            upward("lunarlight-moth-sql", "lunarlight-moth-tokio"),
            upward("lunarlight-moth-queue", "lunarlight-moth-wasi-http"),
            upward("lunarlight-moth-wasi-http", "lunarlight-moth-spin"),
            sideways("lunarlight-moth-tokio", "lunarlight-moth-workers"),
        ]
    );
    // A native host stands on what every native host shares, and names no
    // other native host.
    let over = with_each(&[("lunarlight-moth-azure", "lunarlight-moth-hyper")]);
    assert_eq!(violations(&TABLE, &over), []);
    let other = with_each(&[("lunarlight-moth-azure", "lunarlight-moth-tokio")]);
    assert_eq!(
        violations(&TABLE, &other),
        [sideways("lunarlight-moth-azure", "lunarlight-moth-tokio")]
    );
}

/// SPEC 2.4: the tools have their types from the kit, as the contract does, so
/// neither names the other.
#[test]
fn moth_s_tools_and_its_contract_name_neither_the_other() {
    let (tools, contract) = ("lunarlight-moth-mcp", "lunarlight-moth-contract");
    for (from, to) in [(tools, contract), (contract, tools)] {
        let named = with_each(&[(from, to)]);
        assert_eq!(violations(&TABLE, &named), [sideways(from, to)]);
    }
}

/// SPEC 2.4: Moth's core and its feature crates take a port and let the
/// host hand over the adapter, as a core crate of the kit does.
#[test]
fn moth_s_core_and_features_name_an_adapter_only_for_their_tests() {
    for from in ["lunarlight-moth", "lunarlight-moth-sql"] {
        let workspace = with(from, dependency("lunarlight-store-postgres", Kind::Normal));
        assert_eq!(
            violations(&TABLE, &workspace),
            [adapter(from, "lunarlight-store-postgres", Kind::Normal)]
        );
        let tested = with(from, dependency("lunarlight-store-postgres", Kind::Dev));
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
            "lunarlight-moth-webhook",
            "lunarlight-moth-auth",
            "lunarlight-moth-otel",
            "lunarlight-moth-contract",
            "lunarlight-moth-files",
            "lunarlight-moth-spa",
            "lunarlight-moth-locale",
            "lunarlight-moth-mcp",
            "lunarlight-moth-testkit",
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
        ("lunarlight-moth-wasi-http", "wasip2"),
        ("lunarlight-moth-fetch-handler", "web-sys"),
        ("lunarlight-moth-tokio", "http"),
        ("lunarlight-moth-tokio", "hyper"),
        ("lunarlight-moth-tokio", "tokio"),
        ("lunarlight-moth-fetch", "web-sys"),
        ("lunarlight-moth-workers", "worker"),
        ("lunarlight-moth-wasi", "wasip2"),
        ("lunarlight-moth-spin", "wasip2"),
        ("lunarlight-moth-spin", "wit-bindgen"),
        ("lunarlight-moth-fastly", "fastly"),
        ("lunarlight-moth-lambda", "jiff"),
        ("lunarlight-moth-lambda", "tokio"),
        ("lunarlight-moth-azure", "jiff"),
        ("lunarlight-moth-azure", "tokio"),
    ]);
    assert_eq!(violations(&TABLE, &listed), []);
    for kind in [Kind::Normal, Kind::Build] {
        for (from, to) in [
            ("lunarlight-moth", "regex"),
            ("lunarlight-moth", "tokio"),
            ("lunarlight-moth-sql", "tokio"),
            ("lunarlight-moth-cli", "tokio"),
            ("lunarlight-moth-tokio", "worker"),
            ("lunarlight-moth-fetch", "worker"),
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

/// The owner's decision: the derives are one optional crate, and no crate
/// of the workspace names it, for its tests either. A crate of Moth is
/// refused by the layers, the derives standing above each, and a crate of
/// the kit by the framework's rule.
#[test]
fn no_crate_names_the_derives_and_they_name_the_crates_whose_traits_they_write() {
    let derive = "lunarlight-moth-derive";
    for kind in [Kind::Normal, Kind::Dev, Kind::Build] {
        for from in [
            "lunarlight-moth",
            "lunarlight-moth-sql",
            "lunarlight-moth-contract",
            "lunarlight-moth-auth",
            "lunarlight-moth-tokio",
            "lunarlight-moth-workers",
            "lunarlight-moth-cli",
        ] {
            let workspace = with(from, dependency(derive, kind));
            assert_eq!(
                violations(&TABLE, &workspace),
                [upward(from, derive)],
                "{from} -> {derive} as {kind}"
            );
        }
        for from in [
            "lunarlight-json",
            "lunarlight-schema",
            "lunarlight-testkit",
            "lunarlight",
            "lunarlight-bridge",
            "lunarlight-check",
        ] {
            let workspace = with(from, dependency(derive, kind));
            assert_eq!(
                violations(&TABLE, &workspace),
                [Violation::Framework {
                    from: from.to_owned(),
                    to: derive.to_owned(),
                }],
                "{from} -> {derive} as {kind}"
            );
        }
    }
    let named = with_each(&[
        (derive, "lunarlight-json"),
        (derive, "proc-macro2"),
        (derive, "quote"),
        (derive, "syn"),
    ]);
    assert_eq!(violations(&TABLE, &named), []);
    let mut tested = placed();
    for package in &mut tested.packages {
        if package.name == derive {
            for to in [
                "lunarlight-moth",
                "lunarlight-moth-sql",
                "lunarlight-moth-contract",
                "serde",
            ] {
                package.dependencies.push(dependency(to, Kind::Dev));
            }
            // A procedural macro runs in the compiler, so what it reaches
            // is in no application: it is held to no rule about runtimes.
            package
                .reaches
                .insert("tokio".to_owned(), vec!["tokio".to_owned()]);
        }
    }
    assert_eq!(violations(&TABLE, &tested), []);
    for kind in [Kind::Normal, Kind::Build] {
        let workspace = with(derive, dependency("serde", kind));
        assert_eq!(
            violations(&TABLE, &workspace),
            [unlisted_by_row(derive, "serde")],
            "{derive} -> serde as {kind}"
        );
    }
    for above in ["lunarlight", "lunarlight-bridge", "lunarlight-check"] {
        let workspace = with_each(&[(derive, above)]);
        assert_eq!(violations(&TABLE, &workspace), [upward(derive, above)]);
    }
}
