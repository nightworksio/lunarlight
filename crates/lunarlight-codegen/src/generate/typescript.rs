//! The types of a plan in TypeScript.
//!
//! A file for each type, which imports the others it names as types only,
//! and `index.ts`, which exports every one. A field keeps the JSON's name,
//! in quotes where it is no identifier, since a TypeScript property may be
//! any text and a client reads the JSON as it is. An alias that reaches
//! itself through aliases and unions alone, with no array, tuple, map or
//! interface between, is one TypeScript refuses to read (TS2456), so it is
//! written as `unknown`, as PHP writes `mixed` where it cannot say one.
//!
//! Each file is written as Prettier writes it with its defaults, so that
//! `prettier --check` passes over it: a line a name makes too wide is
//! broken where Prettier breaks it, or marked as one it leaves.

use lunarlight_schema::Constant;

use super::layout::put;
use super::plan::{Body, Fields, Item, Member, Plan, Planned, Remaining};
use super::preset::{Given, given};
use super::secret::{REDACTED, secretly};
use super::typescript_layout::{IGNORE, Stated, Type, either, number, statement};
use super::{File, HEADER};
use crate::language::Language;
use crate::literal::Style;
use crate::property::property;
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
    if branded(plan) {
        files.push(File::new(format!("{UNRECOGNISED_STEM}.ts"), brand()));
    }
    if plan.secret {
        files.push(File::new(format!("{SECRET_STEM}.ts"), secret()));
    }
    files.push(File::new("index.ts".to_owned(), index(plan)));
    files
}

/// The type of a string a type was not generated with.
const UNRECOGNISED: &str = "_Unrecognised";

/// The stem of its file.
const UNRECOGNISED_STEM: &str = "_unrecognised";

/// Whether a type of `plan` names [`UNRECOGNISED`].
fn branded(plan: &Plan) -> bool {
    plan.items.iter().any(brands)
}

/// Whether `item` names [`UNRECOGNISED`]: a value a union was not generated
/// with that is a secret whole, and has no tag to be told by, names none.
const fn brands(item: &Item) -> bool {
    match &item.body {
        Body::Words(_) => item.open,
        Body::Unrecognised { tag, .. } => tag.is_some() || !item.secret,
        _ => false,
    }
}

/// The file of [`UNRECOGNISED`]: an enum that is declared and never made, as
/// TypeScript takes one to be a string and no literal. A comparison with a
/// string a type names so leaves it out, which it does not for a `string`,
/// whatever that is marked with, and the whole union is then not narrowed.
fn brand() -> String {
    let mut writer = Writer::new(Language::TypeScript);
    writer.comment(HEADER);
    writer.blank();
    writer.doc("A string a type was not generated with, which no string it names is.");
    writer.open(&format!("declare enum {UNRECOGNISED} {{"));
    writer.line(&format!("Value = {},", literal(UNRECOGNISED_STEM)));
    writer.close("}");
    writer.blank();
    writer.line(&format!("export type {{ {UNRECOGNISED} }};"));
    writer.finish()
}

/// The class of a value nothing prints.
const SECRET: &str = "_Secret";

/// What gives the JSON of a value with each secret in it as what it is.
const EXPOSED: &str = "_exposed";

/// The stem of the file of both.
const SECRET_STEM: &str = "_secret";

/// The lines of that file. An interface is gone when its code runs, and a
/// string prints itself, so what nothing prints is an object of a class: its
/// value is private, which no inspection reads, and it is read as a string
/// or as JSON as what stands for it.
const SECRET_LINES: [&str; 36] = [
    "export class _Secret<T> {",
    "  readonly #value: T;",
    "",
    "  constructor(value: T) {",
    "    this.#value = value;",
    "  }",
    "",
    "  /** The value itself, for what it is for and never for a log. */",
    "  expose(): T {",
    "    return this.#value;",
    "  }",
    "",
    "  toString(): string {",
    "    return \"[REDACTED]\";",
    "  }",
    "",
    "  toJSON(): string {",
    "    return \"[REDACTED]\";",
    "  }",
    "}",
    "",
    "/** `value` as its JSON is sent: each secret in it as what it is. It is never for a log. */",
    "export function _exposed(value: unknown): unknown {",
    "  if (value instanceof _Secret) {",
    "    return _exposed(value.expose());",
    "  }",
    "  if (Array.isArray(value)) {",
    "    return value.map((item) => _exposed(item));",
    "  }",
    "  if (typeof value !== \"object\" || value === null) {",
    "    return value;",
    "  }",
    "  return Object.fromEntries(",
    "    Object.entries(value).map(([name, held]) => [name, _exposed(held)]),",
    "  );",
    "}",
];

/// The file of [`SECRET`].
fn secret() -> String {
    let mut writer = Writer::new(Language::TypeScript);
    writer.comment(HEADER);
    writer.blank();
    writer.doc(&format!(
        "A value nothing prints: a log, a string it is written into and JSON have `{REDACTED}` in its\n\
         place. What reads the JSON of a type makes one of each value the type says is one.",
    ));
    for line in SECRET_LINES {
        writer.line(line);
    }
    writer.finish()
}

/// `index.ts`: every type, exported.
fn index(plan: &Plan) -> String {
    let mut writer = Writer::new(Language::TypeScript);
    writer.comment(HEADER);
    let mut items: Vec<&Item> = plan.items.iter().collect();
    items.sort_by(|one, other| one.stem.cmp(&other.stem));
    // A plan holds a type at least, the document's own or a named one.
    writer.blank();
    if branded(plan) {
        writer.line(&format!(
            "export type {{ {UNRECOGNISED} }} from {};",
            literal(&format!("./{UNRECOGNISED_STEM}.js"))
        ));
    }
    if plan.secret {
        let from = literal(&format!("./{SECRET_STEM}.js"));
        writer.line(&format!("export {{ {EXPOSED}, {SECRET} }} from {from};"));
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
    named.retain(|other| other.id != id);
    named.sort_by(|one, other| one.stem.cmp(&other.stem));
    named.dedup_by_key(|other| other.id);
    if brands(item) {
        writer.line(&format!(
            "import type {{ {UNRECOGNISED} }} from {};",
            literal(&format!("./{UNRECOGNISED_STEM}.js"))
        ));
    }
    let unrecognised = item.secret && matches!(item.body, Body::Unrecognised { .. });
    let secret = !circular && (secretly(&item.body) || unrecognised);
    if secret {
        let from = literal(&format!("./{SECRET_STEM}.js"));
        writer.line(&format!("import type {{ {SECRET} }} from {from};"));
    }
    for other in &named {
        let from = literal(&format!("./{}.js", other.stem));
        writer.line(&format!("import type {{ {} }} from {from};", other.name));
    }
    if !named.is_empty() || brands(item) || secret {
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
        Body::Tagged {
            variants, other, ..
        } => {
            let options = variants
                .iter()
                .map(|choice| &choice.item)
                .chain(other)
                .map(|item| Type::atom(&item.name))
                .collect();
            alias(&mut writer, name, &Type::union(options));
        }
        Body::Untagged(options) => {
            alias(
                &mut writer,
                name,
                &Type::union(options.iter().map(ty).collect()),
            );
        }
        Body::Words(words) => {
            let mut values: Vec<Type> = words
                .iter()
                .map(|word| Type::Atom(literal(&word.value)))
                .collect();
            if item.open {
                values.push(Type::atom(UNRECOGNISED));
            }
            alias(&mut writer, name, &Type::union(values));
        }
        Body::Alias(planned) => alias(&mut writer, name, &ty(planned)),
        Body::Unrecognised { tag: Some(tag), .. } => {
            writer.open(&format!("export interface {name} {{"));
            member(&mut writer, tag, "", &Type::atom(UNRECOGNISED));
            // The tag is one of the members, so the type of any is its type
            // too.
            let any = Type::atom("unknown");
            let any = if unrecognised {
                Type::union(vec![secret_of(any), Type::atom(UNRECOGNISED)])
            } else {
                any
            };
            let depth = writer.depth();
            put(
                &mut writer,
                statement("[key: string]:", &any, depth, Stated::Index),
            );
            writer.close("}");
        }
        // No comparison narrows what is a secret whole, so the string is one
        // as it is.
        Body::Unrecognised { tag: None, .. } if unrecognised => {
            let members = Type::Map(Box::new(Type::atom("unknown")));
            let held = Type::union(vec![Type::atom("string"), members]);
            alias(&mut writer, name, &secret_of(held));
        }
        Body::Unrecognised { tag: None, .. } => {
            let held = format!("{UNRECOGNISED} | {{ [key: string]: unknown }}");
            put(&mut writer, either(&format!("export type {name} ="), &held));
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
            into.push(named.id);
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
        member(writer, tag, "", &Type::Atom(literal(value)));
    }
    let mut values: Vec<Type> = Vec::new();
    for field in &fields.fields {
        if let Some(doc) = doc(plan, field) {
            writer.doc(&doc);
        }
        let written = ty(&field.ty);
        let mark = if field.required { "" } else { "?" };
        member(writer, &field.json, mark, &written);
        values.push(written);
        if !field.required {
            values.push(Type::atom("undefined"));
        }
    }
    if let Remaining::Typed { ty: rest, .. } = &fields.rest {
        // Every member is one of the index's, the fields among them, so
        // the index's type is each of theirs.
        let mut all = vec![ty(rest)];
        if let Some((_, value)) = tag {
            all.push(Type::Atom(literal(value)));
        }
        all.extend(values);
        let mut index: Vec<Type> = Vec::with_capacity(all.len());
        for one in all {
            if !index.contains(&one) {
                index.push(one);
            }
        }
        let unknown = Type::atom("unknown");
        let written = if index.contains(&unknown) {
            unknown
        } else {
            Type::union(index)
        };
        let depth = writer.depth();
        put(
            writer,
            statement("[key: string]:", &written, depth, Stated::Index),
        );
    }
    writer.close("}");
}

/// The doc of `field`, with what it is where it is left out, which no
/// interface says.
fn doc(plan: &Plan, field: &Member) -> Option<String> {
    let Some(given) = given(plan, field) else {
        return field.doc.clone();
    };
    let value = match given {
        Given::Null => "null".to_owned(),
        Given::Boolean(value) => value.to_string(),
        Given::Integer(value) => value.to_string(),
        Given::Number(written) => written.to_owned(),
        Given::String(text) => literal(text),
        Given::Word { word, .. } => literal(&word.value),
        Given::List => "[]".to_owned(),
        Given::Map => "{}".to_owned(),
    };
    let tag = format!("@default {value}");
    Some(match &field.doc {
        Some(doc) => format!("{doc}\n\n{tag}"),
        None => tag,
    })
}

/// `planned` as a TypeScript type.
fn ty(planned: &Planned) -> Type {
    match planned {
        Planned::Any => Type::atom("unknown"),
        Planned::Null => Type::atom("null"),
        Planned::Boolean => Type::atom("boolean"),
        Planned::Integer(_) | Planned::Number => Type::atom("number"),
        Planned::String => Type::atom("string"),
        Planned::Constants(values) => Type::union(
            values
                .iter()
                .map(|value| Type::Atom(constant(value)))
                .collect(),
        ),
        Planned::List(item) => Type::List(Box::new(ty(item))),
        Planned::Tuple(items) => Type::Tuple(items.iter().map(ty).collect()),
        Planned::Map(value) => Type::Map(Box::new(ty(value))),
        Planned::Nullable(inner) => Type::union(vec![ty(inner), Type::atom("null")]),
        Planned::Secret(inner) => secret_of(ty(inner)),
        Planned::Item(item) => Type::atom(&item.name),
    }
}

/// `ty` as a secret.
fn secret_of(ty: Type) -> Type {
    Type::Hidden(SECRET, Box::new(ty))
}

/// Writes that the type `name` is `ty`.
fn alias(writer: &mut Writer, name: &str, ty: &Type) {
    let depth = writer.depth();
    let lead = format!("export type {name} =");
    put(writer, statement(&lead, ty, depth, Stated::Alias));
}

/// Writes the member `name` of an interface, of `ty`, with `mark` after
/// its name.
fn member(writer: &mut Writer, name: &str, mark: &str, ty: &Type) {
    let lead = format!("{}{mark}:", key(name));
    // A name written in brackets is one of the few `property` writes so.
    let stated = if lead.starts_with('[') {
        Stated::Computed
    } else {
        Stated::Member
    };
    let mut written = statement(&lead, ty, writer.depth(), stated);
    // Prettier takes the quotes off a name it reads as an identifier, and
    // it reads one in letters beyond ASCII, which are quoted here whatever
    // they are. So such a name is one Prettier is told to leave.
    if !name.is_ascii() && written.first().is_none_or(|first| first != IGNORE) {
        written.insert(0, IGNORE.to_owned());
    }
    put(writer, written);
}

/// `value` as a TypeScript literal type.
fn constant(value: &Constant) -> String {
    match value {
        Constant::Null => "null".to_owned(),
        Constant::Bool(true) => "true".to_owned(),
        Constant::Bool(false) => "false".to_owned(),
        Constant::Number(written) => number(written),
        Constant::String(text) => literal(text),
        // A constant of a kind this generator does not know is any value.
        _ => "unknown".to_owned(),
    }
}

/// A property's name, quoted as Prettier writes one where it is.
fn key(name: &str) -> String {
    property(name, Style::default())
}

/// `text` as a TypeScript string literal, in double quotes as Prettier
/// writes one.
fn literal(text: &str) -> String {
    Language::TypeScript.literal(text, Style::default())
}
