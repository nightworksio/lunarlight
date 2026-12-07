//! The rules of a crate that carries components behind features.
//!
//! A carrier turns each component it carries on by a feature of the
//! component's short name, and the core crates of a layer by a feature of
//! the layer's. Everything it carries is on by default, so a default build
//! is everything, and a variant names what it wants. Lists like these are
//! where a new component is forgotten, so [`findings`] names every place a
//! carrier's manifest and the table differ:
//!
//! - a component it carries whose feature does not turn the component on,
//!   that is not on by default, or that its layer's feature leaves out;
//! - a layer's feature that turns on anything but the core crates of that
//!   layer it carries.
//!
//! A carrier that is whole, as an umbrella crate is, carries every
//! component of its workspace, and is held to more: each is re-exported at
//! the root of its library under its short name, it names nothing that is
//! not a component, and each feature that reaches across the components
//! turns that feature on in every one of them that has it. Who may name the
//! carrier is the layering's question, which [`crate::graph`] answers.

use std::collections::BTreeSet;

use proc_macro2::{TokenStream, TokenTree};

use crate::layout::{Fact, Facts, Role, Table};
use crate::source::{is_ident, is_punct, read, trees};
use crate::workspace::{Kind, Package, ReadError, Workspace};

/// A crate that carries components behind features.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Carrier {
    /// Its package name.
    pub name: &'static str,
    /// Whether it carries every component of its workspace and re-exports
    /// each, as an umbrella crate does, rather than the ones it chooses, as
    /// a binding does.
    pub whole: bool,
}

/// The carriers of a workspace, and the features they share.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Carriers<L: 'static> {
    /// Every carrier.
    pub crates: &'static [Carrier],
    /// Each layer of components with the name of the feature that turns its
    /// core crates on.
    pub layers: &'static [(L, &'static str)],
    /// The features a whole carrier turns on in every component that has
    /// one of the same name, such as the conversion of each error into a
    /// common type.
    pub across: &'static [&'static str],
}

/// Every way the carriers of `carriers` differ from what `table` places in
/// `workspace`, each as a sentence.
///
/// # Errors
///
/// When the library of a whole carrier cannot be read.
pub fn findings<L: Ord>(
    table: &Table<L>,
    workspace: &Workspace,
    carriers: &Carriers<L>,
) -> Result<Vec<String>, ReadError> {
    let layers: Vec<(usize, &str)> = carriers
        .layers
        .iter()
        .map(|(layer, feature)| {
            let rank = table.rows.iter().filter(|row| row.layer < *layer).count();
            (rank, *feature)
        })
        .collect();
    let facts = table.ranked();
    let judged = Judged {
        table: &facts,
        workspace,
        layers: &layers,
        across: carriers.across,
    };
    let mut found = Vec::new();
    for carrier in carriers.crates {
        found.extend(judged.carrier(carrier)?);
    }
    Ok(found)
}

/// What one run of the rules reads.
struct Judged<'a> {
    table: &'a Facts,
    workspace: &'a Workspace,
    layers: &'a [(usize, &'a str)],
    across: &'a [&'a str],
}

impl Judged<'_> {
    fn package(&self, name: &str) -> Option<&Package> {
        self.workspace
            .packages
            .iter()
            .find(|package| package.name == name)
    }

    fn short<'n>(&self, name: &'n str) -> &'n str {
        name.strip_prefix(self.table.prefix).unwrap_or(name)
    }

    /// The components a carrier may carry: every core crate and adapter of
    /// a lower layer that is ever shipped.
    fn components(&self, below: usize) -> impl Iterator<Item = &Fact> {
        self.table.rows.iter().filter(move |row| {
            matches!(row.role, Role::Core | Role::Adapter { .. })
                && row.rank < below
                && !self.table.dev_only.contains(&row.name)
        })
    }

    fn carrier(&self, carrier: &Carrier) -> Result<Vec<String>, ReadError> {
        let name = carrier.name;
        let (Some(package), Some(row)) = (self.package(name), self.table.row(name)) else {
            return Ok(vec![format!(
                "{name} carries components, and is not a placed crate of the workspace; give it a row in {}, or take it out of the carriers there",
                self.table.file
            )]);
        };
        let taken: Vec<&Fact> = self
            .components(row.rank)
            .filter(|component| {
                if carrier.whole {
                    self.package(component.name)
                        .is_some_and(|other| other.workspace == package.workspace)
                } else {
                    package.features.contains_key(self.short(component.name))
                }
            })
            .collect();
        let mut found = Vec::new();
        let on = default_features(package);
        for component in &taken {
            found.extend(self.carried(package, component, &on));
        }
        found.extend(self.layer_features(package, &taken));
        if carrier.whole {
            found.extend(self.names_only_components(package, row.rank));
            found.extend(self.across(package, &taken));
            found.extend(self.re_exported(package, &taken)?);
        }
        Ok(found)
    }

    /// The feature of one component it carries: there, turning the
    /// component on, on by default, and in its layer's feature.
    fn carried(&self, package: &Package, component: &Fact, on: &BTreeSet<&str>) -> Vec<String> {
        let (name, short) = (package.name.as_str(), self.short(component.name));
        let mut found = Vec::new();
        let turned_on = format!("dep:{}", component.name);
        if !package
            .features
            .get(short)
            .is_some_and(|turns| turns.contains(&turned_on))
        {
            found.push(format!(
                "{name} has no feature `{short}` that turns {} on; add `{short} = [\"{turned_on}\"]`",
                component.name
            ));
        }
        if !on.contains(short) {
            found.push(format!(
                "{name} does not turn `{short}` on by default; everything it carries is in its default"
            ));
        }
        if component.role != Role::Core {
            return found;
        }
        let Some((_, layer)) = self.layers.iter().find(|(rank, _)| *rank == component.rank) else {
            found.push(format!(
                "{} is in a layer with no feature of its own; name one in {}",
                component.name, self.table.file
            ));
            return found;
        };
        let in_layer = package
            .features
            .get(*layer)
            .is_some_and(|turns| turns.iter().any(|turned| turned == short));
        if !in_layer {
            found.push(format!(
                "{name}'s feature `{layer}` does not turn `{short}` on, a core crate of its layer"
            ));
        }
        found
    }

    /// Every layer's feature turns on core crates of that layer it carries,
    /// and nothing else.
    fn layer_features(&self, package: &Package, carried: &[&Fact]) -> Vec<String> {
        let mut found = Vec::new();
        for (rank, layer) in self.layers {
            let Some(turns) = package.features.get(*layer) else {
                continue;
            };
            for turned in turns {
                let of_layer = carried.iter().any(|component| {
                    component.rank == *rank
                        && component.role == Role::Core
                        && self.short(component.name) == turned
                });
                if !of_layer {
                    found.push(format!(
                        "{}'s feature `{layer}` turns on `{turned}`, which is not a core crate of the layer that it carries; a layer's feature turns on the layer's components alone",
                        package.name
                    ));
                }
            }
        }
        found
    }

    /// A whole carrier names nothing but the components, so that taking it
    /// brings nothing they do not.
    fn names_only_components(&self, package: &Package, rank: usize) -> Vec<String> {
        package
            .dependencies
            .iter()
            .filter(|dependency| dependency.kind != Kind::Dev)
            .filter(|dependency| {
                !self
                    .components(rank)
                    .any(|component| component.name == dependency.name)
            })
            .map(|dependency| {
                format!(
                    "{} names {}, which is not a component; it names the components and nothing else",
                    package.name, dependency.name
                )
            })
            .collect()
    }

    /// Each feature that reaches across the components turns itself on in
    /// every carried component that declares it.
    fn across(&self, package: &Package, carried: &[&Fact]) -> Vec<String> {
        let mut found = Vec::new();
        for feature in self.across {
            for component in carried {
                let declares = self
                    .package(component.name)
                    .is_some_and(|other| other.features.contains_key(*feature));
                if !declares || self.short(component.name) == *feature {
                    continue;
                }
                let weak = format!("{}?/{feature}", component.name);
                let turned = package
                    .features
                    .get(*feature)
                    .is_some_and(|turns| turns.contains(&weak));
                if !turned {
                    found.push(format!(
                        "{}'s feature `{feature}` does not turn on `{weak}`",
                        package.name
                    ));
                }
            }
        }
        found
    }

    /// Each carried component is re-exported at the root of the library,
    /// as `pub use <crate> as <short name>;`.
    fn re_exported(&self, package: &Package, carried: &[&Fact]) -> Result<Vec<String>, ReadError> {
        let Some(library) = &package.library else {
            return Ok(vec![format!(
                "{} has no library to re-export the components from",
                package.name
            )]);
        };
        let text = read(library)?;
        let exports = re_exports(&text);
        Ok(carried
            .iter()
            .filter_map(|component| {
                let path = component.name.replace('-', "_");
                let alias = self.short(component.name).replace('-', "_");
                let there = exports.contains(&(path.clone(), alias.clone()));
                (!there).then(|| {
                    format!(
                        "{} does not re-export {}; add `pub use {path} as {alias};` to {}",
                        package.name,
                        component.name,
                        self.workspace.label(library)
                    )
                })
            })
            .collect())
    }
}

/// Every feature `default` turns on, itself among them, through the
/// features it names and theirs.
fn default_features(package: &Package) -> BTreeSet<&str> {
    let mut on = BTreeSet::new();
    let mut next = vec!["default"];
    while let Some(feature) = next.pop() {
        if !on.insert(feature) {
            continue;
        }
        if let Some(turns) = package.features.get(feature) {
            next.extend(
                turns
                    .iter()
                    .map(String::as_str)
                    .filter(|turned| !turned.contains(':') && !turned.contains('/')),
            );
        }
    }
    on
}

/// Each `pub use <path> as <alias>;` at the top level of `text`, as the
/// pair of the two names. A file that is no Rust re-exports nothing.
fn re_exports(text: &str) -> BTreeSet<(String, String)> {
    let Ok(stream) = text.parse::<TokenStream>() else {
        return BTreeSet::new();
    };
    let tokens = trees(stream);
    tokens
        .windows(6)
        .filter(|window| {
            is_ident(window.first(), "pub")
                && is_ident(window.get(1), "use")
                && is_ident(window.get(3), "as")
                && is_punct(window.get(5), ';')
        })
        .filter_map(|window| match (window.get(2), window.get(4)) {
            (Some(TokenTree::Ident(path)), Some(TokenTree::Ident(alias))) => {
                Some((path.to_string(), alias.to_string()))
            }
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests;
