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

/// What a crate is allowed to be built on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// A core crate: it reaches nothing in [`Table::runtimes`] through its
    /// normal dependencies, and it builds for `wasm32-unknown-unknown` and
    /// `wasm32-wasip2`.
    Core,
    /// A runtime adapter of the named crate. It exists so that the runtime
    /// stays out of that crate, and so it may name it although the two
    /// share a layer, and it is held to no rule about runtimes.
    Adapter {
        /// The crate it adapts.
        of: &'static str,
    },
    /// A crate that runs on a host and may reach a runtime, without
    /// adapting any one crate.
    Host,
    /// Tooling that runs on a developer's machine and in CI only. It stands
    /// outside the layers: it names no crate of the table, and none names
    /// it, whatever layer its row gives.
    Tooling,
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

/// One row of a table: a crate and its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row<L> {
    /// The crate's package name.
    pub name: &'static str,
    /// The layer it is in.
    pub layer: L,
    /// Whether it is a core crate, a runtime adapter, a host crate or
    /// tooling.
    pub role: Role,
    /// The crates of its own layer it may name. The prose that goes with
    /// the table gives each its reason.
    pub siblings: &'static [&'static str],
    /// Whether it may hold `unsafe`, each block under a `// SAFETY:` line.
    /// A crate that may is not asked to forbid `unsafe` at its roots, nor
    /// to take the workspace's lints, which would forbid it.
    pub unsafe_allowed: bool,
    /// Which of the workspace's bans on ambient I/O it is under, and so
    /// whether it carries a `clippy.toml` of its own.
    pub bans: Bans,
}

impl<L> Row<L> {
    /// A row with nothing allowed beyond its place: no sibling, no
    /// `unsafe`, and every ban of the workspace. Anything more is written
    /// over it with `..`, so a row says only how it differs.
    #[must_use]
    pub const fn new(name: &'static str, layer: L, role: Role) -> Self {
        Self {
            name,
            layer,
            role,
            siblings: &[],
            unsafe_allowed: false,
            bans: Bans::Workspace,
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

/// Everything the rules know about a workspace beyond what its manifests
/// say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Table<L: 'static> {
    /// Every crate of the workspace. A crate that is not listed fails the
    /// placement rule, and so does a row whose crate is not a member.
    pub rows: &'static [Row<L>],
    /// The file the table is written in, from the workspace's root, so a
    /// sentence can say where a row is changed.
    pub file: &'static str,
    /// What every package name starts with, and so how a directory under
    /// `vectors/` and one under `crates/` name the same crate.
    pub prefix: &'static str,
    /// What a core crate may not reach through its normal dependencies,
    /// however far down.
    pub runtimes: &'static [Reach],
    /// What no crate may name, except as a dev-dependency.
    pub refused: &'static [Reach],
    /// The crates that are only ever a dev-dependency. As one, each may be
    /// named from any layer: a fake of a port is how the crate that
    /// declares the port tests itself, and cargo allows the cycle because a
    /// dev-dependency is not part of the crate it tests.
    pub dev_only: &'static [&'static str],
    /// The crates that are only ever an optional dependency, so that no
    /// crate forces one on its users.
    pub optional_only: &'static [&'static str],
    /// Whether no crate may be one that cargo would publish.
    pub unpublished: bool,
}

impl<L> Table<L> {
    /// The row for `name`, if the table places it.
    #[must_use]
    pub fn row(&self, name: &str) -> Option<&'static Row<L>> {
        self.rows.iter().find(|row| row.name == name)
    }

    /// The core crates, in the table's order: the crates a wasm32 build
    /// compiles and the rule about runtimes reads.
    pub fn core_crates(&self) -> impl Iterator<Item = &'static str> {
        self.rows
            .iter()
            .filter(|row| row.role == Role::Core)
            .map(|row| row.name)
    }

    /// Whether the table allows `unsafe` in `name`. A crate it does not
    /// place is allowed none.
    #[must_use]
    pub fn unsafe_allowed(&self, name: &str) -> bool {
        self.row(name).is_some_and(|row| row.unsafe_allowed)
    }

    /// The bans `name` is under. A crate the table does not place is under
    /// every one.
    #[must_use]
    pub fn bans(&self, name: &str) -> Bans {
        self.row(name).map_or(Bans::Workspace, |row| row.bans)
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
            ..Row::new("b", 1, Role::Host)
        },
        Row::new("c", 1, Role::Core),
    ];

    const TABLE: Table<u8> = Table {
        rows: ROWS,
        file: "table.rs",
        prefix: "",
        runtimes: &[],
        refused: &[],
        dev_only: &[],
        optional_only: &[],
        unpublished: false,
    };

    /// The rows are built when the crate is compiled, so the constructor is
    /// run here once more, where a wrong default can be seen.
    #[test]
    fn a_new_row_allows_nothing_beyond_its_place() {
        let row = std::hint::black_box(Row::new)("a", 2, Role::Adapter { of: "b" });
        assert_eq!(row.name, "a");
        assert_eq!(row.layer, 2);
        assert_eq!(row.role, Role::Adapter { of: "b" });
        assert_eq!(row.siblings.len(), 0);
        assert!(!row.unsafe_allowed);
        assert_eq!(row.bans, Bans::Workspace);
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

    #[test]
    fn a_crate_the_table_does_not_place_is_allowed_nothing() {
        assert!(TABLE.unsafe_allowed("b"));
        assert!(!TABLE.unsafe_allowed("a"));
        assert!(!TABLE.unsafe_allowed("d"));
        assert_eq!(TABLE.bans("b"), Bans::Own);
        assert_eq!(TABLE.bans("a"), Bans::Workspace);
        assert_eq!(TABLE.bans("d"), Bans::Workspace);
    }
}
