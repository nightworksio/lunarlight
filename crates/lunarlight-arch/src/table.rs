//! The one table that places every crate of the workspace.
//!
//! Every rule in this crate reads its facts from here: which layer a crate
//! is in, whether it is a core crate or a runtime adapter, which crates of
//! its own layer it may name, whether it may hold `unsafe`, and which of the
//! workspace's bans on ambient I/O it is under. A package
//! that adds or moves a crate changes a row of [`COMPONENTS`] and nothing
//! else. SPEC 2.2 is the prose form of this table, and the two change
//! together.

/// The layers of SPEC 2.2, lowest first.
///
/// The order of the variants is the order of the layers: a crate may name a
/// crate whose layer compares as less than its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Layer {
    /// L0: `secret`, `clock`, `rand`.
    Base,
    /// L1: `http`, `problem`, `locale`, `xml`.
    Values,
    /// L2: `redact`, `webhook`, `statement`, `messageformat`, `facts`. These
    /// are the engines, and they answer the shared vectors. All but `facts`
    /// also exist in PHP and TypeScript.
    Engines,
    /// L3: `egress`, `pace` and `store`, and the runtime adapters of
    /// `egress` and `store`.
    Edges,
    /// L4: `testkit`, `cassette`, `doctor`.
    Proof,
    /// Outside the order: the tooling that checks the workspace. It names no
    /// component, and no component names it.
    Tooling,
}

/// What a crate is allowed to be built on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// A core crate: it reaches no async runtime and no HTTP client, and it
    /// builds for `wasm32-unknown-unknown` and `wasm32-wasip2`.
    Core,
    /// A runtime adapter of the named component. It exists so that the
    /// runtime stays out of that component, and so it is exempt from the
    /// no-runtime rule and from the wasm32 builds (SPEC 2.1, principle 2).
    Adapter {
        /// The component it adapts, which it may name although the two share
        /// a layer.
        of: &'static str,
    },
    /// Tooling that runs on a developer's machine and in CI only.
    Tooling,
}

/// One row of the table: a crate and its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Component {
    /// The crate's package name.
    pub name: &'static str,
    /// The layer it is in.
    pub layer: Layer,
    /// Whether it is a core crate, a runtime adapter or tooling.
    pub role: Role,
    /// The crates of its own layer it may name. SPEC 2.2 lists each one
    /// under "exceptions to the layer rule", with its reason.
    pub siblings: &'static [&'static str],
    /// Whether it may hold `unsafe`, each block under a `// SAFETY:` line.
    /// Only the PHP extension's FFI will (AGENTS.md, rule 5).
    pub unsafe_allowed: bool,
    /// Which of the workspace's bans on ambient I/O it is under, and so
    /// whether it carries a `clippy.toml` of its own.
    pub bans: Bans,
}

/// Which of the bans in the workspace's `clippy.toml` a crate is under.
///
/// Clippy reads the nearest `clippy.toml` and no other, so a crate with a
/// file of its own is under the bans that file repeats and no others. A
/// copy made by hand drifts from the root's file the first time a ban is
/// added there, so what a copy may leave out is declared here and checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bans {
    /// Every ban: the crate carries no `clippy.toml` of its own.
    Workspace,
    /// Every ban but the ones listed: the crate carries a `clippy.toml` that
    /// is the workspace's without exactly these, each named by the path it
    /// bans. It may ban more, and it keeps every other setting.
    Lifts(&'static [&'static str]),
    /// Whatever its own `clippy.toml` says, if it carries one. Reaching the
    /// outside is the purpose of a runtime adapter and of the tooling.
    Own,
}

const fn core(name: &'static str, layer: Layer) -> Component {
    Component {
        name,
        layer,
        role: Role::Core,
        siblings: &[],
        unsafe_allowed: false,
        bans: Bans::Workspace,
    }
}

/// A core crate whose purpose includes a reach into the host that the
/// workspace's `clippy.toml` bans everywhere else. It carries a
/// `clippy.toml` of its own that repeats every ban but `lifted`, and the
/// comment at the top of that file says why each is needed.
const fn ambient(name: &'static str, layer: Layer, lifted: &'static [&'static str]) -> Component {
    Component {
        bans: Bans::Lifts(lifted),
        ..core(name, layer)
    }
}

const fn adapter(name: &'static str, layer: Layer, of: &'static str) -> Component {
    Component {
        name,
        layer,
        role: Role::Adapter { of },
        siblings: &[],
        unsafe_allowed: false,
        bans: Bans::Own,
    }
}

/// Every crate of the workspace. A crate that is not listed here fails the
/// placement rule, and so does a row whose crate no longer exists.
pub const COMPONENTS: &[Component] = &[
    // The environment-backed `Secrets` reads the environment and the files
    // it names.
    ambient(
        "lunarlight-secret",
        Layer::Base,
        &["std::env::vars_os", "std::fs::read_to_string"],
    ),
    // The system clock reads the host's time.
    ambient(
        "lunarlight-clock",
        Layer::Base,
        &["std::time::SystemTime::now"],
    ),
    // The system source of random bytes asks the host through getrandom,
    // which the workspace's file does not ban.
    core("lunarlight-rand", Layer::Base),
    Component {
        // `http` converts its error into a `Problem` behind its `problem`
        // feature, a sideways edge SPEC 2.2 lists.
        siblings: &[PROBLEM],
        ..core("lunarlight-http", Layer::Values)
    },
    core(PROBLEM, Layer::Values),
    Component {
        // `locale` converts its error in the same way, behind the same
        // feature.
        siblings: &[PROBLEM],
        ..core("lunarlight-locale", Layer::Values)
    },
    Component {
        // `xml` converts its error in the same way, behind the same feature.
        siblings: &[PROBLEM],
        ..core("lunarlight-xml", Layer::Values)
    },
    core("lunarlight-redact", Layer::Engines),
    core("lunarlight-webhook", Layer::Engines),
    core("lunarlight-statement", Layer::Engines),
    core("lunarlight-messageformat", Layer::Engines),
    core("lunarlight-facts", Layer::Engines),
    core("lunarlight-egress", Layer::Edges),
    adapter(
        "lunarlight-egress-reqwest",
        Layer::Edges,
        "lunarlight-egress",
    ),
    adapter("lunarlight-egress-fetch", Layer::Edges, "lunarlight-egress"),
    adapter("lunarlight-egress-spin", Layer::Edges, "lunarlight-egress"),
    core("lunarlight-pace", Layer::Edges),
    core("lunarlight-store", Layer::Edges),
    adapter("lunarlight-store-d1", Layer::Edges, "lunarlight-store"),
    adapter("lunarlight-store-deno-kv", Layer::Edges, "lunarlight-store"),
    adapter(
        "lunarlight-store-durable-object",
        Layer::Edges,
        "lunarlight-store",
    ),
    adapter(
        "lunarlight-store-dynamodb",
        Layer::Edges,
        "lunarlight-store",
    ),
    adapter(
        "lunarlight-store-postgres",
        Layer::Edges,
        "lunarlight-store",
    ),
    adapter("lunarlight-store-sqlite", Layer::Edges, "lunarlight-store"),
    core(TESTKIT, Layer::Proof),
    core("lunarlight-cassette", Layer::Proof),
    core("lunarlight-doctor", Layer::Proof),
    Component {
        name: "lunarlight-arch",
        layer: Layer::Tooling,
        role: Role::Tooling,
        siblings: &[],
        unsafe_allowed: false,
        // It reads the manifests and the sources from disk.
        bans: Bans::Own,
    },
];

/// The crate of fakes and conformance suites. It is only ever a
/// dev-dependency, and as one it may be named from any layer: a fake of a
/// port is how the crate that declares the port tests itself.
pub const TESTKIT: &str = "lunarlight-testkit";

/// The crate of explained problems. A dependency on it is always optional,
/// so that no component forces it on anyone (SPEC 2.1, principle 5).
pub const PROBLEM: &str = "lunarlight-problem";

/// The crates a core crate may not reach through its normal dependencies:
/// the async runtimes, the macro that boxes every future, and the HTTP
/// stack that brings a runtime with it.
pub const RUNTIMES: &[&str] = &["tokio", "async-std", "async-trait", "reqwest", "hyper"];

/// What every vector directory and every package name starts with.
pub const PREFIX: &str = "lunarlight-";

/// The row for `name`, if the table places it.
#[must_use]
pub fn component(name: &str) -> Option<&'static Component> {
    COMPONENTS.iter().find(|component| component.name == name)
}

/// The core crates, in the table's order. These are the crates the wasm32
/// builds compile and the no-runtime rule reads.
pub fn core_crates() -> impl Iterator<Item = &'static str> {
    COMPONENTS
        .iter()
        .filter(|component| component.role == Role::Core)
        .map(|component| component.name)
}

/// The engines, in the table's order. A change to one of these brings a
/// change to its vectors.
pub fn engines() -> impl Iterator<Item = &'static str> {
    COMPONENTS
        .iter()
        .filter(|component| component.layer == Layer::Engines)
        .map(|component| component.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_layers_are_ordered_as_spec_2_2_orders_them() {
        assert!(Layer::Base < Layer::Values);
        assert!(Layer::Values < Layer::Engines);
        assert!(Layer::Engines < Layer::Edges);
        assert!(Layer::Edges < Layer::Proof);
    }

    #[test]
    fn the_core_crates_are_every_component_but_the_adapters_and_the_tooling() {
        let core: Vec<&str> = core_crates().collect();
        assert_eq!(core.len(), 18);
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
                "lunarlight-facts"
            ]
        );
    }

    #[test]
    fn a_clippy_toml_of_its_own_is_for_the_adapters_the_tooling_and_two_base_ports() {
        let own: Vec<&str> = COMPONENTS
            .iter()
            .filter(|component| component.bans == Bans::Own)
            .map(|component| component.name)
            .collect();
        assert_eq!(
            own,
            [
                "lunarlight-egress-reqwest",
                "lunarlight-egress-fetch",
                "lunarlight-egress-spin",
                "lunarlight-store-d1",
                "lunarlight-store-deno-kv",
                "lunarlight-store-durable-object",
                "lunarlight-store-dynamodb",
                "lunarlight-store-postgres",
                "lunarlight-store-sqlite",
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
            [("lunarlight-secret", 2), ("lunarlight-clock", 1)],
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
                Role::Core | Role::Tooling => None,
            };
            for name in component.siblings.iter().copied().chain(adapted) {
                let other = super::component(name).expect("a named crate is in the table");
                assert_eq!(other.layer, component.layer, "{name} is not a sibling");
            }
        }
    }
}
