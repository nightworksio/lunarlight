//! The layers the TypeScript packages are held to, written into
//! `tables.json` for their tests to read: the layers in order, the
//! layer of each component, the component each adapter or backend of its
//! own layer carries out, and the rank of each component, adapter and
//! backend within its layer. A package may need a component of a lower
//! layer, or of its own at a lower rank (SPEC 2.2), and an adapter is in
//! the layer of what it carries out. One that adapts a crate of a lower
//! layer stands in its own, so it is written as a component of that layer.
//! The framework's crates are written in Rust alone and no package is one,
//! so they are left out.

use std::collections::BTreeSet;

use lunarlight_testkit::tables::Tables;
use serde_json::{Map, Value, json};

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
    // What a row carries out, where that is of its own layer.
    let beside = |row: &Component| {
        row.role
            .of()
            .filter(|of| TABLE.row(of).is_some_and(|other| other.layer == row.layer))
    };
    let placed: Map<String, Value> = kit()
        .filter(|row| row.role.is_component() && beside(*row).is_none())
        .map(|row| {
            (
                component(row.name).to_owned(),
                json!(format!("{:?}", row.layer)),
            )
        })
        .collect();
    let adapters: Map<String, Value> = kit()
        .filter_map(|row| {
            Some((
                component(row.name).to_owned(),
                json!(component(beside(row)?)),
            ))
        })
        .collect();
    let ranks: Map<String, Value> = kit()
        .filter(|row| row.role.is_component())
        .map(|row| (component(row.name).to_owned(), json!(row.rank)))
        .collect();
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "ADAPTERS": adapters,
            "COMPONENTS": placed,
            "LAYERS": layers.iter().map(|layer| format!("{layer:?}")).collect::<Vec<_>>(),
            "RANKS": ranks,
        }))
        .unwrap();
}
