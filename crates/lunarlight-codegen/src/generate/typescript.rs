//! The types of a plan in TypeScript.
//!
//! A file for each type, which imports the others it names as types only,
//! and `index.ts`, which exports every one. A field keeps the JSON's name,
//! in quotes where it is no identifier, since a TypeScript property may be
//! any text and a client reads the JSON as it is. An alias that reaches
//! itself through aliases and unions alone, with no array, tuple, map or
//! interface between, is one TypeScript refuses to read (TS2456), so it is
//! written as `unknown`, as PHP writes `mixed` where it cannot say one.

use lunarlight_schema::Constant;

use super::plan::{Body, Fields, Item, Plan, Planned, Remaining};
use super::{File, HEADER};
use crate::language::Language;
use crate::literal::Style;
use crate::writer::Writer;

/// The files of `plan`: one for each type, and `index.ts`.
pub(super) fn files(plan: &Plan) -> Vec<File> {
    let mut files = Vec::with_capacity(plan.items.len().saturating_add(1));
    for (id, item) in plan.items.iter().enumerate() {
        files.push(File::new(
            format!("{}.ts", item.stem),
            written(plan, id, item),
        ));
    }
    files.push(File::new("index.ts".to_owned(), index(plan)));
    files
}

/// `index.ts`: every type, exported.
fn index(plan: &Plan) -> String {
    let mut writer = Writer::new(Language::TypeScript);
    writer.comment(HEADER);
    let mut items: Vec<&Item> = plan.items.iter().collect();
    items.sort_by(|one, other| one.stem.cmp(&other.stem));
    if !items.is_empty() {
        writer.blank();
    }
    for item in items {
        let from = literal(&format!("./{}.js", item.stem));
        writer.line(&format!("export type {{ {} }} from {from};", item.name));
    }
    writer.finish()
}

/// The file of the item at `id`.
fn written(plan: &Plan, id: usize, item: &Item) -> String {
    let mut writer = Writer::new(Language::TypeScript);
    writer.comment(HEADER);
    writer.blank();
    let circular = names_itself(plan, id);
    let mut named = Vec::new();
    if !circular {
        item.body.refers(&mut named);
    }
    named.retain(|other| *other != id);
    named.sort_by(|one, other| plan.stem(*one).cmp(plan.stem(*other)));
    named.dedup();
    for other in &named {
        let from = literal(&format!("./{}.js", plan.stem(*other)));
        writer.line(&format!(
            "import type {{ {} }} from {from};",
            plan.name(*other)
        ));
    }
    if !named.is_empty() {
        writer.blank();
    }
    if let Some(doc) = &item.doc {
        writer.doc(doc);
    }
    let name = &item.name;
    if circular {
        writer.line(&format!("export type {name} = unknown;"));
        return writer.finish();
    }
    match &item.body {
        Body::Struct(fields) => interface(&mut writer, plan, name, None, fields),
        Body::Variant {
            tag, value, fields, ..
        } => interface(&mut writer, plan, name, Some((tag, value)), fields),
        Body::Tagged { variants, .. } => {
            let options: Vec<&str> = variants
                .iter()
                .map(|choice| plan.name(choice.item))
                .collect();
            writer.line(&format!("export type {name} = {};", options.join(" | ")));
        }
        Body::Untagged(options) => {
            let options: Vec<String> = options.iter().map(|option| ty(plan, option)).collect();
            writer.line(&format!("export type {name} = {};", options.join(" | ")));
        }
        Body::Words(words) => {
            let values: Vec<String> = words.iter().map(|word| literal(&word.value)).collect();
            writer.line(&format!("export type {name} = {};", values.join(" | ")));
        }
        Body::Alias(planned) => {
            writer.line(&format!("export type {name} = {};", ty(plan, planned)));
        }
    }
    writer.finish()
}

/// Whether the alias or untagged union at `id` reaches itself through
/// aliases and unions alone, each written by its bare name.
fn names_itself(plan: &Plan, id: usize) -> bool {
    let mut seen = vec![false; plan.items.len()];
    let mut next = Vec::new();
    bare_names(plan, id, &mut next);
    while let Some(at) = next.pop() {
        if at == id {
            return true;
        }
        match seen.get_mut(at) {
            Some(visited) if !*visited => *visited = true,
            _ => continue,
        }
        bare_names(plan, at, &mut next);
    }
    false
}

/// Adds to `into` the items the alias or untagged union at `id` names
/// bare, as an option of a union written in place: none for any other
/// item, which an interface or a union of interfaces holds.
fn bare_names(plan: &Plan, id: usize, into: &mut Vec<usize>) {
    let options = match plan.item(id).map(|item| &item.body) {
        Some(Body::Alias(ty)) => std::slice::from_ref(ty),
        Some(Body::Untagged(options)) => options.as_slice(),
        _ => return,
    };
    for option in options {
        let mut planned = option;
        while let Planned::Nullable(inner) = planned {
            planned = inner;
        }
        if let Planned::Item(named) = planned {
            into.push(*named);
        }
    }
}

/// Writes the interface `name` of `fields`, its tag and the tag's value
/// first where it is a variant's.
fn interface(
    writer: &mut Writer,
    plan: &Plan,
    name: &str,
    tag: Option<(&String, &String)>,
    fields: &Fields,
) {
    let typed = matches!(fields.rest, Remaining::Typed { .. });
    if tag.is_none() && fields.fields.is_empty() && !typed {
        writer.line(&format!("export interface {name} {{}}"));
        return;
    }
    writer.open(&format!("export interface {name} {{"));
    if let Some((tag, value)) = tag {
        writer.line(&format!("{}: {};", key(tag), literal(value)));
    }
    let mut values: Vec<String> = Vec::new();
    for field in &fields.fields {
        if let Some(doc) = &field.doc {
            writer.doc(doc);
        }
        let written = ty(plan, &field.ty);
        let mark = if field.required { "" } else { "?" };
        writer.line(&format!("{}{mark}: {written};", key(&field.json)));
        values.push(written);
        if !field.required {
            values.push("undefined".to_owned());
        }
    }
    if let Remaining::Typed { ty: rest, .. } = &fields.rest {
        // Every member is one of the index's, the fields among them, so
        // the index's type is each of theirs.
        let mut all = vec![ty(plan, rest)];
        if let Some((_, value)) = tag {
            all.push(literal(value));
        }
        all.extend(values);
        let mut index: Vec<String> = Vec::with_capacity(all.len());
        for one in all {
            if !index.contains(&one) {
                index.push(one);
            }
        }
        let written = if index.iter().any(|one| one == "unknown") {
            "unknown".to_owned()
        } else {
            index.join(" | ")
        };
        writer.line(&format!("[key: string]: {written};"));
    }
    writer.close("}");
}

/// `planned` as a TypeScript type.
fn ty(plan: &Plan, planned: &Planned) -> String {
    match planned {
        Planned::Any => "unknown".to_owned(),
        Planned::Null => "null".to_owned(),
        Planned::Boolean => "boolean".to_owned(),
        Planned::Integer | Planned::Number => "number".to_owned(),
        Planned::String => "string".to_owned(),
        Planned::Constants(values) => {
            let values: Vec<String> = values.iter().map(constant).collect();
            values.join(" | ")
        }
        Planned::List(item) => {
            let item = ty(plan, item);
            if item.contains(" | ") {
                format!("({item})[]")
            } else {
                format!("{item}[]")
            }
        }
        Planned::Tuple(items) => {
            let items: Vec<String> = items.iter().map(|item| ty(plan, item)).collect();
            format!("[{}]", items.join(", "))
        }
        Planned::Map(value) => format!("{{ [key: string]: {} }}", ty(plan, value)),
        Planned::Nullable(inner) => format!("{} | null", ty(plan, inner)),
        Planned::Item(id) => plan.name(*id).to_owned(),
    }
}

/// `value` as a TypeScript literal type.
fn constant(value: &Constant) -> String {
    match value {
        Constant::Null => "null".to_owned(),
        Constant::Bool(true) => "true".to_owned(),
        Constant::Bool(false) => "false".to_owned(),
        Constant::Number(written) => written.clone(),
        Constant::String(text) => literal(text),
    }
}

/// A property's name: as it is where it is an identifier, and otherwise as
/// a string literal.
fn key(name: &str) -> String {
    let mut characters = name.chars();
    let identifier = characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_' || first == '$')
        && characters.all(|next| next.is_ascii_alphanumeric() || next == '_' || next == '$');
    if identifier {
        name.to_owned()
    } else {
        literal(name)
    }
}

/// `text` as a TypeScript string literal, in double quotes as Prettier
/// writes one.
fn literal(text: &str) -> String {
    Language::TypeScript.literal(text, Style::default())
}
