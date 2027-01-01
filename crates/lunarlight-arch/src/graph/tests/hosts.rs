//! The host crates and the adapters that bind a runtime: who may name them.

use super::*;

fn host(from: &str, to: &str, kind: Kind) -> Violation {
    Violation::Host {
        from: from.to_owned(),
        to: to.to_owned(),
        kind,
    }
}

/// SPEC 2.2: the opener starts a process, so no core crate names it. No
/// runtime rule sees it, since it reaches none, so the host rule alone
/// holds it, and with it the host crates of the kit that bind tokio.
#[test]
fn a_core_crate_names_a_host_crate_only_for_its_tests() {
    let hosts = [
        "lunarlight-open",
        "lunarlight-native",
        "lunarlight-stop-tokio",
    ];
    for from in [
        "lunarlight-doctor",
        "lunarlight-moth",
        "lunarlight-moth-sql",
    ] {
        for to in hosts {
            let workspace = with(from, dependency(to, Kind::Dev));
            assert_eq!(violations(&TABLE, &workspace), [], "{from} -> {to}");
            for kind in [Kind::Normal, Kind::Build] {
                let workspace = with(from, dependency(to, kind));
                assert_eq!(
                    violations(&TABLE, &workspace),
                    [host(from, to, kind)],
                    "{from} -> {to} as {kind}"
                );
            }
        }
    }
    let optional = Dependency {
        optional: true,
        ..dependency("lunarlight-open", Kind::Normal)
    };
    assert_eq!(
        violations(&TABLE, &with("lunarlight-moth", optional)),
        [host("lunarlight-moth", "lunarlight-open", Kind::Normal)],
        "behind a feature it is still carried by whoever turns the feature on"
    );
}

/// An adapter of a component in a lower layer binds tokio as a host crate
/// does, and is refused as the adapter it is.
#[test]
fn a_core_crate_names_an_adapter_of_a_lower_layer_s_crate_only_for_its_tests() {
    for from in ["lunarlight-doctor", "lunarlight-moth"] {
        for to in ["lunarlight-mcp-tokio", "lunarlight-trace-grpc"] {
            let workspace = with(from, dependency(to, Kind::Dev));
            assert_eq!(violations(&TABLE, &workspace), [], "{from} -> {to}");
            for kind in [Kind::Normal, Kind::Build] {
                let workspace = with(from, dependency(to, kind));
                assert_eq!(
                    violations(&TABLE, &workspace),
                    [adapter(from, to, kind)],
                    "{from} -> {to} as {kind}"
                );
            }
        }
    }
}

#[test]
fn an_adapter_and_a_host_may_name_a_host_crate() {
    for (from, to) in [
        ("lunarlight-egress-tokio", "lunarlight-native"),
        ("lunarlight-mcp-tokio", "lunarlight-stop-tokio"),
        ("lunarlight-trace-grpc", "lunarlight-native"),
        ("lunarlight-moth-tokio", "lunarlight-stop-tokio"),
        ("lunarlight", "lunarlight-open"),
    ] {
        let workspace = with(from, dependency(to, Kind::Normal));
        assert_eq!(violations(&TABLE, &workspace), [], "{from} -> {to}");
    }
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
