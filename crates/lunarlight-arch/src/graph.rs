//! The rules over the dependency graph.
//!
//! [`violations`] names every edge the layers refuse (SPEC 2.2), every
//! runtime a core crate reaches, every crate that ships the fakes, and every
//! crate that forces `problem` on its users. It reads only a [`Workspace`],
//! so each rule is tested against a graph built by hand as well as against
//! the real one.

use std::fmt;

use crate::table::{self, Component, Layer, PROBLEM, RUNTIMES, Role, TESTKIT};
use crate::workspace::{Dependency, Kind, Workspace};

/// One way the workspace breaks a rule of its dependency graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Violation {
    /// A workspace crate the table does not place.
    Unplaced {
        /// The crate.
        name: String,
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
    /// A crate naming a crate of its own layer that the table does not list
    /// for it.
    Sideways {
        /// The naming crate.
        from: String,
        /// The crate of the same layer.
        to: String,
    },
    /// An edge to or from the tooling, which stands outside the layers.
    Tooling {
        /// The naming crate.
        from: String,
        /// The named crate.
        to: String,
    },
    /// A core crate reaching an async runtime or an HTTP stack through its
    /// normal dependencies.
    Runtime {
        /// The core crate.
        from: String,
        /// The dependencies that lead to the runtime, ending with it.
        chain: Vec<String>,
    },
    /// A crate naming `lunarlight-testkit` as anything but a dev-dependency.
    TestkitShipped {
        /// The naming crate.
        from: String,
        /// How it names it.
        kind: Kind,
    },
    /// A crate naming `lunarlight-problem` as a dependency no feature turns
    /// off.
    ProblemRequired {
        /// The naming crate.
        from: String,
    },
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unplaced { name } => write!(
                f,
                "{name} is in no layer; give it a row in crates/lunarlight-arch/src/table.rs"
            ),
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
                "{from} depends on {to}, which is in its own layer; move what they share into a lower layer"
            ),
            Self::Tooling { from, to } => write!(
                f,
                "{from} depends on {to}, and the tooling neither names nor is named by a component"
            ),
            Self::Runtime { from, chain } => write!(
                f,
                "{from} is a core crate and reaches a runtime through {}; move that code into a runtime adapter",
                chain.join(" -> ")
            ),
            Self::TestkitShipped { from, kind } => write!(
                f,
                "{from} names {TESTKIT} as {kind}; the fakes are only ever a dev-dependency"
            ),
            Self::ProblemRequired { from } => write!(
                f,
                "{from} names {PROBLEM} as a required dependency; put it behind a feature that is off by default"
            ),
        }
    }
}

/// Every way `workspace` breaks a rule of its dependency graph, in the order
/// its packages are listed.
#[must_use]
pub fn violations(workspace: &Workspace) -> Vec<Violation> {
    let mut found = Vec::new();
    for package in &workspace.packages {
        let Some(from) = table::component(&package.name) else {
            found.push(Violation::Unplaced {
                name: package.name.clone(),
            });
            continue;
        };
        for dependency in &package.dependencies {
            found.extend(shipped_fakes(from, dependency));
            found.extend(required_problem(from, dependency));
            if let Some(to) = table::component(&dependency.name) {
                found.extend(edge(from, to, dependency));
            }
        }
        if from.role == Role::Core {
            found.extend(RUNTIMES.iter().filter_map(|runtime| {
                package
                    .reaches
                    .get(*runtime)
                    .map(|chain| Violation::Runtime {
                        from: package.name.clone(),
                        chain: chain.clone(),
                    })
            }));
        }
    }
    found.extend(
        table::COMPONENTS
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

/// The layer rule for one edge between two placed crates.
fn edge(from: &Component, to: &Component, dependency: &Dependency) -> Option<Violation> {
    let named = || (from.name.to_owned(), to.name.to_owned());
    if from.name == to.name {
        return None;
    }
    if from.layer == Layer::Tooling || to.layer == Layer::Tooling {
        let (from, to) = named();
        return Some(Violation::Tooling { from, to });
    }
    // A fake of a port is how the crate that declares the port tests itself,
    // so the fakes may be named from below as a dev-dependency. Cargo allows
    // the cycle because a dev-dependency is not part of the crate it tests.
    if to.name == TESTKIT && dependency.kind == Kind::Dev {
        return None;
    }
    if to.layer < from.layer || listed(from, to) {
        return None;
    }
    let (from_name, to_name) = named();
    Some(if to.layer == from.layer {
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

/// Whether the table lists `to` as a crate of its own layer `from` may name.
fn listed(from: &Component, to: &Component) -> bool {
    if to.layer != from.layer {
        return false;
    }
    let adapted = matches!(from.role, Role::Adapter { of } if of == to.name);
    adapted || from.siblings.contains(&to.name)
}

fn shipped_fakes(from: &Component, dependency: &Dependency) -> Option<Violation> {
    (dependency.name == TESTKIT && dependency.kind != Kind::Dev).then(|| {
        Violation::TestkitShipped {
            from: from.name.to_owned(),
            kind: dependency.kind,
        }
    })
}

fn required_problem(from: &Component, dependency: &Dependency) -> Option<Violation> {
    let required =
        dependency.name == PROBLEM && dependency.kind == Kind::Normal && !dependency.optional;
    required.then(|| Violation::ProblemRequired {
        from: from.name.to_owned(),
    })
}

#[cfg(test)]
mod tests;
