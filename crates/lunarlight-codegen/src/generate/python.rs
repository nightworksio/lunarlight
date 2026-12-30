//! The types of a plan in Python: dataclasses, and `type` statements.
//!
//! A module for each type and `__init__.py`, which re-exports every one.
//! Every annotation is read late (`from __future__ import annotations`),
//! and so is the value of a `type` statement, so a module imports the
//! types it names only for a checker (`typing.TYPE_CHECKING`), and two
//! types that name each other import nothing of each other when they run.
//! A reader that resolves the annotations at run time, as one reading a
//! field's `"json"` name with its type does, hands the package's names
//! over as the local ones: `typing.get_type_hints(Pet,
//! localns=vars(package))`, where `package` is the module of
//! `__init__.py`, which imports every type.
//!
//! What the generator writes for itself is imported under a name that
//! starts with `_`, which no type or field made from words is, and no
//! field is named as a built-in type the annotations name, which it would
//! hide in its class.

use lunarlight_schema::Constant;

use super::plan::{Body, Fields, Item, Plan, Planned, Remaining, whole};
use super::{File, HEADER};
use crate::language::Language;
use crate::literal::Style;
use crate::writer::Writer;

/// The module of the value of a field that is left out.
const UNSET: [&str; 12] = [
    "import enum as _enum",
    "import typing as _typing",
    "",
    "",
    "class _Unset(_enum.Enum):",
    "    \"\"\"The value of a field that is left out, which no JSON value is.\"\"\"",
    "",
    "    UNSET = _enum.auto()",
    "",
    "",
    "_UNSET: _typing.Final = _Unset.UNSET",
    "\"\"\"A field that is left out.\"\"\"",
];

/// The files of `plan`: a module for each type, `__init__.py`, and
/// `_unset.py` where a field may be left out.
pub(super) fn files(plan: &Plan) -> Vec<File> {
    let mut files = Vec::with_capacity(plan.items.len().saturating_add(2));
    let mut unset = false;
    for (id, item) in plan.items.iter().enumerate() {
        let (text, wanted) = written(id, item);
        unset |= wanted;
        files.push(File::new(format!("{}.py", item.stem), text));
    }
    if unset {
        let mut writer = Writer::new(Language::Python);
        writer.comment(HEADER);
        writer.blank();
        for line in UNSET {
            writer.line(line);
        }
        files.push(File::new("_unset.py".to_owned(), writer.finish()));
    }
    files.push(File::new("__init__.py".to_owned(), init(plan, unset)));
    files
}

/// `__init__.py`: every type, re-exported, and the value of a field that is
/// left out, where there is one.
fn init(plan: &Plan, unset: bool) -> String {
    let mut writer = Writer::new(Language::Python);
    writer.comment(HEADER);
    let mut items: Vec<&Item> = plan.items.iter().collect();
    items.sort_by(|one, other| one.stem.cmp(&other.stem));
    // A plan holds a type at least, the document's own or a named one.
    writer.blank();
    if unset {
        writer.line("from ._unset import _UNSET as _UNSET");
        writer.line("from ._unset import _Unset as _Unset");
    }
    for item in items {
        writer.line(&format!(
            "from .{} import {} as {}",
            item.stem, item.name, item.name
        ));
    }
    writer.finish()
}

/// The module of the item at `id`, and whether it names `_UNSET`.
fn written(id: usize, item: &Item) -> (String, bool) {
    let mut body = Writer::new(Language::Python);
    let name = &item.name;
    let mut unset = false;
    let mut dataclass = false;
    match &item.body {
        Body::Struct(fields) => {
            dataclass = true;
            unset = class(&mut body, item, None, fields);
        }
        Body::Variant {
            member,
            tag,
            value,
            fields,
            ..
        } => {
            dataclass = true;
            unset = class(&mut body, item, Some((member, tag, value)), fields);
        }
        Body::Tagged {
            variants, other, ..
        } => {
            let options: Vec<&str> = variants
                .iter()
                .map(|choice| &choice.item)
                .chain(other)
                .map(|item| item.name.as_str())
                .collect();
            body.line(&format!("type {name} = {}", options.join(" | ")));
            documented(&mut body, item);
        }
        Body::Untagged(options) => {
            let options: Vec<String> = options.iter().map(ty).collect();
            body.line(&format!("type {name} = {}", options.join(" | ")));
            documented(&mut body, item);
        }
        Body::Words(words) => {
            let values: Vec<String> = words.iter().map(|word| literal(&word.value)).collect();
            let other = if item.open { " | str" } else { "" };
            body.line(&format!(
                "type {name} = _typing.Literal[{}]{other}",
                values.join(", ")
            ));
            documented(&mut body, item);
        }
        Body::Alias(planned) => {
            body.line(&format!("type {name} = {}", ty(planned)));
            documented(&mut body, item);
        }
        Body::Unrecognised { tag, known, .. } => {
            dataclass = true;
            body.line("@_dataclasses.dataclass(kw_only=True)");
            body.open(&format!("class {name}:"));
            documented(&mut body, item);
            body.blank();
            body.line(&unrecognised(tag.as_deref(), known));
            body.dedent();
        }
    }
    let body = body.finish();
    let mut named = Vec::new();
    item.body.refers(&mut named);
    named.retain(|other| other.id != id);
    named.sort_by(|one, other| one.stem.cmp(&other.stem));
    named.dedup_by_key(|other| other.id);
    let typing = !named.is_empty() || body.contains("_typing.");
    let mut writer = Writer::new(Language::Python);
    writer.comment(HEADER);
    writer.blank();
    writer.line("from __future__ import annotations");
    if dataclass || typing {
        writer.blank();
    }
    if dataclass {
        writer.line("import dataclasses as _dataclasses");
    }
    if typing {
        writer.line("import typing as _typing");
    }
    if unset {
        writer.blank();
        writer.line("from ._unset import _UNSET, _Unset");
    }
    if !named.is_empty() {
        writer.blank();
        writer.open("if _typing.TYPE_CHECKING:");
        for other in named {
            writer.line(&format!("from .{} import {}", other.stem, other.name));
        }
        writer.dedent();
    }
    writer.blank();
    writer.blank();
    let mut text = writer.finish();
    text.push_str(&body);
    (text, unset)
}

/// Writes the doc of `item` after the statement that defines it.
fn documented(writer: &mut Writer, item: &Item) {
    if let Some(doc) = &item.doc {
        writer.doc(doc);
    }
}

/// Writes the dataclass of `item`, of `fields`, its tag's field, name and
/// value first where it is a variant's, and answers whether a field may be
/// left out.
fn class(
    writer: &mut Writer,
    item: &Item,
    tag: Option<(&String, &String, &String)>,
    fields: &Fields,
) -> bool {
    writer.line("@_dataclasses.dataclass(kw_only=True)");
    writer.open(&format!("class {}:", item.name));
    let typed = matches!(fields.rest, Remaining::Typed { .. });
    let members = tag.is_some() || !fields.fields.is_empty() || typed;
    match &item.doc {
        Some(doc) if members => {
            writer.doc(doc);
            writer.blank();
        }
        Some(doc) => {
            writer.doc(doc);
        }
        None if members => {}
        None => {
            writer.line("pass");
        }
    }
    if let Some((member, json, value)) = tag {
        let value = literal(value);
        let kind = format!("_typing.Literal[{value}]");
        let default = if member == json {
            value
        } else {
            format!(
                "_dataclasses.field(default={value}, metadata={})",
                metadata(json)
            )
        };
        writer.line(&format!("{member}: {kind} = {default}"));
    }
    let mut unset = false;
    for field in &fields.fields {
        let written = ty(&field.ty);
        let renamed = field.json != field.name;
        let line = match (field.required, renamed) {
            (true, false) => format!("{}: {written}", field.name),
            (true, true) => format!(
                "{}: {written} = _dataclasses.field(metadata={})",
                field.name,
                metadata(&field.json)
            ),
            (false, false) => format!("{}: {written} | _Unset = _UNSET", field.name),
            (false, true) => format!(
                "{}: {written} | _Unset = _dataclasses.field(default=_UNSET, metadata={})",
                field.name,
                metadata(&field.json)
            ),
        };
        unset |= !field.required;
        writer.line(&line);
        if let Some(doc) = &field.doc {
            writer.doc(doc);
        }
    }
    if let Remaining::Typed { name, ty: rest } = &fields.rest {
        writer.line(&format!(
            "{name}: dict[str, {}] = _dataclasses.field(default_factory=dict, metadata={{\"rest\": True}})",
            ty(rest)
        ));
    }
    writer.dedent();
    unset
}

/// The field of a value whose `tag`, or whose own key where there is none,
/// is none of `known`.
fn unrecognised(tag: Option<&str>, known: &[String]) -> String {
    let known: Vec<String> = known.iter().map(|value| literal(value)).collect();
    let known = known.join(", ");
    let (other, tag) = tag.map_or((" | str", String::new()), |tag| {
        ("", format!(", \"tag\": {}", literal(tag)))
    });
    format!(
        "value: dict[str, _typing.Any]{other} = \
         _dataclasses.field(metadata={{\"known\": [{known}]{tag}}})"
    )
}

/// The metadata of a field whose JSON name is `json`.
fn metadata(json: &str) -> String {
    format!("{{\"json\": {}}}", literal(json))
}

/// `planned` as a Python annotation.
fn ty(planned: &Planned) -> String {
    match planned {
        Planned::Any => "_typing.Any".to_owned(),
        Planned::Null => "None".to_owned(),
        Planned::Boolean => "bool".to_owned(),
        Planned::Integer(_) => "int".to_owned(),
        Planned::Number => "float".to_owned(),
        Planned::String => "str".to_owned(),
        Planned::Constants(values) => constants(values),
        Planned::List(item) => format!("list[{}]", ty(item)),
        Planned::Tuple(items) => {
            let items: Vec<String> = items.iter().map(ty).collect();
            format!("tuple[{}]", items.join(", "))
        }
        Planned::Map(value) => format!("dict[str, {}]", ty(value)),
        Planned::Nullable(inner) => format!("{} | None", ty(inner)),
        Planned::Item(item) => item.name.clone(),
    }
}

/// A closed set of `values`: the strings, booleans and whole numbers in a
/// `Literal`, which takes no other number, then `float` where another is
/// among them, and `None` where `null` is.
fn constants(values: &[Constant]) -> String {
    let mut literals = Vec::new();
    let mut float = false;
    let mut none = false;
    let mut any = false;
    for value in values {
        match value {
            Constant::Null => none = true,
            Constant::Bool(true) => literals.push("True".to_owned()),
            Constant::Bool(false) => literals.push("False".to_owned()),
            Constant::Number(written) if whole(written) => literals.push(written.clone()),
            Constant::Number(_) => float = true,
            Constant::String(text) => literals.push(literal(text)),
            // A constant of a kind this generator does not know is any
            // value.
            _ => any = true,
        }
    }
    let mut parts = Vec::with_capacity(3);
    if !literals.is_empty() {
        parts.push(format!("_typing.Literal[{}]", literals.join(", ")));
    }
    if float {
        parts.push("float".to_owned());
    }
    if any {
        parts.push("_typing.Any".to_owned());
    }
    if none {
        parts.push("None".to_owned());
    }
    parts.join(" | ")
}

/// `text` as a Python string literal, in double quotes as Black writes one.
fn literal(text: &str) -> String {
    Language::Python.literal(text, Style::default())
}
