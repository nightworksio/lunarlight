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
//!   layer it carries;
//! - a part of a component it carries that is not one: a feature named
//!   `<component>-<part>` is a part where `<part>` is a feature of the
//!   component's crate, which it turns on with the component, by default.
//!   So a build may leave out what the component's crate makes optional,
//!   as `webhook-sign` leaves out the signer of `lunarlight-webhook`, and
//!   nothing else under a component's name.
//!
//! A binding may carry a component through another carrier it names, as
//! the wasm module and the PHP extension carry the engines through the
//! bridge: its feature turns on the feature of the same name in the carrier
//! beneath it, and what that feature turns on counts as turned on by its
//! own.
//!
//! A carrier that is whole, as an umbrella crate is, carries every
//! component of its workspace, and is held to more: each is re-exported at
//! the root of its library under its short name, each feature its crate
//! makes optional is a part the carrier has, it names nothing that is not
//! a component, and each feature that reaches across the components turns
//! that feature on in every one of them that has it. A feature of a
//! component's crate is a part but for [`NO_PART`] and the features that
//! reach across, so a build of the carrier leaves out of each component
//! what a build of the crate alone may leave out. Every part is in its
//! default but those of [`Carriers::opt_in`], which a build asks for by
//! name. Who may name the carrier
//! is the layering's question, which [`crate::graph`] answers.
//!
//! What a whole carrier's manifest and library list follows from the table
//! and the components' manifests alone, so [`written`] writes those lists,
//! and holds the files to what it writes.

use std::collections::BTreeSet;
use std::path::PathBuf;

use proc_macro2::{TokenStream, TokenTree};

use crate::layout::{Fact, Facts, Table};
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
    /// The components a whole carrier names off wasm32 alone, by package
    /// name: each reaches a runtime or a C library that no wasm32 target
    /// has, so the carrier's default builds on every target.
    pub native: &'static [&'static str],
    /// The features of a component's crate that a whole carrier has a part
    /// for but leaves out of its default, by name: what the crate keeps for
    /// a build that asks for it, such as a weak hash a format still names,
    /// so that taking the carrier turns none of them on.
    pub opt_in: &'static [&'static str],
}

/// The features of a component's crate that are no part of it: its
/// default, which a carrier's own default stands for, and its fakes, which
/// only a test turns on.
pub const NO_PART: &[&str] = &["default", "testing"];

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
    over_each(table, workspace, carriers, &|judged, carrier| {
        judged.carrier(carrier)
    })
}

/// What is asked of a carrier, by what is known of its workspace.
type Judge<'j, T> = &'j dyn Fn(&Judged<'_>, &Carrier) -> Result<Vec<T>, ReadError>;

/// What `judge` answers of each carrier of `carriers`, one after another,
/// over `table` and `workspace`.
fn over_each<L: Ord, T>(
    table: &Table<L>,
    workspace: &Workspace,
    carriers: &Carriers<L>,
    judge: Judge<'_, T>,
) -> Result<Vec<T>, ReadError> {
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
        native: carriers.native,
        opt_in: carriers.opt_in,
        carriers: carriers.crates,
    };
    let mut found = Vec::new();
    for carrier in carriers.crates {
        found.extend(judge(&judged, carrier)?);
    }
    Ok(found)
}

/// What one run of the rules reads.
struct Judged<'a> {
    table: &'a Facts,
    workspace: &'a Workspace,
    layers: &'a [(usize, &'a str)],
    across: &'a [&'a str],
    native: &'a [&'a str],
    opt_in: &'a [&'a str],
    carriers: &'a [Carrier],
}

impl Judged<'_> {
    fn package(&self, name: &str) -> Option<&Package> {
        self.workspace
            .packages
            .iter()
            .find(|package| package.name == name)
    }

    /// What `feature` of `package` turns on, and what it turns on through
    /// each carrier it names: `<carrier>/<feature>` stands for everything
    /// that feature of the carrier turns on, so a binding over another
    /// carries what it reaches through the one beneath. The weak form,
    /// `<carrier>?/<feature>`, turns nothing on in a build where nothing
    /// else turns the carrier on, so it stands for that feature only where
    /// what is turned on names the carrier in a form that turns it on.
    fn turns(&self, package: &Package, feature: &str) -> Vec<String> {
        let mut found = Vec::new();
        let mut seen = BTreeSet::new();
        let mut on: BTreeSet<String> = BTreeSet::new();
        let mut weak: Vec<(String, String)> = Vec::new();
        let mut next = vec![(package.name.clone(), feature.to_owned())];
        loop {
            while let Some((name, feature)) = next.pop() {
                if !seen.insert((name.clone(), feature.clone())) {
                    continue;
                }
                let own = (name == package.name).then_some(package);
                let Some(turns) = own
                    .or_else(|| self.package(&name))
                    .and_then(|carrier| carrier.features.get(&feature))
                else {
                    continue;
                };
                for turned in turns {
                    found.push(turned.clone());
                    on.extend(turned_on(turned).map(str::to_owned));
                    let Some((carrier, its)) = turned.split_once('/') else {
                        // Another feature of the same crate, which turns on
                        // what it turns on; no feature is named `dep:…`.
                        next.push((name.clone(), turned.clone()));
                        continue;
                    };
                    let (carrier, strong) = carrier
                        .strip_suffix('?')
                        .map_or((carrier, true), |carrier| (carrier, false));
                    if self.carriers.iter().any(|listed| listed.name == carrier) {
                        let beneath = (carrier.to_owned(), its.to_owned());
                        if strong { &mut next } else { &mut weak }.push(beneath);
                    }
                }
            }
            let (ready, waiting): (Vec<_>, Vec<_>) = weak
                .into_iter()
                .partition(|(carrier, _)| on.contains(carrier));
            weak = waiting;
            if ready.is_empty() {
                return found;
            }
            next = ready;
        }
    }

    fn short<'n>(&self, name: &'n str) -> &'n str {
        name.strip_prefix(self.table.prefix).unwrap_or(name)
    }

    /// The components a carrier may carry: every core crate, backend and
    /// adapter of a lower layer that is ever shipped. A host crate is none:
    /// it reaches its host for itself, and carries out no component's port.
    /// A crate of the framework is none: the framework is built over the
    /// components, and nothing below it carries it.
    fn components(&self, below: usize) -> impl Iterator<Item = &Fact> {
        self.table.rows.iter().filter(move |row| {
            row.role.is_component()
                && row.rank < below
                && !row.framework
                && !self.table.dev_only.contains(&row.name)
        })
    }

    /// The package of `carrier`, its rank and the components it carries,
    /// or `None` where it is no placed crate of the workspace.
    fn taken(&self, carrier: &Carrier) -> Option<(&Package, usize, Vec<&Fact>)> {
        let (package, row) = (self.package(carrier.name)?, self.table.row(carrier.name)?);
        let taken = self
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
        Some((package, row.rank, taken))
    }

    fn carrier(&self, carrier: &Carrier) -> Result<Vec<String>, ReadError> {
        let name = carrier.name;
        let Some((package, rank, taken)) = self.taken(carrier) else {
            return Ok(vec![format!(
                "{name} carries components, and is not a placed crate of the workspace; give it a row in {}, or take it out of the carriers there",
                self.table.file
            )]);
        };
        let mut found = Vec::new();
        let on = default_features(package);
        for component in &taken {
            found.extend(self.carried(package, component, &on));
        }
        found.extend(self.layer_features(package, &taken));
        found.extend(self.parts(package, &taken, &on));
        if carrier.whole {
            found.extend(self.every_part(package, &taken));
            found.extend(self.native_carried(package, &taken));
            found.extend(self.names_only_components(package, rank));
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
        if !self.turns(package, short).contains(&turned_on) {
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
        if !component.role.is_core() {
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
                        && component.role.is_core()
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

    /// Each feature named after a component it carries and a part, as
    /// `webhook-sign`, turns on the component and that feature of its
    /// crate, which the crate has, and is on by default. A feature that is
    /// itself a component's, as `egress-reqwest`, is no part.
    fn parts(&self, package: &Package, carried: &[&Fact], on: &BTreeSet<&str>) -> Vec<String> {
        let name = package.name.as_str();
        let mut found = Vec::new();
        for (feature, own) in &package.features {
            if self
                .table
                .rows
                .iter()
                .any(|row| self.short(row.name) == feature)
            {
                continue;
            }
            // The component whose name is the longest that the feature
            // starts with, so `store-postgres-pool` is a part of
            // `store-postgres` where both are carried.
            let Some((component, part)) = carried
                .iter()
                .filter_map(|component| {
                    let short = self.short(component.name);
                    let part = feature.strip_prefix(short)?.strip_prefix('-')?;
                    Some((*component, part))
                })
                .max_by_key(|(component, _)| component.name.len())
            else {
                continue;
            };
            let short = self.short(component.name);
            let declared = self
                .package(component.name)
                .is_some_and(|crate_| crate_.features.contains_key(part));
            if !declared {
                found.push(format!(
                    "{name}'s feature `{feature}` is named as a part of {}, which has no feature `{part}`; a feature under a component's name turns on a feature of its crate",
                    component.name
                ));
                continue;
            }
            // The component is its own feature, and the part may be turned
            // on through a carrier beneath.
            let reached = self.turns(package, feature);
            let strong = format!("{}/{part}", component.name);
            let weak = format!("{}?/{part}", component.name);
            let turns_on = |wanted: &str| reached.iter().any(|turned| turned == wanted);
            if !own.iter().any(|turned| turned == short) || !(turns_on(&strong) || turns_on(&weak))
            {
                found.push(format!(
                    "{name}'s feature `{feature}` does not turn on `{short}` and `{strong}`, the component and the part it is named after"
                ));
            }
            let asked = on.contains(feature.as_str());
            if self.opt_in.contains(&part) {
                if asked {
                    found.push(format!(
                        "{name} turns `{feature}` on by default; `{part}` is a part a build asks for by name, so it stays out of the default"
                    ));
                }
            } else if !asked {
                found.push(format!(
                    "{name} does not turn `{feature}` on by default; everything it carries is in its default"
                ));
            }
        }
        found
    }

    /// The features of `component`'s crate that are parts of it: each but
    /// [`NO_PART`] and those that reach across the components, by name.
    fn parts_of(&self, component: &str) -> Vec<&str> {
        self.package(component)
            .map(|crate_| {
                crate_
                    .features
                    .keys()
                    .map(String::as_str)
                    .filter(|feature| !NO_PART.contains(feature) && !self.across.contains(feature))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// A whole carrier has a part for each feature a component's crate
    /// makes optional, so nothing the crate leaves out is forced on or out
    /// of reach through the carrier. A part whose name is a component's
    /// could be told from neither, so the crate's feature is named instead.
    fn every_part(&self, package: &Package, carried: &[&Fact]) -> Vec<String> {
        let name = package.name.as_str();
        let mut found = Vec::new();
        for component in carried {
            let short = self.short(component.name);
            for part in self.parts_of(component.name) {
                let feature = format!("{short}-{part}");
                let taken = self
                    .table
                    .rows
                    .iter()
                    .find(|row| self.short(row.name) == feature);
                if let Some(row) = taken {
                    found.push(format!(
                        "{}'s feature `{part}` would be the part `{feature}` of {name}, which is the name of {}; rename the feature",
                        component.name, row.name
                    ));
                } else if !package.features.contains_key(&feature) {
                    let default = if self.opt_in.contains(&part) {
                        "leave it out of the default, as a part a build asks for by name"
                    } else {
                        "turn it on by default"
                    };
                    found.push(format!(
                        "{name} has no feature `{feature}` for the feature `{part}` of {}; add `{feature} = [\"{short}\", \"{}?/{part}\"]` and {default}",
                        component.name, component.name
                    ));
                }
            }
        }
        found
    }

    /// Each component the table names off wasm32 alone is one a whole
    /// carrier carries, so the list says nothing of a crate it does not.
    fn native_carried(&self, package: &Package, carried: &[&Fact]) -> Vec<String> {
        self.native
            .iter()
            .filter(|name| !carried.iter().any(|component| component.name == **name))
            .map(|name| {
                format!(
                    "{name} is named off wasm32 alone in {}, and is no component {} carries; take it out of that list",
                    self.table.file, package.name
                )
            })
            .collect()
    }

    /// Each component `carried` holds, as [`written`] names it, by its
    /// short name.
    fn named<'s>(&'s self, carried: &[&'s Fact]) -> Vec<written::Named<'s>> {
        let mut named: Vec<written::Named<'s>> = carried
            .iter()
            .map(|component| {
                let short = self.short(component.name);
                let features = self.package(component.name).map(|crate_| &crate_.features);
                let declares =
                    |feature: &str| features.is_some_and(|all| all.contains_key(feature));
                let layer = self
                    .layers
                    .iter()
                    .find(|(rank, _)| *rank == component.rank)
                    .filter(|_| component.role.is_core())
                    .map(|(_, layer)| *layer);
                written::Named {
                    name: component.name,
                    short,
                    layer,
                    native: self.native.contains(&component.name),
                    defaults: declares("default"),
                    parts: self.parts_of(component.name),
                    opt_in: self
                        .parts_of(component.name)
                        .into_iter()
                        .filter(|part| self.opt_in.contains(part))
                        .collect(),
                    across: self
                        .across
                        .iter()
                        .copied()
                        .filter(|feature| *feature != short && declares(feature))
                        .collect(),
                }
            })
            .collect();
        named.sort_by_key(|one| one.short);
        named
    }

    /// Each file of a whole carrier that is not what [`written`] makes of
    /// it, with the text it is to hold: its manifest, and its library where
    /// it has one. A carrier that is no placed crate is named by
    /// [`findings`], and has nothing written.
    fn unwritten(&self, carrier: &Carrier) -> Result<Vec<(PathBuf, String)>, ReadError> {
        let Some((package, _, taken)) = self.taken(carrier).filter(|_| carrier.whole) else {
            return Ok(Vec::new());
        };
        let named = self.named(&taken);
        let layers: Vec<&str> = self.layers.iter().map(|(_, layer)| *layer).collect();
        let mut files = vec![(
            package.directory.join("Cargo.toml"),
            written::MANIFEST,
            written::manifest(&named, &layers, self.across),
        )];
        if let Some(library) = &package.library {
            files.push((library.clone(), written::LIBRARY, written::library(&named)));
        }
        let mut found = Vec::new();
        for (path, mark, below) in files {
            let own = read(&path)?;
            let text = written::kept(&own, mark) + &below;
            if text != own {
                found.push((path, text));
            }
        }
        Ok(found)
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

/// What a feature's entry turns on, where it turns something on:
/// `dep:<name>`, `<name>` and `<name>/<feature>` do, and `<name>?/…` does
/// not. A weak entry is waited on only for a carrier, so what else is
/// turned on is kept beside the carriers and never asked about.
fn turned_on(turned: &str) -> Option<&str> {
    let carrier = turned.strip_prefix("dep:").unwrap_or(turned);
    let carrier = carrier
        .split_once('/')
        .map_or(carrier, |(carrier, _)| carrier);
    (!carrier.ends_with('?')).then_some(carrier)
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

pub mod written;

#[cfg(test)]
mod tests;
