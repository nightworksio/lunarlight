//! An adapter is found by its name: a type of an adapter or a backend that
//! carries out one port is `<Host><Port>`, as `S3Objects` is, so the `Kv`
//! over `DynamoDB` is the one that ends in `Kv`. One that carries out several
//! has its host's name alone, or any other.

use std::collections::BTreeSet;

use crate::layout::Role;
use crate::source::{Finding, Rule};

use super::{Implemented, Item, Surveyed, implemented};

/// The adapters named otherwise, by their component: `SpinLlm` and
/// `WorkersAi` are the hosts' own names for what they are, and a `Notifier`
/// sends what any `Transport` takes, so no host names it.
const OTHERWISE: &[(&str, &str)] = &[
    ("llm-spin", "SpinLlm"),
    ("llm-workers", "WorkersAi"),
    ("signin-mailer", "Notifier"),
];

/// What a port says of a connection that is open, which names no host's
/// service: a type that carries one out is a part of the adapter.
const PARTS: &[&str] = &["Current", "Opened", "Staged", "Stream", "WebSocket"];

/// Every public type of an adapter or a backend that carries out one port
/// and is not named after it.
///
/// A port is a trait one of `ports` names, of another crate. Not seen: a type that carries a
/// port out for a type of another crate, and an `impl` a macro writes.
pub(super) fn findings(
    component: &Surveyed<'_>,
    short: &str,
    ports: &BTreeSet<String>,
) -> Vec<Finding> {
    if !matches!(
        component.row.role,
        Role::Adapter { .. } | Role::Backend { .. }
    ) {
        return Vec::new();
    }
    let impls: Vec<Implemented> = component
        .items
        .iter()
        .filter(|item| item.keyword == "impl")
        .map(implemented)
        .collect();
    let carried = |item: &Item| -> BTreeSet<String> {
        impls
            .iter()
            .filter(|implemented| implemented.self_name == item.name)
            .filter_map(|implemented| implemented.trait_name.clone())
            .filter(|name| ports.contains(name) && !PARTS.contains(&name.as_str()))
            .filter(|name| component.ports.iter().all(|own| own.name != *name))
            .collect()
    };
    component
        .items
        .iter()
        .filter(|item| item.keyword == "struct" && item.public)
        .filter(|item| !OTHERWISE.contains(&(short, item.name.as_str())))
        .filter_map(|item| {
            let carried = carried(item);
            let port = carried.first().filter(|_| carried.len() == 1)?;
            (!item.name.ends_with(port.as_str())).then(|| {
                item.finding(Rule::Ports, format!(
                    "`{}` carries out the port `{port}`; name it `<Host>{port}`, as every adapter of one port is named",
                    item.name
                ))
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
