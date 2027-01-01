//! The shape of a table that places every crate of a workspace.
//!
//! The rules in this crate judge a workspace against a [`Table`] the caller
//! hands them, and read no facts of their own. Lunarlight's table is one
//! such value, [`crate::table::TABLE`]; another workspace writes its own,
//! with its own layers, and is judged by the same code. A table is plain
//! data, built when the crate that holds it is compiled, so a rule stays a
//! pure function of the table and the workspace.
//!
//! A layer is any type with an order: the caller's own enum, whose variants
//! are listed lowest first, reads best. A crate may name a crate whose
//! layer compares as less than its own.
//!
//! Within a layer a row has a rank, [`Row::rank`], and a crate may name a
//! crate of its own layer whose rank is lower than its own. So the order a
//! layer's crates are built in is written where the layers are, and
//! [`crate::graph::ranks`] holds each rank to what the crate names.

/// What a crate is allowed to be built on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// A core crate: it reaches nothing in [`Table::runtimes`] through its
    /// normal dependencies, and it builds for `wasm32-unknown-unknown` and
    /// `wasm32-wasip2`.
    Core,
    /// A backend of the named crate: it carries out a port of that crate
    /// over other ports, and reaches no runtime and no host's library. It
    /// is held to every rule a core crate is, since what it is built on is
    /// what a core crate is built on. Like an adapter it is the caller's
    /// choice, so a core crate names it only where its row lists it, and it
    /// may name the crate it carries out although the two share a layer.
    Backend {
        /// The crate whose port it carries out.
        of: &'static str,
    },
    /// A runtime adapter of the named crate: it reaches a runtime or a
    /// host's library. It exists so that the runtime stays out of that
    /// crate, and so it may name it although the two share a layer, and it
    /// is held to no rule about runtimes. The crate it adapts may be of a
    /// lower layer, where naming it is no exception.
    Adapter {
        /// The crate it adapts.
        of: &'static str,
    },
    /// A crate that runs on a host and may reach a runtime, without
    /// adapting any one crate. No core crate names one but for its tests.
    Host,
    /// Tooling that runs on a developer's machine and in CI only. It stands
    /// outside the layers: it names no crate of the table but what tests are
    /// written with ([`Table::tested_with`]), as a dev-dependency, and none
    /// names it, whatever layer its row gives.
    Tooling,
}

impl Role {
    /// Whether the crate is held to every rule of a core crate: it is one,
    /// or a backend. These are the crates a wasm32 build compiles.
    #[must_use]
    pub const fn is_core(self) -> bool {
        matches!(self, Self::Core | Self::Backend { .. })
    }

    /// The crate whose port it carries out, for a backend or a runtime
    /// adapter: the caller's choice, which a core crate names only where
    /// its row lists it.
    #[must_use]
    pub const fn of(self) -> Option<&'static str> {
        match self {
            Self::Backend { of } | Self::Adapter { of } => Some(of),
            Self::Core | Self::Host | Self::Tooling => None,
        }
    }

    /// Whether the crate is a component: a core crate, a backend or a
    /// runtime adapter, which a carrier carries and another language may
    /// have. A host crate and the tooling are none.
    #[must_use]
    pub const fn is_component(self) -> bool {
        matches!(
            self,
            Self::Core | Self::Backend { .. } | Self::Adapter { .. }
        )
    }
}

/// Which of the bans in the workspace's `clippy.toml` a crate is under.
///
/// Clippy reads the nearest `clippy.toml` and no other, so a crate with a
/// file of its own is under the bans that file repeats and no others. A
/// copy kept by hand drifts from the root's file the first time a ban is
/// added there, so what a copy leaves out is declared here, and
/// [`crate::clippy`] writes the copy from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bans {
    /// Every ban: the crate carries no `clippy.toml` of its own.
    Workspace,
    /// Every ban but the ones listed: the crate carries a `clippy.toml` that
    /// is the workspace's without exactly these, each named by the path it
    /// bans, and with every other setting.
    Lifts(&'static [&'static str]),
    /// No ban, where the crate carries a `clippy.toml` of its own, which is
    /// the workspace's settings without any of its bans; every ban where it
    /// carries none. Reaching the outside is the purpose of a runtime
    /// adapter and of the tooling.
    Own,
}

/// Who writes a crate's README.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Readme {
    /// The crate doc as Markdown, which [`crate::readmes`] holds it to.
    CrateDoc,
    /// Its author, by hand: a crate whose README speaks to readers the crate
    /// doc does not, such as a binding's users.
    ByHand,
}

/// One row of a table: a crate and its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row<L> {
    /// The crate's package name.
    pub name: &'static str,
    /// The layer it is in.
    pub layer: L,
    /// Its rank within its layer: 0 for a crate that names none of its
    /// layer, and one more than the highest rank it names there for any
    /// other. A crate names the crates of its own layer that have a lower
    /// rank, and none at its own or above.
    pub rank: u8,
    /// Whether it is a core crate, a backend, a runtime adapter, a host
    /// crate or tooling.
    pub role: Role,
    /// The crates of its own layer it may name whatever their rank, and
    /// which its own rank is not counted from. The prose that goes with
    /// the table gives each its reason.
    ///
    /// The tooling stands outside the layers, so its row lists here the
    /// crates of any layer its tests hold the workspace with, each as a
    /// dev-dependency alone.
    pub siblings: &'static [&'static str],
    /// The adapters and backends a core crate may name as a normal or a
    /// build dependency. A core crate takes the port and its caller hands
    /// over what carries it out, so one it names it names only for its
    /// tests, unless it is listed here, where the prose that goes with the
    /// table gives the reason.
    pub adapters: &'static [&'static str],
    /// The adapters of its own layer its tests run over, which it names as
    /// dev-dependencies alone, whatever the rank of each. Its rank is not
    /// counted from them: what a test runs a crate over is no part of what
    /// it ships, so it stands no higher for it. A normal or a build dependency on one is held as any
    /// other is.
    pub tested_over: &'static [&'static str],
    /// Whether it may hold `unsafe`, each block under a `// SAFETY:` line.
    /// A crate that may is not asked to forbid `unsafe` at its roots, nor
    /// to take the workspace's lints, which would forbid it.
    pub unsafe_allowed: bool,
    /// Which of the workspace's bans on ambient I/O it is under, and so
    /// whether it carries a `clippy.toml` of its own.
    pub bans: Bans,
    /// Whether its code may stop the process in any of the ways
    /// [`crate::source::Rule::Stops`] names. A fuzz target reports a fault
    /// by reaching one. A crate that may is not asked to take the
    /// workspace's lints, which deny them, nor to forbid `unsafe` at its
    /// roots; every `unsafe` it writes is still refused where it stands.
    pub stops_allowed: bool,
    /// The files of the crate, each written from the crate's directory,
    /// whose code may stop the process all the same: a fixture whose
    /// purpose is to stop it, such as a handler that panics so that a
    /// test sees a host catch it. Every other rule holds there, and a file
    /// listed here that stops nothing is a finding, so the list cannot
    /// outlive what it lets in.
    pub stops_in: &'static [&'static str],
    /// Who writes its README.
    pub readme: Readme,
    /// The outside crates it may name as a normal or a build dependency,
    /// when the row keeps a list of its own, which holds it whatever its
    /// role. A crate of a framework keeps one, because each takes what its
    /// own part needs and a host takes its runtime, which a list for the
    /// layer would hand to every crate beside it. `None` leaves a core
    /// crate to its layer's list in [`Table::allows`], and any other crate
    /// to none.
    pub outside: Option<&'static [&'static str]>,
}

impl<L> Row<L> {
    /// A row with nothing allowed beyond its place: the lowest rank of its
    /// layer, no sibling, no adapter but for its tests, none its rank is
    /// not counted from, no `unsafe`, no way to stop the process, every ban
    /// of the workspace, a README that is its crate doc, and no list of
    /// outside crates of its own. Anything more is written over it with
    /// `..`, so a row says only how it differs.
    #[must_use]
    pub const fn new(name: &'static str, layer: L, role: Role) -> Self {
        Self {
            name,
            layer,
            rank: 0,
            role,
            siblings: &[],
            adapters: &[],
            tested_over: &[],
            unsafe_allowed: false,
            bans: Bans::Workspace,
            stops_allowed: false,
            stops_in: &[],
            readme: Readme::CrateDoc,
            outside: None,
        }
    }
}

/// A crate a rule keeps a crate from reaching, and what it is, for the
/// sentence that names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reach {
    /// The crate's package name.
    pub name: &'static str,
    /// What it is, as a sentence names it: "an async runtime".
    pub what: &'static str,
}

/// The crates from outside the table that the core crates of one layer may
/// name.
///
/// A crate that is taken alone brings everything it names, so what a layer
/// may bring is a short list that is read before it grows. A runtime
/// adapter, a host crate and the tooling exist to reach the outside, and are
/// held to no list. A backend reaches nothing a core crate does not, and is
/// held to its layer's list as a core crate is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Allows<L> {
    /// The layer.
    pub layer: L,
    /// The outside crates a core crate of the layer may name as a normal or
    /// a build dependency. Its tests may name any.
    pub outside: &'static [&'static str],
}

/// Everything the rules know about a workspace beyond what its manifests
/// say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Table<L: 'static> {
    /// Every crate of the workspace, and of each of [`Table::workspaces`].
    /// A crate that is not listed fails the placement rule, and so does a
    /// row whose crate is not a member.
    pub rows: &'static [Row<L>],
    /// The Cargo workspaces below the root's, each by its directory as
    /// written from the root. Their crates are rows like any other, and a
    /// workspace on disk that is not listed fails [`crate::workspace::unlisted`].
    pub workspaces: &'static [&'static str],
    /// The file the table is written in, from the workspace's root, so a
    /// sentence can say where a row is changed.
    pub file: &'static str,
    /// What every package name starts with, and so how a directory under
    /// `vectors/` and one under `crates/` name the same crate.
    pub prefix: &'static str,
    /// What a core crate may not reach through its normal dependencies,
    /// however far down.
    pub runtimes: &'static [Reach],
    /// What the core crates of each layer may name from outside the table.
    /// A layer that is not listed is held to no list.
    pub allows: &'static [Allows<L>],
    /// The layers of a framework built over the components. Its crates name
    /// the crates of lower layers as any crate does, and no crate of
    /// another layer names one of them, however it names it and whatever
    /// its rank: the components, and what carries and proves them, are
    /// whole without the framework.
    pub framework: &'static [L],
    /// What no crate may name, except as a dev-dependency.
    pub refused: &'static [Reach],
    /// The crates that are only ever a dev-dependency.
    pub dev_only: &'static [&'static str],
    /// The crates that may name one of [`Table::dev_only`] as a normal
    /// dependency all the same: a fuzz target is a test run as a program,
    /// and takes the fakes a test takes as a dependency of its own.
    pub runs_fakes: &'static [&'static str],
    /// The crates any crate may name as a dev-dependency, whatever its
    /// layer or its role, the tooling's included: what tests are written
    /// with, such as the fakes of a port, which are how the crate that
    /// declares the port tests itself. Cargo allows the cycle because a
    /// dev-dependency is not part of the crate it tests. A normal or a build
    /// dependency on one is held to its layer.
    pub tested_with: &'static [&'static str],
    /// The crates that are only ever an optional dependency, so that no
    /// crate forces one on its users.
    pub optional_only: &'static [&'static str],
    /// Whether no crate may be one that cargo would publish.
    pub unpublished: bool,
    /// The directories below `vectors/`, each as `<component>/<path>`, that
    /// may hold a `CRATE-ONLY.md`, the file every binding and twin passes
    /// over the vectors below. Such a file anywhere else is a finding, so a
    /// twin cannot hide the vectors it fails by marking them.
    pub crate_only: &'static [&'static str],
    /// The directories below `vectors/`, each as `<component>/<path>` beside
    /// the carrier that passes over them (`BRIDGE`, `PHP` or `TS`), that may
    /// hold that carrier's `PASSED-OVER-BY-<carrier>.md`. The carrier alone
    /// passes over the vectors below, where it carries no form of what they
    /// ask; every other one answers them. Such a file anywhere else is a
    /// finding, as a `CRATE-ONLY.md` is.
    pub passed_over: &'static [(&'static str, &'static str)],
}

impl<L> Table<L> {
    /// The row for `name`, if the table places it.
    #[must_use]
    pub fn row(&self, name: &str) -> Option<&'static Row<L>> {
        self.rows.iter().find(|row| row.name == name)
    }

    /// The core crates and the backends, in the table's order: the crates
    /// a wasm32 build compiles and the rule about runtimes reads.
    pub fn core_crates(&self) -> impl Iterator<Item = &'static str> {
        self.rows
            .iter()
            .filter(|row| row.role.is_core())
            .map(|row| row.name)
    }

    /// Whether the table allows `unsafe` in `name`. A crate it does not
    /// place is allowed none.
    #[must_use]
    pub fn unsafe_allowed(&self, name: &str) -> bool {
        self.row(name).is_some_and(|row| row.unsafe_allowed)
    }

    /// Whether the table lets the code of `name` stop the process. A crate
    /// it does not place may not.
    #[must_use]
    pub fn stops_allowed(&self, name: &str) -> bool {
        self.row(name).is_some_and(|row| row.stops_allowed)
    }

    /// The bans `name` is under. A crate the table does not place is under
    /// every one.
    #[must_use]
    pub fn bans(&self, name: &str) -> Bans {
        self.row(name).map_or(Bans::Workspace, |row| row.bans)
    }
}

impl<L: PartialEq> Table<L> {
    /// Whether `name` is a crate of the framework: one the table places in
    /// a layer of [`Table::framework`].
    #[must_use]
    pub fn in_framework(&self, name: &str) -> bool {
        self.row(name)
            .is_some_and(|row| self.framework.contains(&row.layer))
    }
}

/// The outside crates a row's layer may name, or `None` for a layer that is
/// held to no list.
type Outside = Option<&'static [&'static str]>;

/// One row as the rules read it: its layer is a rank, so the code that
/// judges a row is compiled once, whatever type the caller's layers are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Fact {
    /// The crate's package name.
    pub name: &'static str,
    /// How many rows are in a lower layer. Rows of one layer share a rank,
    /// and a lower layer has a lower rank. Only [`Table::ranked`] fills it.
    pub rank: usize,
    /// Its rank within its layer, [`Row::rank`].
    pub within: u8,
    /// How many rows are placed lower: in a lower layer, or in its own at
    /// a lower rank within it. A crate may name a crate whose place is
    /// lower than its own. Only [`Table::ranked`] fills it.
    pub place: usize,
    /// The row's role.
    pub role: Role,
    /// The crates of its own layer it may name.
    pub siblings: &'static [&'static str],
    /// The adapters and backends it may name as a normal or a build
    /// dependency.
    pub adapters: &'static [&'static str],
    /// The adapters its tests run over, [`Row::tested_over`].
    pub tested_over: &'static [&'static str],
    /// The outside crates its layer may name, when [`Table::allows`] lists
    /// the layer. Only [`Table::ranked`] fills it.
    pub outside: Outside,
    /// The outside crates its row lists for it alone, [`Row::outside`].
    pub listed: Outside,
    /// Whether it is a crate of the framework, [`Table::framework`]. Only
    /// [`Table::ranked`] fills it.
    pub framework: bool,
    /// Whether it may hold `unsafe`.
    pub unsafe_allowed: bool,
    /// Which of the workspace's bans it is under.
    pub bans: Bans,
    /// Whether its code may stop the process.
    pub stops_allowed: bool,
    /// The files whose code may stop the process all the same,
    /// [`Row::stops_in`].
    pub stops_in: &'static [&'static str],
    /// Who writes its README.
    pub readme: Readme,
}

/// A table as the rules read it. Each public rule is generic over the
/// caller's layer type only as far as making one of these; everything
/// it judges is in code that is not generic, so there is one copy of it to
/// build and to test.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Facts {
    /// The rows, in the table's order.
    pub rows: Vec<Fact>,
    /// [`Table::file`].
    pub file: &'static str,
    /// [`Table::prefix`].
    pub prefix: &'static str,
    /// [`Table::runtimes`].
    pub runtimes: &'static [Reach],
    /// [`Table::refused`].
    pub refused: &'static [Reach],
    /// [`Table::dev_only`].
    pub dev_only: &'static [&'static str],
    /// [`Table::runs_fakes`].
    pub runs_fakes: &'static [&'static str],
    /// [`Table::tested_with`].
    pub tested_with: &'static [&'static str],
    /// [`Table::optional_only`].
    pub optional_only: &'static [&'static str],
    /// [`Table::unpublished`].
    pub unpublished: bool,
}

impl Facts {
    /// The row for `name`, if the table places it.
    pub(crate) fn row(&self, name: &str) -> Option<&Fact> {
        self.rows.iter().find(|row| row.name == name)
    }

    /// Whether the table allows `unsafe` in `name`. A crate it does not
    /// place is allowed none.
    pub(crate) fn unsafe_allowed(&self, name: &str) -> bool {
        self.row(name).is_some_and(|row| row.unsafe_allowed)
    }

    /// Whether the table lets the code of `name` stop the process. A crate
    /// it does not place may not.
    pub(crate) fn stops_allowed(&self, name: &str) -> bool {
        self.row(name).is_some_and(|row| row.stops_allowed)
    }

    /// The files of `name` whose code may stop the process all the same. A
    /// crate the table does not place has none.
    pub(crate) fn stops_in(&self, name: &str) -> &'static [&'static str] {
        self.row(name).map_or(&[], |row| row.stops_in)
    }

    /// The bans `name` is under. A crate the table does not place is under
    /// every one.
    pub(crate) fn bans(&self, name: &str) -> Bans {
        self.row(name).map_or(Bans::Workspace, |row| row.bans)
    }
}

impl<L> Table<L> {
    /// The table as the rules that do not compare layers read it: every
    /// rank and every place is 0, no row has its layer's list of outside
    /// crates, and none is of the framework.
    pub(crate) fn facts(&self) -> Facts {
        self.facts_ranked(&|_| Placed {
            rank: 0,
            place: 0,
            outside: None,
            framework: false,
        })
    }

    /// The table with each row's rank, its layer's outside crates and
    /// whether it is of the framework given by `placed`. It takes `&dyn Fn`
    /// and not a generic, so that this function has no copy per closure.
    fn facts_ranked(&self, placed: &dyn Fn(&Row<L>) -> Placed) -> Facts {
        Facts {
            rows: self
                .rows
                .iter()
                .map(|row| (row, placed(row)))
                .map(|(row, placed)| Fact {
                    name: row.name,
                    rank: placed.rank,
                    within: row.rank,
                    place: placed.place,
                    role: row.role,
                    siblings: row.siblings,
                    adapters: row.adapters,
                    tested_over: row.tested_over,
                    outside: placed.outside,
                    listed: row.outside,
                    framework: placed.framework,
                    unsafe_allowed: row.unsafe_allowed,
                    bans: row.bans,
                    stops_allowed: row.stops_allowed,
                    stops_in: row.stops_in,
                    readme: row.readme,
                })
                .collect(),
            file: self.file,
            prefix: self.prefix,
            runtimes: self.runtimes,
            refused: self.refused,
            dev_only: self.dev_only,
            runs_fakes: self.runs_fakes,
            tested_with: self.tested_with,
            optional_only: self.optional_only,
            unpublished: self.unpublished,
        }
    }
}

/// What a row's layer tells of it.
struct Placed {
    /// [`Fact::rank`].
    rank: usize,
    /// [`Fact::place`].
    place: usize,
    /// [`Fact::outside`].
    outside: Outside,
    /// [`Fact::framework`].
    framework: bool,
}

impl<L: Ord> Table<L> {
    /// The table with each row ranked by its layer: the number of rows in a
    /// lower layer, which keeps the order of the layers and their equality.
    /// Each row is placed too, by its layer and then its rank within it:
    /// the number of rows that come before it in that order. Each carries
    /// the outside crates [`Table::allows`] lists for its layer, and
    /// whether its layer is of [`Table::framework`].
    pub(crate) fn ranked(&self) -> Facts {
        self.facts_ranked(&|row| Placed {
            rank: self
                .rows
                .iter()
                .filter(|other| other.layer < row.layer)
                .count(),
            place: self
                .rows
                .iter()
                .filter(|other| (&other.layer, other.rank) < (&row.layer, row.rank))
                .count(),
            outside: self
                .allows
                .iter()
                .find(|allows| allows.layer == row.layer)
                .map(|allows| allows.outside),
            framework: self.framework.contains(&row.layer),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROWS: &[Row<u8>] = &[
        Row::new("a", 0, Role::Core),
        Row {
            unsafe_allowed: true,
            bans: Bans::Own,
            readme: Readme::ByHand,
            ..Row::new("b", 1, Role::Host)
        },
        Row {
            stops_allowed: true,
            stops_in: &["src/stops.rs"],
            adapters: &["b"],
            tested_over: &["e"],
            ..Row::new("c", 1, Role::Core)
        },
        Row {
            outside: Some(&["http"]),
            ..Row::new("f", 2, Role::Host)
        },
    ];

    const TABLE: Table<u8> = Table {
        rows: ROWS,
        workspaces: &["beside"],
        file: "table.rs",
        prefix: "pre-",
        runtimes: &[Reach {
            name: "r",
            what: "a runtime",
        }],
        allows: &[Allows {
            layer: 1,
            outside: &["serde"],
        }],
        framework: &[2],
        refused: &[Reach {
            name: "x",
            what: "a client",
        }],
        dev_only: &["d"],
        runs_fakes: &["r"],
        tested_with: &["t"],
        optional_only: &["o"],
        unpublished: true,
        crate_only: &[],
        passed_over: &[],
    };

    /// The rows are built when the crate is compiled, so the constructor is
    /// run here once more, where a wrong default can be seen.
    #[test]
    fn a_new_row_allows_nothing_beyond_its_place() {
        let row = std::hint::black_box(Row::new)("a", 2, Role::Adapter { of: "b" });
        assert_eq!(row.name, "a");
        assert_eq!(row.layer, 2);
        assert_eq!(row.rank, 0);
        assert_eq!(row.role, Role::Adapter { of: "b" });
        assert_eq!(row.siblings.len(), 0);
        assert_eq!(row.adapters.len(), 0);
        assert_eq!(row.tested_over.len(), 0);
        assert!(!row.unsafe_allowed);
        assert_eq!(row.bans, Bans::Workspace);
        assert!(!row.stops_allowed);
        assert_eq!(row.stops_in.len(), 0);
        assert_eq!(row.readme, Readme::CrateDoc);
        assert_eq!(row.outside, None);
    }

    #[test]
    fn a_row_is_found_by_its_name() {
        assert_eq!(TABLE.row("b").map(|row| row.layer), Some(1));
        assert_eq!(TABLE.row("d"), None);
    }

    #[test]
    fn the_core_crates_are_listed_in_the_table_s_order() {
        assert_eq!(TABLE.core_crates().collect::<Vec<_>>(), ["a", "c"]);
    }

    /// A backend, a core crate and an adapter of one crate, and a host.
    const CARRIED: Table<u8> = Table {
        rows: &[
            Row::new("a", 0, Role::Core),
            Row::new("p", 0, Role::Backend { of: "a" }),
            Row::new("q", 0, Role::Adapter { of: "a" }),
            Row::new("h", 0, Role::Host),
        ],
        ..TABLE
    };

    #[test]
    fn a_backend_is_held_as_a_core_crate_and_carries_out_a_port_as_an_adapter() {
        let roles = [
            Role::Core,
            Role::Backend { of: "p" },
            Role::Adapter { of: "q" },
            Role::Host,
            Role::Tooling,
        ];
        let read: Vec<(bool, Option<&str>, bool)> = roles
            .iter()
            .map(|role| (role.is_core(), role.of(), role.is_component()))
            .collect();
        assert_eq!(
            read,
            [
                (true, None, true),
                (true, Some("p"), true),
                (false, Some("q"), true),
                (false, None, false),
                (false, None, false),
            ]
        );
        assert_eq!(
            CARRIED.core_crates().collect::<Vec<_>>(),
            ["a", "p"],
            "a wasm32 build compiles a backend as it does a core crate"
        );
    }

    #[test]
    fn a_rank_counts_the_rows_of_lower_layers() {
        let ranks: Vec<(&str, usize)> = TABLE
            .ranked()
            .rows
            .iter()
            .map(|row| (row.name, row.rank))
            .collect();
        assert_eq!(ranks, [("a", 0), ("b", 1), ("c", 1), ("f", 3)]);
        assert!(TABLE.facts().rows.iter().all(|row| row.rank == 0));
    }

    /// Two layers, the lower one's rows written after a row of the higher
    /// and its highest rank above every rank of the higher, so that a place
    /// read from the order of the rows, or from the ranks alone, is wrong.
    const RANKED: Table<u8> = Table {
        rows: &[
            Row {
                rank: 1,
                ..Row::new("high-one", 1, Role::Core)
            },
            Row {
                rank: 2,
                ..Row::new("low-two", 0, Role::Core)
            },
            Row::new("low", 0, Role::Core),
            Row::new("high", 1, Role::Core),
            Row {
                rank: 2,
                ..Row::new("low-too", 0, Role::Core)
            },
        ],
        ..TABLE
    };

    #[test]
    fn a_row_is_placed_by_its_layer_and_then_by_its_rank_within_it() {
        let placed: Vec<(&str, usize, u8, usize)> = RANKED
            .ranked()
            .rows
            .iter()
            .map(|row| (row.name, row.rank, row.within, row.place))
            .collect();
        assert_eq!(
            placed,
            [
                ("high-one", 3, 1, 4),
                ("low-two", 0, 2, 1),
                ("low", 0, 0, 0),
                ("high", 3, 0, 3),
                ("low-too", 0, 2, 1),
            ]
        );
        let unplaced: Vec<(usize, u8, usize)> = RANKED
            .facts()
            .rows
            .iter()
            .map(|row| (row.rank, row.within, row.place))
            .collect();
        assert_eq!(
            unplaced,
            [(0, 1, 0), (0, 2, 0), (0, 0, 0), (0, 0, 0), (0, 2, 0)],
            "a row's own rank is carried however the table is read"
        );
        let flat: Vec<usize> = TABLE.ranked().rows.iter().map(|row| row.place).collect();
        assert_eq!(flat, [0, 1, 1, 3], "with no rank a place is the layer's");
    }

    #[test]
    fn a_row_carries_the_outside_crates_of_its_layer_when_the_layer_is_listed() {
        let outside: Vec<Outside> = TABLE.ranked().rows.iter().map(|row| row.outside).collect();
        assert_eq!(
            outside,
            [None, Some(&["serde"][..]), Some(&["serde"][..]), None]
        );
        assert!(TABLE.facts().rows.iter().all(|row| row.outside.is_none()));
    }

    #[test]
    fn a_row_s_own_list_is_carried_however_the_table_is_read() {
        for facts in [TABLE.ranked(), TABLE.facts()] {
            let listed: Vec<Outside> = facts.rows.iter().map(|row| row.listed).collect();
            assert_eq!(listed, [None, None, None, Some(&["http"][..])]);
        }
    }

    #[test]
    fn a_crate_is_of_the_framework_by_its_layer() {
        let framework: Vec<bool> = TABLE
            .ranked()
            .rows
            .iter()
            .map(|row| row.framework)
            .collect();
        assert_eq!(framework, [false, false, false, true]);
        assert!(TABLE.facts().rows.iter().all(|row| !row.framework));
        assert!(TABLE.in_framework("f"));
        assert!(!TABLE.in_framework("a"));
        assert!(!TABLE.in_framework("z"));
    }

    #[test]
    fn the_facts_carry_every_row_and_every_setting() {
        let facts = TABLE.facts();
        let names: Vec<&str> = facts.rows.iter().map(|row| row.name).collect();
        assert_eq!(names, ["a", "b", "c", "f"]);
        let b = facts.row("b").copied();
        assert_eq!(
            b,
            Some(Fact {
                name: "b",
                rank: 0,
                within: 0,
                place: 0,
                role: Role::Host,
                siblings: &[],
                adapters: &[],
                tested_over: &[],
                outside: None,
                listed: None,
                framework: false,
                unsafe_allowed: true,
                bans: Bans::Own,
                stops_allowed: false,
                stops_in: &[],
                readme: Readme::ByHand,
            })
        );
        assert_eq!(facts.row("c").map(|row| row.adapters), Some(&["b"][..]));
        assert_eq!(facts.row("c").map(|row| row.tested_over), Some(&["e"][..]));
        assert_eq!(facts.file, "table.rs");
        assert_eq!(facts.prefix, "pre-");
        assert_eq!(facts.runtimes, TABLE.runtimes);
        assert_eq!(facts.refused, TABLE.refused);
        assert_eq!(facts.dev_only, ["d"]);
        assert_eq!(facts.runs_fakes, ["r"]);
        assert_eq!(facts.tested_with, ["t"]);
        assert_eq!(facts.optional_only, ["o"]);
        assert!(facts.unpublished);
        assert!(facts.unsafe_allowed("b"));
        assert!(!facts.unsafe_allowed("a"));
        assert!(!facts.unsafe_allowed("z"));
        assert_eq!(facts.bans("b"), Bans::Own);
        assert_eq!(facts.bans("z"), Bans::Workspace);
        assert!(facts.stops_allowed("c"));
        assert!(!facts.stops_allowed("b"));
        assert!(!facts.stops_allowed("z"));
        assert_eq!(facts.stops_in("c"), ["src/stops.rs"]);
        assert_eq!(facts.stops_in("b").len(), 0);
        assert_eq!(facts.stops_in("z").len(), 0);
    }

    #[test]
    fn a_crate_the_table_does_not_place_is_allowed_nothing() {
        assert!(TABLE.unsafe_allowed("b"));
        assert!(!TABLE.unsafe_allowed("a"));
        assert!(!TABLE.unsafe_allowed("d"));
        assert_eq!(TABLE.bans("b"), Bans::Own);
        assert_eq!(TABLE.bans("a"), Bans::Workspace);
        assert_eq!(TABLE.bans("d"), Bans::Workspace);
        assert!(TABLE.stops_allowed("c"));
        assert!(!TABLE.stops_allowed("a"));
        assert!(!TABLE.stops_allowed("d"));
    }
}
