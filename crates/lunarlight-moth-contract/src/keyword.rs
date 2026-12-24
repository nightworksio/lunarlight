//! Where a schema of the contract holds schemas, and where it holds data.

use lunarlight_json::{Node, Value};

/// The keywords whose values are data the schema holds and not schemas:
/// a `$ref` or an `$id` within one is a value like any other.
const DATA: [&str; 4] = ["const", "default", "enum", "examples"];

/// The keywords whose values are objects of schemas, by names that are not
/// keywords: a property named `$ref` names a property.
const NAMED: [&str; 4] = [
    "$defs",
    "properties",
    "patternProperties",
    "dependentSchemas",
];

/// The keywords whose values name a schema and hold none.
const NAMES: [&str; 2] = ["$ref", "$id"];

/// The schema `schema` and each schema within it, passing over the data
/// each holds. Every keyword but the ones named here holds a schema, a list
/// of them, or a value that is neither an object nor holds one, which is no
/// schema with a keyword.
pub(crate) fn schemas(schema: Node<'_>) -> Vec<Node<'_>> {
    let mut found = Vec::new();
    let mut open = vec![schema];
    while let Some(schema) = open.pop() {
        let Value::Object(object) = schema.value() else {
            continue;
        };
        found.push(schema);
        for member in object.members() {
            match member.name() {
                name if DATA.contains(&name) || NAMES.contains(&name) => {}
                name if NAMED.contains(&name) => open.extend(member.children()),
                _ => match member.value() {
                    Value::Array(items) => open.extend(items.items()),
                    _ => open.push(member),
                },
            }
        }
    }
    found
}

/// Each `$ref` and each `$id` of the schema `schema` and of the schemas
/// within it, as [`schemas`] finds them.
pub(crate) fn identifiers(schema: Node<'_>) -> Vec<Node<'_>> {
    schemas(schema)
        .into_iter()
        .flat_map(|schema| schema.children())
        .filter(|member| NAMES.contains(&member.name()))
        .collect()
}

#[cfg(test)]
mod tests;
