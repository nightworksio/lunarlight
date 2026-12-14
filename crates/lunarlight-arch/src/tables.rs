//! The layers the TypeScript packages are held to, written into
//! `tables.json` for their tests to read: the layers in order, the
//! layer of each component, the component each runtime adapter carries
//! out, and the components of its own layer each component may name. A
//! package may need a component of a lower layer only, and those of its
//! own its row lists (SPEC 2.2), and an adapter is in the layer of what it
//! carries out. The framework's crates are written in Rust alone and no
//! package is one, so they are left out.

use std::collections::BTreeSet;

use lunarlight_testkit::tables::Tables;
use serde_json::{Map, Value, json};

use crate::Role;
use crate::table::{COMPONENTS, Component, PREFIX, TABLE};

/// `crate_name` as the component the packages are named by: `secret` for
/// `lunarlight-secret`.
fn component(crate_name: &str) -> &str {
    crate_name.strip_prefix(PREFIX).unwrap_or(crate_name)
}

/// The rows of the components, and of what carries, proves and checks
/// them: every row but the framework's.
fn kit() -> impl Iterator<Item = &'static Component> {
    COMPONENTS
        .iter()
        .filter(|row| !TABLE.framework.contains(&row.layer))
}

#[test]
fn the_tables_are_the_constants() {
    let layers: BTreeSet<_> = kit().map(|row| row.layer).collect();
    let placed: Map<String, Value> = kit()
        .filter(|row| row.role == Role::Core)
        .map(|row| {
            (
                component(row.name).to_owned(),
                json!(format!("{:?}", row.layer)),
            )
        })
        .collect();
    let adapters: Map<String, Value> = kit()
        .filter_map(|row| match row.role {
            Role::Adapter { of } => Some((component(row.name).to_owned(), json!(component(of)))),
            _ => None,
        })
        .collect();
    let siblings: Map<String, Value> = kit()
        .filter(|row| row.role == Role::Core && !row.siblings.is_empty())
        .map(|row| {
            // An adapter a core crate names is a dev-dependency it answers
            // its vectors with, which no package needs.
            let core = |name: &&&str| {
                COMPONENTS
                    .iter()
                    .any(|other| other.name == **name && other.role == Role::Core)
            };
            let named: Vec<&str> = row
                .siblings
                .iter()
                .filter(core)
                .map(|name| component(name))
                .collect();
            (component(row.name).to_owned(), json!(named))
        })
        .collect();
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "ADAPTERS": adapters,
            "COMPONENTS": placed,
            "SIBLINGS": siblings,
            "LAYERS": layers.iter().map(|layer| format!("{layer:?}")).collect::<Vec<_>>(),
        }))
        .unwrap();
}
