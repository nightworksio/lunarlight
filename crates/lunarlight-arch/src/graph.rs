//! The rules over the dependency graph.
//!
//! [`violations`] names every edge the layers of a [`Table`] refuse, every
//! crate of a framework that a crate outside it names, every adapter a core
//! crate names for more than its tests, every host crate a core crate names
//! for more than its tests, every runtime a core crate reaches,
//! every outside crate a core crate names that its layer does not list,
//! every outside crate a crate names that its own row does not list, every
//! refused crate a crate names, every dev-only crate that is shipped, every
//! optional-only crate that is required, and every crate cargo would
//! publish where none may be. A backend is held to each rule of a core
//! crate, and a core crate names it only where an adapter may be named. It
//! reads only a table and a [`Workspace`], so each rule is tested against a
//! graph built by hand as well as against the real one.
//!
//! [`ranks`] names every crate whose rank within its layer is not the one
//! the crates it names give it. It is a rule of its own, so that a table
//! which ranks its layers some other way is still judged by [`violations`].

use std::fmt;

use crate::layout::{Fact, Facts, Role, Table};
use crate::workspace::{Dependency, Kind, Package, Workspace};

/// One way the workspace breaks a rule of its dependency graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Violation {
    /// A workspace crate the table does not place.
    Unplaced {
        /// The crate.
        name: String,
        /// The file the table is written in.
        table: &'static str,
    },
    /// A row of the table whose crate is not in the workspace.
    Stale {
        /// The crate the row names.
        name: String,
    },
    /// A crate naming a crate of a higher layer.
    Upward {
        /// The naming crate.
        from: String,
        /// The crate of the higher layer.
        to: String,
    },
    /// A crate naming a crate of its own layer that is at its own rank or
    /// a higher one, and that the table does not list for it.
    Sideways {
        /// The naming crate.
        from: String,
        /// The crate of the same layer.
        to: String,
    },
    /// A core crate or a backend naming an adapter or a backend as anything
    /// but a dev-dependency, where its row does not list it.
    Adapter {
        /// The core crate.
        from: String,
        /// The adapter.
        to: String,
        /// How it names it.
        kind: Kind,
        /// The file the table is written in.
        table: &'static str,
    },
    /// A core crate naming a host crate as anything but a dev-dependency.
    Host {
        /// The core crate.
        from: String,
        /// The host crate.
        to: String,
        /// How it names it.
        kind: Kind,
    },
    /// A crate outside the framework naming a crate of it, which no kind of
    /// dependency may.
    Framework {
        /// The naming crate.
        from: String,
        /// The crate of the framework.
        to: String,
    },
    /// An edge to or from the tooling, which stands outside the layers.
    Tooling {
        /// The naming crate.
        from: String,
        /// The named crate.
        to: String,
    },
    /// A core crate or a backend reaching a crate of [`Table::runtimes`]
    /// through its normal dependencies.
    Runtime {
        /// The core crate.
        from: String,
        /// What the crate it reaches is.
        what: &'static str,
        /// The dependencies that lead to it, ending with it.
        chain: Vec<String>,
    },
    /// A core crate or a backend naming a crate from outside the table that
    /// [`Table::allows`] does not list for its layer, as anything but a
    /// dev-dependency.
    Outside {
        /// The core crate.
        from: String,
        /// The outside crate.
        to: String,
        /// The file the table is written in.
        table: &'static str,
    },
    /// A crate whose row keeps a list of its own naming a crate from
    /// outside the table that the list leaves out, as anything but a
    /// dev-dependency.
    Unlisted {
        /// The crate.
        from: String,
        /// The outside crate.
        to: String,
        /// The file the table is written in.
        table: &'static str,
    },
    /// A crate naming a crate of [`Table::refused`] as anything but a
    /// dev-dependency.
    Refused {
        /// The naming crate.
        from: String,
        /// The refused crate.
        to: String,
        /// What the refused crate is.
        what: &'static str,
    },
    /// A crate naming a crate of [`Table::dev_only`] as anything but a
    /// dev-dependency.
    Shipped {
        /// The naming crate.
        from: String,
        /// The dev-only crate.
        to: String,
        /// How it names it.
        kind: Kind,
    },
    /// A crate naming a crate of [`Table::optional_only`] as a dependency no
    /// feature turns off.
    Required {
        /// The naming crate.
        from: String,
        /// The optional-only crate.
        to: String,
    },
    /// A crate cargo would publish, in a workspace whose table says none
    /// may be.
    Publishable {
        /// The crate.
        name: String,
    },
    /// A crate whose rank within its layer is not the one the crates of
    /// that layer it names give it.
    Rank {
        /// The crate.
        name: String,
        /// The rank its row gives it.
        rank: u8,
        /// The rank it has by what it names: 0 where it names none of its
        /// layer, and else one above the highest rank it names there.
        due: u8,
        /// The file the table is written in.
        table: &'static str,
    },
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unplaced { name, table } => {
                write!(f, "{name} is in no layer; give it a row in {table}")
            }
            Self::Stale { name } => write!(
                f,
                "the table places {name}, which is not in the workspace; remove its row"
            ),
            Self::Upward { from, to } => write!(
                f,
                "{from} depends on {to}, which is in a higher layer; move what it needs into a lower layer"
            ),
            Self::Sideways { from, to } => write!(
                f,
                "{from} depends on {to}, which is in its own layer and at no lower rank; move what they share lower, or give {from} the rank above the one {to} has"
            ),
            Self::Adapter {
                from,
                to,
                kind,
                table,
            } => write!(
                f,
                "{from} is a core crate and names {to}, an adapter, as {kind}; take the port and let the caller hand over the adapter, or list it in the row of {from} in {table}"
            ),
            Self::Host { from, to, kind } => write!(
                f,
                "{from} is a core crate and names {to}, a host crate, as {kind}; leave the host to whoever runs {from}, and take what {from} needs of it as a port"
            ),
            Self::Framework { from, to } => write!(
                f,
                "{from} depends on {to}, a crate of the framework above it; nothing outside the framework names one of its crates, so that what is below is whole without it"
            ),
            Self::Tooling { from, to } => write!(
                f,
                "{from} depends on {to}, and the tooling names no component its row does not list, and is named by none"
            ),
            Self::Runtime { from, what, chain } => write!(
                f,
                "{from} is a core crate and reaches {what} through {}; move that code into a runtime adapter",
                chain.join(" -> ")
            ),
            Self::Outside { from, to, table } => write!(
                f,
                "{from} names {to}, an outside crate its layer does not list; do without it, or list it for the layer in {table}"
            ),
            Self::Unlisted { from, to, table } => write!(
                f,
                "{from} names {to}, an outside crate its row does not list; do without it, or list it in the row of {from} in {table}"
            ),
            Self::Refused { from, to, what } => write!(
                f,
                "{from} names {to}, {what}, which no crate names but as a dev-dependency; reach it through the crate that wraps it"
            ),
            Self::Shipped { from, to, kind } => write!(
                f,
                "{from} names {to} as {kind}; it is only ever a dev-dependency"
            ),
            Self::Required { from, to } => write!(
                f,
                "{from} names {to} as a required dependency; put it behind a feature that is off by default"
            ),
            Self::Publishable { name } => write!(
                f,
                "{name} could be published, and no crate of the workspace may be; set `publish = false`"
            ),
            Self::Rank {
                name,
                rank,
                due,
                table,
            } => write!(
                f,
                "{name} is at rank {rank} of its layer, and the crates of its layer it names put it at rank {due}; write `rank: {due}` in the row of {name} in {table}"
            ),
        }
    }
}

/// Every way `workspace` breaks a rule of `table` over its dependency
/// graph, in the order its packages are listed, and then every row whose
/// crate is gone.
#[must_use]
pub fn violations<L: Ord>(table: &Table<L>, workspace: &Workspace) -> Vec<Violation> {
    violations_by(&table.ranked(), workspace)
}

/// [`violations`], over a table whose layers are ranks.
fn violations_by(table: &Facts, workspace: &Workspace) -> Vec<Violation> {
    let mut found = Vec::new();
    for package in &workspace.packages {
        if table.unpublished && package.publishable {
            found.push(Violation::Publishable {
                name: package.name.clone(),
            });
        }
        let Some(from) = table.row(&package.name) else {
            found.push(Violation::Unplaced {
                name: package.name.clone(),
                table: table.file,
            });
            continue;
        };
        for dependency in &package.dependencies {
            found.extend(named(table, from, dependency));
            if let Some(to) = table.row(&dependency.name) {
                found.extend(edge(table, from, to, dependency));
            }
        }
        if from.role.is_core() {
            found.extend(runtimes(table, package));
        }
    }
    found.extend(
        table
            .rows
            .iter()
            .filter(|row| {
                !workspace
                    .packages
                    .iter()
                    .any(|package| package.name == row.name)
            })
            .map(|row| Violation::Stale {
                name: row.name.to_owned(),
            }),
    );
    found
}

/// Every crate of `workspace` whose rank within its layer is not the one
/// its dependencies give it, in the order its packages are listed.
///
/// A rank is no choice. A crate that names no crate of its own layer is at
/// rank 0, and any other is one rank above the highest it names there, so
/// a rank says how long the chain of its own layer beneath a crate is, and
/// a crate cannot be given a high one to name whatever is below it.
///
/// Every kind of dependency is counted, a test's and a build script's too.
/// Not counted are a crate naming itself, as its tests do to turn a
/// feature on, a dev-dependency on what tests are written with
/// ([`Table::tested_with`]), and a crate the row lists as a sibling, which
/// it names whatever the rank of each. An adapter is counted from the
/// crate it adapts as from any other, so it stands a rank above it.
///
/// A crate the table does not place is passed over, and so is a dependency
/// on one: [`violations`] names the first, and the second is no crate of
/// any layer.
#[must_use]
pub fn ranks<L: Ord>(table: &Table<L>, workspace: &Workspace) -> Vec<Violation> {
    ranks_by(&table.ranked(), workspace)
}

/// [`ranks`], over a table whose layers are ranks.
fn ranks_by(table: &Facts, workspace: &Workspace) -> Vec<Violation> {
    workspace
        .packages
        .iter()
        .filter_map(|package| {
            let from = table.row(&package.name)?;
            let due = package
                .dependencies
                .iter()
                .filter_map(|dependency| {
                    let to = table.row(&dependency.name)?;
                    counted(table, from, to, dependency).then(|| to.within.saturating_add(1))
                })
                .max()
                .unwrap_or(0);
            (due != from.within).then(|| Violation::Rank {
                name: from.name.to_owned(),
                rank: from.within,
                due,
                table: table.file,
            })
        })
        .collect()
}

/// Whether the rank of `from` is counted from `to`, which it names by
/// `dependency`: a crate of its own layer that is not itself, not what its
/// tests are written with, not an adapter its row says its tests run over,
/// and not a sibling its row lists. What its tests are written with and
/// what they run over are counted where it is named as more than a
/// dev-dependency.
fn counted(table: &Facts, from: &Fact, to: &Fact, dependency: &Dependency) -> bool {
    let dev = dependency.kind == Kind::Dev;
    let tested =
        dev && (table.tested_with.contains(&to.name) || from.tested_over.contains(&to.name));
    to.rank == from.rank && to.name != from.name && !tested && !from.siblings.contains(&to.name)
}

/// The layer rule for one edge between two placed crates.
fn edge(table: &Facts, from: &Fact, to: &Fact, dependency: &Dependency) -> Option<Violation> {
    let named = || (from.name.to_owned(), to.name.to_owned());
    if from.name == to.name {
        return None;
    }
    // A program of tests, as a fuzz harness is, runs whatever reads what it
    // is handed, the framework's crates among them, and nobody takes it.
    if runs(table, from.name, dependency) {
        return None;
    }
    // A framework is built over what is below it, and is taken by whoever
    // wants it: a crate below that named one of its crates, even for its
    // tests, would make the framework part of everything below.
    if to.framework && !from.framework {
        let (from, to) = named();
        return Some(Violation::Framework { from, to });
    }
    // What tests are written with may be named from below as a
    // dev-dependency: a fake of a port is how the crate that declares the
    // port tests itself, and a recording is how a flow is held to a real
    // service. Cargo allows the cycle because a dev-dependency is not part
    // of the crate it tests. The tooling's tests may name it too, as the
    // test that writes the tables other languages read does. Any other kind
    // of dependency keeps to its layer.
    if table.tested_with.contains(&to.name) && dependency.kind == Kind::Dev {
        return None;
    }
    // What a crate's tests run over, which its row lists: an adapter stands
    // a rank above what it adapts, so a crate beside that one is tested over
    // it whatever the rank of each.
    if from.rank == to.rank && from.tested_over.contains(&to.name) && dependency.kind == Kind::Dev {
        return None;
    }
    // What the tooling reads and holds the workspace with, which its row
    // lists. Nothing is built from the tooling, so none of it is shipped.
    if from.role == Role::Tooling && from.siblings.contains(&to.name) {
        return None;
    }
    if from.role == Role::Tooling || to.role == Role::Tooling {
        let (from, to) = named();
        return Some(Violation::Tooling { from, to });
    }
    // A crate of a lower layer, or of its own at a lower rank.
    if to.place < from.place || listed(from, to) {
        return adapted(table, from, to, dependency);
    }
    let (from_name, to_name) = named();
    Some(if to.rank == from.rank {
        Violation::Sideways {
            from: from_name,
            to: to_name,
        }
    } else {
        Violation::Upward {
            from: from_name,
            to: to_name,
        }
    })
}

/// Whether `from` runs crates as a program of tests does
/// ([`Table::runs_fakes`]), and names one as a dependency of its own.
fn runs(table: &Facts, from: &str, dependency: &Dependency) -> bool {
    table.runs_fakes.contains(&from) && dependency.kind == Kind::Normal
}

/// The rule for an edge the layers allow from a core crate or a backend to
/// an adapter, a backend or a host crate.
///
/// A core crate takes a port, and whoever calls it chooses what carries the
/// port out and hands it over. One that names an adapter or a backend for
/// more than its tests makes every caller carry it, and the arithmetic or
/// the runtime it is built on, whatever the caller chose. So it may only
/// where its row lists it. A backend is held as a core crate is. An adapter
/// naming the crate it adapts, or the glue it shares with another, is no
/// core crate's edge, and keeps to the layers alone.
///
/// A host crate starts a process, binds a runtime or runs on one host, so a
/// core crate that names one is no longer a crate every host can take, and
/// for one like the opener no runtime rule would see it. No row may list
/// one; only a core crate's tests may name it.
fn adapted(table: &Facts, from: &Fact, to: &Fact, dependency: &Dependency) -> Option<Violation> {
    if !from.role.is_core() || dependency.kind == Kind::Dev {
        return None;
    }
    match to.role {
        Role::Adapter { .. } | Role::Backend { .. } if !from.adapters.contains(&to.name) => {
            Some(Violation::Adapter {
                from: from.name.to_owned(),
                to: to.name.to_owned(),
                kind: dependency.kind,
                table: table.file,
            })
        }
        Role::Host => Some(Violation::Host {
            from: from.name.to_owned(),
            to: to.name.to_owned(),
            kind: dependency.kind,
        }),
        Role::Core | Role::Adapter { .. } | Role::Backend { .. } | Role::Tooling => None,
    }
}

/// Whether the table lists `to` as a crate of its own layer `from` may
/// name, whatever the rank of each.
fn listed(from: &Fact, to: &Fact) -> bool {
    if to.rank != from.rank {
        return false;
    }
    from.role.of() == Some(to.name) || from.siblings.contains(&to.name)
}

/// What is wrong with one dependency by the name it names, whatever its
/// layer: an outside crate the row of a crate does not list where it keeps
/// a list of its own, or else the layer of a core crate does not, a refused
/// crate, and, but where a program of tests names it, a dev-only crate that
/// is shipped and an optional-only crate that is required.
fn named(table: &Facts, from: &Fact, dependency: &Dependency) -> Vec<Violation> {
    let mut found = Vec::new();
    let shipped = dependency.kind != Kind::Dev;
    let outside = shipped && table.row(&dependency.name).is_none();
    let leaves_out =
        |listed: &'static [&'static str]| outside && !listed.contains(&dependency.name.as_str());
    let (own, layer) = match from.listed {
        Some(listed) => (leaves_out(listed), false),
        None => (
            false,
            from.role.is_core() && from.outside.is_some_and(leaves_out),
        ),
    };
    let (from, to) = (from.name.to_owned(), dependency.name.clone());
    if own {
        found.push(Violation::Unlisted {
            from: from.clone(),
            to: to.clone(),
            table: table.file,
        });
    }
    if layer {
        found.push(Violation::Outside {
            from: from.clone(),
            to: to.clone(),
            table: table.file,
        });
    }
    if let Some(reach) = table.refused.iter().find(|reach| reach.name == to)
        && shipped
    {
        found.push(Violation::Refused {
            from: from.clone(),
            to: to.clone(),
            what: reach.what,
        });
    }
    let runs = runs(table, &from, dependency);
    if table.dev_only.contains(&to.as_str()) && shipped && !runs {
        found.push(Violation::Shipped {
            from: from.clone(),
            to: to.clone(),
            kind: dependency.kind,
        });
    }
    let required = dependency.kind == Kind::Normal && !dependency.optional;
    if table.optional_only.contains(&to.as_str()) && required && !runs {
        found.push(Violation::Required { from, to });
    }
    found
}

/// Every crate of [`Table::runtimes`] a core crate reaches.
fn runtimes(table: &Facts, package: &Package) -> Vec<Violation> {
    table
        .runtimes
        .iter()
        .filter_map(|reach| {
            package
                .reaches
                .get(reach.name)
                .map(|chain| Violation::Runtime {
                    from: package.name.clone(),
                    what: reach.what,
                    chain: chain.clone(),
                })
        })
        .collect()
}

#[cfg(test)]
mod tests;
