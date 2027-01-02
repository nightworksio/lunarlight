//! Moth's rows: what each of its crates is, what it may name and what it
//! is built for.

use super::*;

/// Moth's crates, in the table's order.
fn moth() -> impl Iterator<Item = &'static Component> {
    COMPONENTS
        .iter()
        .filter(|row| FRAMEWORK.contains(&row.layer))
}

/// ADR-0012: Moth is the framework, its core and its feature crates are core
/// crates, which the wasm32 builds compile and the rule about runtimes
/// holds, and its hosts and the crates the hosts of one runtime share are
/// host crates, which may reach a runtime. Its derives are procedural
/// macros, built for the machine that compiles, so no core crate either.
#[test]
fn moth_s_core_and_features_are_core_crates_and_its_hosts_are_hosts() {
    assert_eq!(TABLE.framework, FRAMEWORK);
    assert_eq!(
        FRAMEWORK,
        [
            Layer::Moth,
            Layer::MothFeatures,
            Layer::MothShared,
            Layer::MothHosts,
            Layer::MothDerive
        ]
    );
    let placed: Vec<(&str, Layer, Role)> =
        moth().map(|row| (row.name, row.layer, row.role)).collect();
    assert_eq!(
        placed,
        [
            ("lunarlight-moth", Layer::Moth, Role::Core),
            ("lunarlight-moth-sql", Layer::MothFeatures, Role::Core),
            ("lunarlight-moth-queue", Layer::MothFeatures, Role::Core),
            ("lunarlight-moth-workflow", Layer::MothFeatures, Role::Core),
            ("lunarlight-moth-webhook", Layer::MothFeatures, Role::Core),
            ("lunarlight-moth-auth", Layer::MothFeatures, Role::Core),
            ("lunarlight-moth-otel", Layer::MothFeatures, Role::Core),
            ("lunarlight-moth-contract", Layer::MothFeatures, Role::Core),
            ("lunarlight-moth-files", Layer::MothFeatures, Role::Core),
            ("lunarlight-moth-spa", Layer::MothFeatures, Role::Core),
            ("lunarlight-moth-locale", Layer::MothFeatures, Role::Core),
            ("lunarlight-moth-mcp", Layer::MothFeatures, Role::Core),
            ("lunarlight-moth-testkit", Layer::MothFeatures, Role::Core),
            ("lunarlight-moth-wasi-http", Layer::MothShared, Role::Host),
            (
                "lunarlight-moth-fetch-handler",
                Layer::MothShared,
                Role::Host
            ),
            ("lunarlight-moth-hyper", Layer::MothShared, Role::Host),
            ("lunarlight-moth-tokio", Layer::MothHosts, Role::Host),
            ("lunarlight-moth-fetch", Layer::MothHosts, Role::Host),
            ("lunarlight-moth-workers", Layer::MothHosts, Role::Host),
            ("lunarlight-moth-wasi", Layer::MothHosts, Role::Host),
            ("lunarlight-moth-spin", Layer::MothHosts, Role::Host),
            ("lunarlight-moth-fastly", Layer::MothHosts, Role::Host),
            ("lunarlight-moth-lambda", Layer::MothHosts, Role::Host),
            ("lunarlight-moth-azure", Layer::MothHosts, Role::Host),
            ("lunarlight-moth-cli", Layer::MothHosts, Role::Core),
            ("lunarlight-moth-derive", Layer::MothDerive, Role::Host),
        ]
    );
    let core: Vec<&str> = core_crates().collect();
    for row in moth().filter(|row| row.role == Role::Core) {
        assert!(core.contains(&row.name), "{} is built for wasm32", row.name);
    }
    for row in moth() {
        assert!(TABLE.in_framework(row.name), "{}", row.name);
        // A test that has node start a host lifts the ban on starting a
        // process for itself alone, and no crate of Moth lifts it. Azure's
        // Functions host says the route prefix of its application in the
        // environment, where that host crate alone reads it.
        let bans = match row.name {
            "lunarlight-moth-azure" => Bans::Lifts(&["std::env::vars_os"]),
            _ => Bans::Workspace,
        };
        assert_eq!(row.bans, bans, "{}", row.name);
        assert!(!row.unsafe_allowed, "{}", row.name);
        assert!(!row.stops_allowed, "{}", row.name);
        assert_eq!(row.readme, Readme::CrateDoc, "{}", row.name);
    }
    assert!(!TABLE.in_framework(UMBRELLA));
    assert!(!TABLE.in_framework("lunarlight-testkit"));
}

/// ADR-0012, decision 4: every crate of Moth keeps its own list of the
/// outside crates it may name, in order and naming no crate of the table,
/// and only a host's names a runtime.
#[test]
fn every_crate_of_moth_lists_its_outside_crates_and_only_a_host_a_runtime() {
    for row in moth() {
        let listed = row.outside.expect("a crate of Moth keeps its own list");
        assert!(
            listed.is_sorted_by(|one, next| one < next),
            "{}'s list is not in order, or names a crate twice",
            row.name
        );
        for name in listed {
            assert_eq!(component(name), None, "{name} is a row of the table");
            let runtime = RUNTIMES.iter().any(|reach| reach.name == *name);
            assert!(
                !runtime || row.role == Role::Host,
                "{} lists {name}, a runtime, and is no host",
                row.name
            );
        }
    }
    let lists: Vec<(&str, &[&str])> = moth()
        .filter_map(|row| Some((row.name, row.outside?)))
        .filter(|(_, listed)| !listed.is_empty())
        .collect();
    assert_eq!(
        lists,
        [
            ("lunarlight-moth", &["http", "serde", "serde_json"][..]),
            ("lunarlight-moth-sql", &["http"][..]),
            ("lunarlight-moth-webhook", &["http"][..]),
            ("lunarlight-moth-auth", &["http"][..]),
            ("lunarlight-moth-otel", &["http"][..]),
            ("lunarlight-moth-contract", &["http", "serde"][..]),
            ("lunarlight-moth-files", &["http"][..]),
            ("lunarlight-moth-spa", &["http"][..]),
            ("lunarlight-moth-locale", &["http"][..]),
            ("lunarlight-moth-mcp", &["http", "serde"][..]),
            ("lunarlight-moth-testkit", &["http"][..]),
            ("lunarlight-moth-wasi-http", &["http", "wasip2"][..]),
            (
                "lunarlight-moth-fetch-handler",
                &[
                    "http",
                    "js-sys",
                    "send_wrapper",
                    "wasm-bindgen",
                    "wasm-bindgen-futures",
                    "web-sys",
                ][..],
            ),
            (
                "lunarlight-moth-hyper",
                &["http", "hyper", "hyper-util", "tokio", "tokio-rustls"][..]
            ),
            (
                "lunarlight-moth-tokio",
                &["http", "hyper", "hyper-util", "tokio", "tokio-rustls"][..]
            ),
            (
                "lunarlight-moth-fetch",
                &[
                    "js-sys",
                    "send_wrapper",
                    "wasm-bindgen",
                    "wasm-bindgen-futures",
                    "web-sys",
                ][..],
            ),
            (
                "lunarlight-moth-workers",
                &[
                    "http",
                    "js-sys",
                    "send_wrapper",
                    "wasm-bindgen",
                    "wasm-bindgen-futures",
                    "worker",
                ][..],
            ),
            ("lunarlight-moth-wasi", &["wasip2"][..]),
            (
                "lunarlight-moth-spin",
                &["http", "wasip2", "wit-bindgen"][..]
            ),
            ("lunarlight-moth-fastly", &["fastly", "http"][..]),
            ("lunarlight-moth-lambda", &["http", "jiff", "tokio"][..]),
            ("lunarlight-moth-azure", &["http", "jiff", "tokio"][..]),
            ("lunarlight-moth-cli", &["clap", "jiff"][..]),
            (
                "lunarlight-moth-derive",
                &["proc-macro2", "quote", "syn"][..]
            ),
        ]
    );
}

/// A host of Moth, and a crate the hosts of one runtime share, is built in
/// CI for the target it runs on, which the table says for each of them and
/// for nothing else: `moth-cli`, on the hosts' line, is a core crate, which
/// the wasm32 builds compile.
#[test]
fn every_host_of_moth_names_the_target_it_runs_on() {
    let hosted = [Layer::MothShared, Layer::MothHosts];
    let hosts: Vec<&str> = COMPONENTS
        .iter()
        .filter(|row| hosted.contains(&row.layer) && row.role == Role::Host)
        .map(|row| row.name)
        .collect();
    let targeted: Vec<&str> = TARGETS.iter().map(|(name, _)| *name).collect();
    assert_eq!(targeted, hosts);
    let places = [
        "host",
        "wasm32-unknown-unknown",
        "wasm32-wasip1",
        "wasm32-wasip2",
    ];
    for (name, target) in TARGETS {
        assert!(places.contains(target), "{name} is built for {target}");
    }
}

/// The owner's decision: one optional crate of derives, which no crate of
/// Moth names. It is alone in the highest layer of the framework, so the
/// layers refuse an edge to it from every crate of Moth, and the framework
/// one from every crate outside; it is no core crate, so no wasm32 build
/// compiles it; and the outside crates it lists are those a procedural
/// macro is written with.
#[test]
fn the_derives_stand_alone_above_every_other_crate_of_moth() {
    let derive = component("lunarlight-moth-derive").expect("the derives have a row");
    assert_eq!(derive.layer, Layer::MothDerive);
    assert_eq!(derive.role, Role::Host);
    assert_eq!(derive.outside, Some(&["proc-macro2", "quote", "syn"][..]));
    assert_eq!(derive.siblings.len(), 0);
    assert_eq!(derive.adapters.len(), 0);
    let beside: Vec<&str> = COMPONENTS
        .iter()
        .filter(|row| row.layer == Layer::MothDerive)
        .map(|row| row.name)
        .collect();
    assert_eq!(beside, ["lunarlight-moth-derive"]);
    for row in moth().filter(|row| row.name != derive.name) {
        assert!(
            row.layer < derive.layer,
            "{} is below the derives",
            row.name
        );
    }
    assert!(!core_crates().any(|name| name == derive.name));
    assert!(!TARGETS.iter().any(|(name, _)| *name == derive.name));
}
