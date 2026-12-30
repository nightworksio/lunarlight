use super::*;
use crate::layout::Readme;

#[test]
fn the_layers_are_ordered_as_spec_2_2_orders_them() {
    assert!(Layer::Base < Layer::Values);
    assert!(Layer::Values < Layer::Engines);
    assert!(Layer::Engines < Layer::Edges);
    assert!(Layer::Edges < Layer::Proof);
    assert!(Layer::Proof < Layer::Moth);
    assert!(Layer::Moth < Layer::MothFeatures);
    assert!(Layer::MothFeatures < Layer::MothShared);
    assert!(Layer::MothShared < Layer::MothHosts);
    assert!(Layer::MothHosts < Layer::MothDerive);
    assert!(Layer::MothDerive < Layer::Umbrella);
    assert!(Layer::Umbrella < Layer::Bindings);
    assert!(Layer::Bindings < Layer::Harnesses);
    assert!(Layer::Harnesses < Layer::Tools);
}

#[test]
fn the_core_crates_are_every_component_but_the_adapters_and_the_tooling() {
    let core: Vec<&str> = core_crates().collect();
    assert_eq!(core.len(), 138);
    assert!(core.contains(&"lunarlight-egress"));
    assert!(
        !core
            .iter()
            .any(|name| name.starts_with("lunarlight-egress-"))
    );
    assert!(!core.contains(&"lunarlight-arch"));
}

#[test]
fn the_engines_are_the_crates_of_layer_two() {
    let engines: Vec<&str> = engines().collect();
    assert_eq!(
        engines,
        [
            "lunarlight-slack",
            "lunarlight-redact",
            "lunarlight-openid",
            "lunarlight-webhook",
            "lunarlight-statement",
            "lunarlight-messageformat",
            "lunarlight-catalog",
            "lunarlight-facts",
            "lunarlight-markdown",
            "lunarlight-prose",
            "lunarlight-aws",
            "lunarlight-aws-lambda",
            "lunarlight-feed",
            "lunarlight-signature",
            "lunarlight-oauth",
            "lunarlight-codeowners",
            "lunarlight-hls",
            "lunarlight-ci",
            "lunarlight-oci",
            "lunarlight-sigstore",
            "lunarlight-mail",
            "lunarlight-gateway",
            "lunarlight-forge",
            "lunarlight-config",
            "lunarlight-llm",
            "lunarlight-llm-workers",
            "lunarlight-llm-spin",
            "lunarlight-token",
            "lunarlight-webpush",
            "lunarlight-ical",
            "lunarlight-webauthn",
            "lunarlight-session",
            "lunarlight-registry",
            "lunarlight-crawl",
            "lunarlight-jsonld",
            "lunarlight-translate",
            "lunarlight-mcp",
            "lunarlight-browser",
            "lunarlight-spa",
            "lunarlight-client",
            "lunarlight-shortcuts",
            "lunarlight-parts",
            "lunarlight-dom",
            "lunarlight-leptos",
            "lunarlight-promql",
            "lunarlight-contract",
            "lunarlight-activitypub",
            "lunarlight-chat"
        ]
    );
}

#[test]
fn its_own_clippy_toml_is_for_adapters_tooling_two_ports_golden_files_check_and_extensions() {
    let own: Vec<&str> = COMPONENTS
        .iter()
        .filter(|component| component.bans == Bans::Own)
        .map(|component| component.name)
        .collect();
    assert_eq!(
        own,
        [
            "lunarlight-llm-workers",
            "lunarlight-llm-spin",
            "lunarlight-egress-reqwest",
            "lunarlight-egress-tokio",
            "lunarlight-egress-fetch",
            "lunarlight-egress-wasi",
            "lunarlight-egress-workers",
            "lunarlight-egress-fastly",
            "lunarlight-mcp-tokio",
            "lunarlight-open",
            "lunarlight-store-d1",
            "lunarlight-store-deno-kv",
            "lunarlight-store-durable-object",
            "lunarlight-store-dynamodb",
            "lunarlight-store-postgres",
            "lunarlight-store-spin",
            "lunarlight-store-sqlite",
            "lunarlight-store-fastly-kv",
            "lunarlight-files-std",
            "lunarlight-files-r2",
            "lunarlight-claim-std",
            "lunarlight-daemon-std",
            "lunarlight-arch",
        ]
    );
    let lifting: Vec<(&str, usize)> = COMPONENTS
        .iter()
        .filter_map(|component| match component.bans {
            Bans::Lifts(lifted) => Some((component.name, lifted.len())),
            Bans::Workspace | Bans::Own => None,
        })
        .collect();
    assert_eq!(
        lifting,
        [
            ("lunarlight-secret", 2),
            ("lunarlight-clock", 1),
            ("lunarlight-testkit", 11),
            ("lunarlight-moth-azure", 1),
            ("lunarlight-php", 1),
            ("lunarlight-python", 1),
            ("lunarlight-check", 9),
            ("lunarlight-shots", 10),
            ("lunarlight-bundle", 10),
            ("lunarlight-ask", 1)
        ],
        "rand asks the host through getrandom, which no ban names"
    );
}

/// The rows are built when the crate is compiled, so the makers are run
/// here once more, where a wrong default can be seen.
#[test]
fn each_maker_fills_a_row_with_its_role_and_its_defaults() {
    let row = std::hint::black_box(core)("a", Layer::Values);
    assert_eq!(row.name, "a");
    assert_eq!(row.layer, Layer::Values);
    assert_eq!(row.role, Role::Core);
    assert_eq!(row.siblings.len(), 0);
    assert!(!row.unsafe_allowed);
    assert_eq!(row.bans, Bans::Workspace);

    let row = std::hint::black_box(ambient)("b", Layer::Base, &["std::fs::read"]);
    assert_eq!(
        row,
        Component {
            bans: Bans::Lifts(&["std::fs::read"]),
            ..core("b", Layer::Base)
        }
    );

    let row = std::hint::black_box(adapter)("c", Layer::Edges, "d");
    assert_eq!(row.name, "c");
    assert_eq!(row.layer, Layer::Edges);
    assert_eq!(row.role, Role::Adapter { of: "d" });
    assert_eq!(row.siblings.len(), 0);
    assert!(!row.unsafe_allowed);
    assert_eq!(row.bans, Bans::Own);
    assert!(!row.stops_allowed);

    let row = std::hint::black_box(backend)("g", Layer::Edges, "d");
    assert_eq!(
        row,
        Row::new("g", Layer::Edges, Role::Backend { of: "d" }),
        "a backend is under every ban, as a core crate is"
    );

    let row = std::hint::black_box(harness)("e");
    assert_eq!(row, Row::new("e", Layer::Harnesses, Role::Host));

    let row = std::hint::black_box(at)(3, adapter("f", Layer::Edges, "d"));
    assert_eq!(row.rank, 3);
    assert_eq!(
        Component { rank: 0, ..row },
        adapter("f", Layer::Edges, "d"),
        "a rank changes nothing else of a row"
    );
    assert_eq!(core("a", Layer::Values).rank, 0);
}

/// The rules know the tooling by its role, and SPEC 2.2 by its place
/// outside the layers: the two say the same.
#[test]
fn the_tooling_and_only_the_tooling_is_outside_the_layers() {
    for component in COMPONENTS {
        assert_eq!(
            component.role == Role::Tooling,
            component.layer == Layer::Tooling,
            "{}",
            component.name
        );
    }
    let hosts: Vec<&str> = COMPONENTS
        .iter()
        .filter(|component| component.role == Role::Host)
        .map(|component| component.name)
        .collect();
    assert_eq!(
        hosts,
        [
            "lunarlight-native",
            "lunarlight-stop-tokio",
            "lunarlight-open",
            "lunarlight-prompt",
            "lunarlight-moth-wasi-http",
            "lunarlight-moth-fetch-handler",
            "lunarlight-moth-hyper",
            "lunarlight-moth-tokio",
            "lunarlight-moth-fetch",
            "lunarlight-moth-workers",
            "lunarlight-moth-wasi",
            "lunarlight-moth-spin",
            "lunarlight-moth-fastly",
            "lunarlight-moth-lambda",
            "lunarlight-moth-azure",
            "lunarlight-moth-derive",
            "lunarlight-php",
            "lunarlight-bridge",
            "lunarlight-c",
            "lunarlight-python",
            "lunarlight-wasm",
            "lunarlight-wit",
            "lunarlight-wit-component",
            "lunarlight",
            "lunarlight-fuzz",
            "lunarlight-redact-probe",
            "lunarlight-check",
            "lunarlight-shots",
            "lunarlight-bundle",
            "lunarlight-ask",
        ],
        "every other crate that is not core adapts a component or is its backend, is what the native adapters share, waits for the signals a process stops by, opens a page in the person's browser, is one of Moth's hosts, or is Moth's derives"
    );
    let by_hand: Vec<&str> = COMPONENTS
        .iter()
        .filter(|component| component.readme == Readme::ByHand)
        .map(|component| component.name)
        .collect();
    assert_eq!(
        by_hand,
        ["lunarlight-php", "lunarlight-wasm", "lunarlight-arch"],
        "every other crate's README is its crate doc"
    );
    let stopping: Vec<&str> = COMPONENTS
        .iter()
        .filter(|component| component.stops_allowed)
        .map(|component| component.name)
        .collect();
    assert_eq!(
        stopping,
        ["lunarlight-fuzz"],
        "a fuzz target reports a fault by reaching a panic, and nothing else may"
    );
    let unsafe_allowed: Vec<&str> = COMPONENTS
        .iter()
        .filter(|component| component.unsafe_allowed)
        .map(|component| component.name)
        .collect();
    assert_eq!(
        unsafe_allowed,
        ["lunarlight-php", "lunarlight-c", "lunarlight-wit-component"],
        "SPEC 2.1 allows `unsafe` in the PHP extension, the C ABI and the WIT component's export alone"
    );
    assert!(
        COMPONENTS
            .iter()
            .filter(|component| component.layer >= Layer::Umbrella)
            .all(|component| !component.role.is_core()),
        "the umbrella reaches what its adapters do, a binding is glue to its host and a harness is a program, none of them a core crate"
    );
}

#[test]
fn the_table_names_the_fakes_problem_and_the_runtimes() {
    assert_eq!(TABLE.rows, COMPONENTS);
    assert_eq!(TABLE.workspaces, WORKSPACES);
    assert!(WORKSPACES.contains(&"fuzz"));
    assert!(WORKSPACES.is_sorted_by(|one, next| one < next));
    assert_eq!(TABLE.file, "crates/lunarlight-arch/src/table.rs");
    assert_eq!(TABLE.prefix, "lunarlight-");
    assert_eq!(TABLE.dev_only, [TESTKIT, MOTH_TESTKIT]);
    assert_eq!(TABLE.runs_fakes, ["lunarlight-fuzz"]);
    assert_eq!(TABLE.tested_with, [TESTKIT, CASSETTE]);
    assert_eq!(TABLE.optional_only, [PROBLEM]);
    let runtimes: Vec<&str> = TABLE.runtimes.iter().map(|reach| reach.name).collect();
    assert_eq!(
        runtimes,
        [
            "tokio",
            "async-std",
            "smol",
            "actix-rt",
            "glommio",
            "async-executor",
            "async-global-executor",
            "futures-executor",
            "async-io",
            "mio",
            "async-trait",
            "reqwest",
            "hyper",
        ]
    );
    for reach in TABLE.runtimes {
        assert!(
            !reach.what.is_empty(),
            "{} is not said to be anything",
            reach.name
        );
    }
    assert_eq!(TABLE.refused, []);
    assert_eq!(
        component("lunarlight-http").map(|row| row.siblings),
        Some(&[][..])
    );
    assert_eq!(
        component(UMBRELLA).map(|row| row.layer),
        Some(Layer::Umbrella)
    );
    assert_eq!(component("lunarlight-umbrella"), None);
}

/// CI makes a job of each name, and standalone.sh finds the workspace as
/// `standalone/<name>`, so a name is one directory deep.
#[test]
fn the_workspaces_under_standalone_are_named_by_their_directory() {
    let named: Vec<&str> = standalone().collect();
    assert!(named.contains(&"lunarlight-store-fastly-kv"));
    assert!(!named.contains(&"fuzz"));
    assert_eq!(
        named.len(),
        WORKSPACES
            .iter()
            .filter(|directory| directory.starts_with("standalone/"))
            .count()
    );
    assert!(
        named
            .iter()
            .all(|name| !name.is_empty() && !name.contains('/'))
    );
}

/// A layer the list leaves out is held to no list, so a new layer of
/// core crates would be free to name anything. A core crate whose row
/// keeps a list of its own is held to that one.
#[test]
fn every_layer_with_a_core_crate_lists_its_outside_crates_once_and_in_order() {
    assert_eq!(TABLE.allows, ALLOWS);
    for component in COMPONENTS
        .iter()
        .filter(|row| row.role == Role::Core && row.outside.is_none())
    {
        let lists = ALLOWS
            .iter()
            .filter(|allows| allows.layer == component.layer);
        assert_eq!(lists.count(), 1, "{}", component.name);
    }
    for allows in ALLOWS {
        assert!(
            allows.outside.is_sorted_by(|one, next| one < next),
            "{:?} is not in order, or names a crate twice",
            allows.layer
        );
        for name in allows.outside {
            assert_eq!(component(name), None, "{name} is a row of the table");
            assert!(
                !RUNTIMES.iter().any(|reach| reach.name == *name),
                "{name} is a runtime"
            );
        }
    }
}

#[test]
fn no_crate_is_listed_twice() {
    for component in COMPONENTS {
        let rows = COMPONENTS
            .iter()
            .filter(|other| other.name == component.name);
        assert_eq!(
            rows.count(),
            1,
            "{} is listed more than once",
            component.name
        );
    }
}

/// SPEC 2.1, principle 2: a crate that carries out a port over other
/// ports, and reaches no runtime and no host's library, is a backend, held
/// to every rule of a core crate. Each carries out a port of a core crate of
/// its own layer.
#[test]
fn the_backends_carry_out_a_core_crate_s_port_and_reach_no_runtime() {
    let backends: Vec<(&str, &str)> = COMPONENTS
        .iter()
        .filter_map(|row| match row.role {
            Role::Backend { of } => Some((row.name, of)),
            Role::Core | Role::Adapter { .. } | Role::Host | Role::Tooling => None,
        })
        .collect();
    assert_eq!(
        backends,
        [
            ("lunarlight-aws-lambda", "lunarlight-aws"),
            ("lunarlight-store-postgres-dialect", "lunarlight-store"),
            ("lunarlight-store-sqlite-dialect", "lunarlight-store"),
            ("lunarlight-store-dynamodb", "lunarlight-store"),
            ("lunarlight-store-forge", "lunarlight-store"),
            ("lunarlight-files-s3", "lunarlight-files"),
            ("lunarlight-files-forge", "lunarlight-files"),
        ]
    );
    let core: Vec<&str> = core_crates().collect();
    for (name, of) in backends {
        let (row, carried) = (component(name).unwrap(), component(of).unwrap());
        assert_eq!(carried.role, Role::Core, "{name}");
        assert_eq!(row.layer, carried.layer, "{name}");
        assert!(row.rank > carried.rank, "{name} stands above {of}");
        assert!(core.contains(&name), "{name} is built for wasm32");
        assert!(row.outside.is_none(), "{name} keeps to its layer's list");
    }
}

/// An adapter may carry out a component of a lower layer, as `trace-grpc`
/// carries out `trace`'s sending and `mcp-tokio` serves `mcp`; a backend
/// and a sibling are of their row's own layer.
#[test]
fn every_sibling_and_adapted_component_is_a_row_of_the_same_layer_or_one_below() {
    // What the tooling lists is what its own tests hold the workspace with, of
    // whichever layer.
    let of_a_layer = COMPONENTS
        .iter()
        .filter(|component| component.role != Role::Tooling);
    let mut across = Vec::new();
    for component in of_a_layer {
        for name in component
            .siblings
            .iter()
            .copied()
            .chain(match component.role {
                Role::Backend { of } => Some(of),
                Role::Core | Role::Adapter { .. } | Role::Host | Role::Tooling => None,
            })
        {
            let other = super::component(name).expect("a named crate is in the table");
            assert_eq!(other.layer, component.layer, "{name} is not a sibling");
        }
        if let Role::Adapter { of } = component.role {
            let other = super::component(of).expect("an adapted crate is in the table");
            assert!(other.layer <= component.layer, "{of} is above its adapter");
            if other.layer < component.layer {
                across.push((component.name, of));
            }
        }
    }
    assert_eq!(
        across,
        [
            ("lunarlight-trace-grpc", "lunarlight-trace"),
            ("lunarlight-mcp-tokio", "lunarlight-mcp"),
        ]
    );
}

/// SPEC 2.2, exception 2: the one crate of its own layer a row lists is
/// the adapter `crypto` answers its vectors through, which stands a rank
/// above it and which only its tests name. The tooling lists what its own
/// tests hold the workspace with.
#[test]
fn a_row_lists_the_adapter_crypto_is_tested_with_and_what_the_tooling_tests_with() {
    let listing: Vec<(&str, &[&str])> = COMPONENTS
        .iter()
        .filter(|component| !component.siblings.is_empty())
        .map(|component| (component.name, component.siblings))
        .collect();
    assert_eq!(
        listing,
        [
            ("lunarlight-crypto", &["lunarlight-crypto-rustcrypto"][..]),
            ("lunarlight-arch", &["lunarlight-catalog"][..]),
        ]
    );
}

/// The crates of `layer` that name one of it, each with its rank, in the
/// table's order.
fn ranked(layer: Layer) -> Vec<(&'static str, u8)> {
    COMPONENTS
        .iter()
        .filter(|component| component.layer == layer && component.rank > 0)
        .map(|component| {
            (
                component
                    .name
                    .strip_prefix(PREFIX)
                    .unwrap_or(component.name),
                component.rank,
            )
        })
        .collect()
}

/// The rank of every crate that names one of its own layer, layer by
/// layer in the table's order. `graph::ranks` holds each to the workspace's
/// manifests; this is the table as SPEC 2.2's diagram writes it, up to the
/// engines.
#[test]
fn every_rank_above_the_lowest_is_the_one_spec_2_2_writes() {
    assert_eq!(
        ranked(Layer::Base),
        [
            ("secret", 2),
            ("withheld", 1),
            ("clock", 1),
            ("rand", 2),
            ("lines", 1),
            ("glob", 1),
            ("shown", 2),
            ("forges", 1),
            ("ip", 1),
            ("cbor", 1),
            ("units", 1),
            ("idna", 1),
            ("textmark", 1),
        ]
    );
    assert_eq!(
        ranked(Layer::Values),
        [
            ("http", 1),
            ("socket", 2),
            ("locale", 1),
            ("xml", 1),
            ("ident", 1),
            ("gitconfig", 1),
            ("re2", 1),
            ("tar", 1),
            ("gzip", 1),
            ("csv", 1),
            ("merge", 1),
            ("url", 1),
            ("settings", 1),
            ("json", 1),
            ("yaml", 1),
            ("toml", 1),
            ("wrangler", 2),
            ("crypto", 2),
            ("sse", 2),
            ("version", 1),
            ("schedule", 1),
            ("codegen", 3),
            ("typed", 4),
            ("cloudevents", 4),
            ("log", 4),
            ("schema", 2),
            ("exposition", 2),
            ("trace", 3),
            ("crypto-rustcrypto", 3),
            ("crypto-native", 4),
            ("crypto-webcrypto", 4),
        ]
    );
    assert_eq!(
        ranked(Layer::Engines),
        [
            ("webhook", 1),
            ("catalog", 1),
            ("aws-lambda", 1),
            ("mail", 1),
            ("gateway", 1),
            ("llm", 1),
            ("llm-workers", 2),
            ("llm-spin", 2),
            ("dom", 1),
            ("leptos", 2),
            ("contract", 1),
            ("activitypub", 1),
            ("chat", 2),
        ]
    );
}

/// The same from the edges up: the adapters, Moth's mail, the bindings, and
/// no rank in any layer the two tests do not name.
#[test]
fn every_rank_above_the_engines_is_the_one_spec_2_2_writes() {
    assert_eq!(
        ranked(Layer::Edges),
        [
            ("egress-reqwest", 2),
            ("egress-tokio", 2),
            ("egress-fetch", 1),
            ("egress-wasi", 1),
            ("egress-workers", 1),
            ("egress-fastly", 1),
            ("trace-grpc", 2),
            ("native", 1),
            ("mcp-tokio", 1),
            ("cache", 1),
            ("audit", 1),
            ("store-js", 2),
            ("store-postgres-dialect", 1),
            ("store-sqlite-dialect", 1),
            ("store-d1", 3),
            ("store-deno-kv", 3),
            ("store-durable-object", 3),
            ("store-dynamodb", 1),
            ("store-forge", 1),
            ("store-postgres", 2),
            ("store-spin", 2),
            ("store-sqlite", 2),
            ("store-fastly-kv", 1),
            ("files-std", 1),
            ("files-s3", 1),
            ("files-r2", 1),
            ("files-forge", 1),
            ("claim", 1),
            ("claim-std", 2),
            ("daemon", 1),
            ("daemon-std", 2),
            ("queue", 1),
            ("sql", 1),
            ("ledger", 1),
            ("workflow", 1),
            ("mailer", 1),
            ("signin", 1),
            ("signin-mailer", 2),
            ("tuf", 1),
            ("webhook-sender", 2),
        ]
    );
    assert_eq!(ranked(Layer::Proof), [("testkit", 1)]);
    assert_eq!(ranked(Layer::MothFeatures), [("moth-testkit", 1)]);
    assert_eq!(
        ranked(Layer::Bindings),
        [
            ("php", 1),
            ("c", 1),
            ("python", 1),
            ("wasm", 1),
            ("wit", 1),
            ("wit-component", 2)
        ]
    );
    let elsewhere: Vec<&str> = COMPONENTS
        .iter()
        .filter(|component| {
            component.rank > 0
                && ![
                    Layer::Base,
                    Layer::Values,
                    Layer::Engines,
                    Layer::Edges,
                    Layer::Proof,
                    Layer::MothFeatures,
                    Layer::Bindings,
                ]
                .contains(&component.layer)
        })
        .map(|component| component.name)
        .collect();
    assert_eq!(elsewhere, Vec::<&str>::new(), "no other layer has a rank");
}

/// What a crate's tests run over is a runtime adapter of its own layer,
/// which its rank is not counted from: `queue`, `sql`, `ledger` and
/// `webhook-sender` are each tested over a real store, and stand only above what they ship
/// with.
#[test]
fn what_a_crate_s_tests_run_over_is_an_adapter_of_its_own_layer() {
    let mut over = Vec::new();
    for component in COMPONENTS {
        for name in component.tested_over {
            let other = super::component(name).expect("what tests run over is in the table");
            assert_eq!(other.layer, component.layer, "{name} is of another layer");
            assert!(
                matches!(other.role, Role::Adapter { .. }),
                "{name} is no runtime adapter"
            );
            over.push((component.name, *name));
        }
    }
    assert_eq!(
        over,
        [
            ("lunarlight-queue", "lunarlight-store-sqlite"),
            ("lunarlight-queue", "lunarlight-store-spin"),
            ("lunarlight-sql", "lunarlight-store-sqlite"),
            ("lunarlight-ledger", "lunarlight-store-sqlite"),
            ("lunarlight-webhook-sender", "lunarlight-store-sqlite"),
        ]
    );
}

#[test]
fn the_umbrella_and_the_bindings_carry_components_with_a_feature_per_layer() {
    let names: Vec<(&str, bool)> = CARRIERS
        .crates
        .iter()
        .map(|carrier| (carrier.name, carrier.whole))
        .collect();
    assert_eq!(
        names,
        [
            ("lunarlight", true),
            ("lunarlight-php", false),
            ("lunarlight-bridge", false),
            ("lunarlight-c", false),
            ("lunarlight-python", false),
            ("lunarlight-wasm", false)
        ]
    );
    assert_eq!(CARRIERS.layers, LAYER_FEATURES);
    let layers: Vec<Layer> = LAYER_FEATURES.iter().map(|(layer, _)| *layer).collect();
    assert_eq!(
        layers,
        [
            Layer::Base,
            Layer::Values,
            Layer::Engines,
            Layer::Edges,
            Layer::Proof
        ],
        "every layer of components, and only those"
    );
    assert_eq!(CARRIERS.across, ["js", "problem", "system"]);
}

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
            ("lunarlight-moth-contract", &["http"][..]),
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

/// No core crate of the kit keeps a list of the outside crates it may name:
/// it is held to its layer's. Two adapters of the kit keep one.
#[test]
fn only_the_kit_adapters_that_need_one_list_their_outside_crates() {
    assert!(
        COMPONENTS
            .iter()
            .filter(|row| !FRAMEWORK.contains(&row.layer) && row.role.is_core())
            .all(|row| row.outside.is_none()),
        "a core crate or a backend of the kit is held to its layer's list"
    );
    let kept: Vec<&str> = COMPONENTS
        .iter()
        .filter(|row| !FRAMEWORK.contains(&row.layer) && row.outside.is_some())
        .map(|row| row.name)
        .collect();
    assert_eq!(kept, ["lunarlight-egress-fastly"]);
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
