use super::*;

#[test]
fn the_layers_are_ordered_as_spec_2_2_orders_them() {
    assert!(Layer::Base < Layer::Values);
    assert!(Layer::Values < Layer::Engines);
    assert!(Layer::Engines < Layer::Edges);
    assert!(Layer::Edges < Layer::Proof);
    assert!(Layer::Proof < Layer::Umbrella);
    assert!(Layer::Umbrella < Layer::Bindings);
    assert!(Layer::Bindings < Layer::Harnesses);
    assert!(Layer::Harnesses < Layer::Tools);
}

#[test]
fn the_core_crates_are_every_component_but_the_adapters_and_the_tooling() {
    let core: Vec<&str> = core_crates().collect();
    assert_eq!(core.len(), 62);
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
            "lunarlight-redact",
            "lunarlight-webhook",
            "lunarlight-statement",
            "lunarlight-messageformat",
            "lunarlight-facts",
            "lunarlight-markdown",
            "lunarlight-aws",
            "lunarlight-feed",
            "lunarlight-signature",
            "lunarlight-oauth",
            "lunarlight-codeowners",
            "lunarlight-hls",
            "lunarlight-ci",
            "lunarlight-oci",
            "lunarlight-mail",
            "lunarlight-gateway",
            "lunarlight-forge",
            "lunarlight-config",
            "lunarlight-llm",
            "lunarlight-token",
            "lunarlight-webpush",
            "lunarlight-ical",
            "lunarlight-webauthn",
            "lunarlight-registry"
        ]
    );
}

#[test]
fn its_own_clippy_toml_is_for_adapters_tooling_two_ports_golden_files_check_and_extension() {
    let own: Vec<&str> = COMPONENTS
        .iter()
        .filter(|component| component.bans == Bans::Own)
        .map(|component| component.name)
        .collect();
    assert_eq!(
        own,
        [
            "lunarlight-egress-reqwest",
            "lunarlight-egress-tokio",
            "lunarlight-egress-fetch",
            "lunarlight-egress-spin",
            "lunarlight-egress-workers",
            "lunarlight-store-d1",
            "lunarlight-store-deno-kv",
            "lunarlight-store-durable-object",
            "lunarlight-store-dynamodb",
            "lunarlight-store-forge",
            "lunarlight-store-postgres",
            "lunarlight-store-spin",
            "lunarlight-store-sqlite",
            "lunarlight-store-fastly-kv",
            "lunarlight-files-std",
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
            ("lunarlight-testkit", 8),
            ("lunarlight-php", 1),
            ("lunarlight-check", 9)
        ],
        "rand asks the host through getrandom, which no ban names"
    );
}

/// The rows are built when the crate is compiled, so the three makers
/// are run here once more, where a wrong default can be seen.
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

    let row = std::hint::black_box(harness)("e");
    assert_eq!(row, Row::new("e", Layer::Harnesses, Role::Host));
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
            "lunarlight-php",
            "lunarlight-bridge",
            "lunarlight-wasm",
            "lunarlight",
            "lunarlight-fuzz",
            "lunarlight-redact-probe",
            "lunarlight-check",
        ],
        "every other crate that is not core adapts a component, or is what the native adapters share"
    );
    let by_hand: Vec<&str> = COMPONENTS
        .iter()
        .filter(|component| component.readme_by_hand)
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
        ["lunarlight-php"],
        "SPEC 2.1 allows `unsafe` in the PHP extension alone"
    );
    assert!(
        COMPONENTS
            .iter()
            .filter(|component| component.layer >= Layer::Umbrella)
            .all(|component| component.role != Role::Core),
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
    assert_eq!(TABLE.dev_only, [TESTKIT]);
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
        Some(&[PROBLEM][..])
    );
    assert_eq!(
        component(UMBRELLA).map(|row| row.layer),
        Some(Layer::Umbrella)
    );
    assert_eq!(component("lunarlight-umbrella"), None);
}

/// A layer the list leaves out is held to no list, so a new layer of
/// core crates would be free to name anything.
#[test]
fn every_layer_with_a_core_crate_lists_its_outside_crates_once_and_in_order() {
    assert_eq!(TABLE.allows, ALLOWS);
    for component in COMPONENTS.iter().filter(|row| row.role == Role::Core) {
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

#[test]
fn every_sibling_and_adapted_component_is_a_row_of_the_same_layer() {
    for component in COMPONENTS {
        let adapted = match component.role {
            Role::Adapter { of } => Some(of),
            Role::Core | Role::Host | Role::Tooling => None,
        };
        for name in component.siblings.iter().copied().chain(adapted) {
            let other = super::component(name).expect("a named crate is in the table");
            assert_eq!(other.layer, component.layer, "{name} is not a sibling");
        }
    }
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
