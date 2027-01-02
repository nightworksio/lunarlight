//! A struct with no field, as TypeScript writes one: a plan built by hand,
//! since a schema gives none.

use super::{Plan, plan, planned, text, typescript};

#[test]
fn typescript_writes_a_struct_of_no_field_as_its_index_or_as_nothing() {
    // A schema's object of a typed rest alone is a map before it is a
    // model, so the plan is built here.
    let of = |rest: plan::Remaining| {
        plan::Body::Struct(plan::Fields {
            fields: Vec::new(),
            rest,
        })
    };
    let typed = plan::Remaining::Typed {
        name: "rest".to_owned(),
        ty: plan::Planned::String,
    };
    let plan = Plan {
        collisions: Vec::new(),
        secret: false,
        named: std::collections::BTreeMap::new(),
        items: vec![
            planned("Bag", of(typed)),
            planned("Closed", of(plan::Remaining::Closed)),
            planned("Open", of(plan::Remaining::Open)),
        ],
    };
    let written = typescript::files(&plan);
    let bag = "export interface Bag {\n  [key: string]: string;\n}\n";
    assert!(text(&written, "bag.ts").contains(bag));
    assert!(text(&written, "closed.ts").contains("export interface Closed {}\n"));
    assert!(text(&written, "open.ts").contains("export interface Open {}\n"));
}
