//! Which types of a plan hold a secret, and what a language that prints a
//! value by its fields leaves out for one.

use std::fmt;

use super::plan::{Body, Item, Plan, Planned, Remaining};

/// What is printed in a secret's place, in every language.
pub(super) const REDACTED: &str = "[REDACTED]";

/// The types of a schema that hold a secret, where they are asked for as
/// [shapes](crate::Generator::shapes): an array and a dict print whole
/// whatever holds them, so no file is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    types: Vec<String>,
}

impl Shown {
    /// That each of `types` would print a secret it holds.
    #[must_use]
    pub const fn new(types: Vec<String>) -> Self {
        Self { types }
    }

    /// The name of each type that holds one, as the language writes it.
    #[must_use]
    pub fn types(&self) -> &[String] {
        &self.types
    }

    /// Its kind, `shown`, the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "shown"
    }
}

impl fmt::Display for Shown {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (at, name) in self.types.iter().enumerate() {
            let before = if at > 0 { ", " } else { "" };
            write!(formatter, "{before}`{name}`")?;
        }
        formatter.write_str(" would print a secret as a shape")
    }
}

impl std::error::Error for Shown {}

/// The name of each item of `plan` that holds a secret itself, rather than
/// by another's name.
pub(super) fn secretive(plan: &Plan) -> Vec<String> {
    let items = plan.items.iter();
    items
        .filter(|item| item.secret || secretly(&item.body))
        .map(|item: &Item| item.name.clone())
        .collect()
}

/// Whether `body` holds a secret itself, rather than by the name of another
/// type.
pub(super) fn secretly(body: &Body) -> bool {
    parts(body).into_iter().any(marked)
}

/// Whether a value of the item at `id` holds a secret, itself or through any
/// type it names.
pub(super) fn holds(plan: &Plan, id: usize) -> bool {
    let mut seen = vec![false; plan.items.len()];
    let mut next = vec![id];
    while let Some(at) = next.pop() {
        match seen.get_mut(at) {
            Some(visited) if !*visited => *visited = true,
            _ => continue,
        }
        let Some(item) = plan.item(at) else {
            continue;
        };
        if item.secret || secretly(&item.body) {
            return true;
        }
        let mut named = Vec::new();
        item.body.refers(&mut named);
        next.extend(named.into_iter().map(|other| other.id));
    }
    false
}

/// Whether a value of `planned` is a secret, or holds one, itself or through
/// any type it names.
pub(super) fn reaches(plan: &Plan, planned: &Planned) -> bool {
    let mut named = Vec::new();
    planned.names(&mut named);
    marked(planned) || named.into_iter().any(|item| holds(plan, item.id))
}

/// Each type `body` holds.
fn parts(body: &Body) -> Vec<&Planned> {
    match body {
        Body::Struct(fields) | Body::Variant { fields, .. } => {
            let mut parts: Vec<&Planned> = fields.fields.iter().map(|field| &field.ty).collect();
            if let Remaining::Typed { ty, .. } = &fields.rest {
                parts.push(ty);
            }
            parts
        }
        Body::Untagged(options) => options.iter().collect(),
        Body::Alias(ty) => vec![ty],
        Body::Tagged { .. } | Body::Words(_) | Body::Unrecognised { .. } => Vec::new(),
    }
}

/// Whether `planned` is a secret, or holds one written in place.
fn marked(planned: &Planned) -> bool {
    match planned {
        Planned::Secret(_) => true,
        Planned::Nullable(inner) | Planned::List(inner) | Planned::Map(inner) => marked(inner),
        Planned::Tuple(items) => items.iter().any(marked),
        Planned::Any
        | Planned::Null
        | Planned::Boolean
        | Planned::Integer(_)
        | Planned::Number
        | Planned::String
        | Planned::Constants(_)
        | Planned::Item(_) => false,
    }
}

/// Whether a field of `planned` is left out of what its class prints: where
/// it holds a secret, or names an alias or a union that does, which has no
/// class of its own to leave it out. A class it names leaves out its own.
pub(super) fn hides(plan: &Plan, planned: &Planned) -> bool {
    let mut seen = vec![false; plan.items.len()];
    let mut next = vec![planned];
    while let Some(at) = next.pop() {
        if marked(at) {
            return true;
        }
        let mut named = Vec::new();
        at.names(&mut named);
        for item in named {
            let Some(body) = plan.item(item.id).map(|item| &item.body) else {
                continue;
            };
            match seen.get_mut(item.id) {
                Some(visited) if !*visited => *visited = true,
                _ => continue,
            }
            if matches!(body, Body::Alias(_) | Body::Untagged(_)) {
                next.extend(parts(body));
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shape_that_would_print_a_secret_is_said_by_its_name() {
        let shown = Shown::new(vec!["A".to_owned(), "B".to_owned()]);
        assert_eq!(shown.types(), ["A", "B"]);
        assert_eq!(shown.kind(), "shown");
        assert_eq!(
            shown.to_string(),
            "`A`, `B` would print a secret as a shape"
        );
    }
}
