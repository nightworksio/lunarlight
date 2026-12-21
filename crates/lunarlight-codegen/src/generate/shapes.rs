//! The types of a plan in PHP as the arrays `json_decode` makes of their
//! JSON: a type of phpstan's for each, all of them in the doc of one
//! interface, `Shapes`, for a class to import what it names.
//!
//! phpstan has no type that holds itself, so where types hold one another
//! in a circle, a later one's reference to an earlier one, or to itself, is
//! `mixed`. It tells the shapes of a union apart by their tag only where
//! each says every member it has, so a shape is written without the ones
//! the schema leaves open.

use std::collections::BTreeSet;

use super::File;
use super::php::{documented, head, read, union};
use super::plan::{Body, Fields, Item, Plan, Planned, Reference, Remaining};
use crate::writer::lines as lines_of;

/// The interface that carries the types, and the stem of its file.
pub(super) const SHAPES: &str = "Shapes";

/// The type of what a value holds that the types were not generated with.
const UNRECOGNISED: &str = "_Unrecognised";

/// What a number is in the JSON: `json_decode` makes an `int` of `1`.
const NUMBER: &str = "float|int";

/// The names, in lower case, no type can have beside those PHP keeps: what
/// phpstan reads as a type of its own, and the interface.
const TAKEN: [&str; 7] = [
    "boolean", "double", "integer", "noreturn", "number", "scalar", "shapes",
];

/// `name` as the name of one of phpstan's types: with `_` after it where it
/// is one that is taken, as a word PHP reserves has.
pub(super) fn unreserved(name: String) -> String {
    if TAKEN.contains(&name.to_ascii_lowercase().as_str()) {
        format!("{name}_")
    } else {
        name
    }
}

/// The one file of `plan`, in `namespace`.
pub(super) fn files(plan: &Plan, namespace: &str) -> Vec<File> {
    let mut said = "The types, each as the array `json_decode` makes of its JSON: \
        `@phpstan-import-type` takes one from here."
        .to_owned();
    for (id, item) in plan.items.iter().enumerate() {
        let shape = Shape { plan, id };
        say(&mut said, item.doc.as_deref(), &item.name, &shape.of(item));
    }
    let unrecognised = |item: &Item| {
        matches!(item.body, Body::Unrecognised { .. })
            || (item.open && matches!(item.body, Body::Words(_)))
    };
    if plan.items.iter().any(unrecognised) {
        say(
            &mut said,
            Some(
                "A string these types were not generated with. No value is this one: it stands for any that no type\nnames, so that a comparison with one that is named leaves it out.",
            ),
            UNRECOGNISED,
            "'_unrecognised'",
        );
    }
    let mut writer = head(namespace);
    writer.doc(&said);
    writer.line(&format!("interface {SHAPES}"));
    writer.open("{");
    writer.close("}");
    vec![File::new(format!("{SHAPES}.php"), writer.finish())]
}

/// Adds the type `name`, which is `shape`, to what is `said`, after its
/// `doc`.
fn say(said: &mut String, doc: Option<&str>, name: &str, shape: &str) {
    let tag = format!("@phpstan-type {name} {shape}");
    for part in doc.into_iter().chain([tag.as_str()]) {
        said.push_str("\n\n");
        said.push_str(part);
    }
}

/// The item at `id` of a plan, written as a type of phpstan's.
struct Shape<'a> {
    plan: &'a Plan,
    id: usize,
}

impl Shape<'_> {
    /// What `item` is.
    fn of(&self, item: &Item) -> String {
        match &item.body {
            Body::Struct(fields) => self.fields(Vec::new(), fields),
            Body::Variant {
                tag, value, fields, ..
            } => self.fields(
                vec![format!("{}: {},", key(tag), documented(value))],
                fields,
            ),
            Body::Tagged {
                variants, other, ..
            } => {
                let variants = variants.iter().map(|choice| &choice.item);
                let named = |item: &Reference| self.named(item);
                union(variants.chain(other).flat_map(named).collect())
            }
            Body::Untagged(options) => {
                union(options.iter().flat_map(|ty| self.parts(ty)).collect())
            }
            Body::Words(words) => {
                let words = words.iter().map(|word| documented(&word.value));
                let other = item.open.then(|| UNRECOGNISED.to_owned());
                union(words.chain(other).collect())
            }
            Body::Alias(ty) => union(self.parts(ty)),
            Body::Unrecognised { tag, known, .. } => {
                let rest = "...<string, mixed>,".to_owned();
                if let Some(tag) = tag {
                    return array(&[format!("{}: {UNRECOGNISED},", key(tag)), rest]);
                }
                let known = known.iter().map(|known| format!("{}?: never,", key(known)));
                let lines: Vec<String> = known.chain([rest]).collect();
                format!("{UNRECOGNISED}|{}", array(&lines))
            }
        }
    }

    /// The array of `fields`, each of `lines` before them.
    fn fields(&self, mut lines: Vec<String>, fields: &Fields) -> String {
        for field in &fields.fields {
            let doc = field.doc.iter().flat_map(|doc| lines_of(doc));
            lines.extend(doc.map(|line| format!("// {line}")));
            let optional = if field.required { "" } else { "?" };
            let ty = union(self.parts(&field.ty));
            lines.push(format!("{}{optional}: {ty},", key(&field.json)));
        }
        if let Remaining::Typed { ty, .. } = &fields.rest {
            lines.push(format!("...<string, {}>,", union(self.parts(ty))));
        }
        array(&lines)
    }

    /// The types `ty` is, of a union.
    fn parts(&self, ty: &Planned) -> Vec<String> {
        read(ty, NUMBER, &mut |item| self.named(item))
    }

    /// What this item refers to `item` as: its name, or `mixed` where it is
    /// this item or an earlier one that refers back to it.
    fn named(&self, item: &Reference) -> Vec<String> {
        let back = item.id <= self.id && self.reached(item);
        vec![if back {
            "mixed".to_owned()
        } else {
            item.name.clone()
        }]
    }

    /// Whether what `from` is refers to this item, through any others.
    fn reached(&self, from: &Reference) -> bool {
        let mut seen = BTreeSet::from([from.id]);
        let mut next = vec![from];
        while let Some(item) = next.pop() {
            if item.id == self.id {
                return true;
            }
            let mut refers = Vec::new();
            if let Some(item) = self.plan.item(item.id) {
                item.body.refers(&mut refers);
            }
            next.extend(refers.into_iter().filter(|item| seen.insert(item.id)));
        }
        false
    }
}

/// The shape of an array of `lines`, each on a line of its own.
fn array(lines: &[String]) -> String {
    if lines.is_empty() {
        return "array{}".to_owned();
    }
    format!("array{{\n    {}\n}}", lines.join("\n    "))
}

/// `name` as the key of a shape: as it is where phpstan reads a name, or a
/// whole number, which PHP makes a key's string of digits, and otherwise as
/// a string.
fn key(name: &str) -> String {
    let named = name.starts_with(|first: char| first.is_ascii_alphabetic() || first == '_')
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
    let whole = name
        .parse::<i64>()
        .is_ok_and(|whole| whole.to_string() == name);
    if named || whole {
        name.to_owned()
    } else {
        documented(name)
    }
}
