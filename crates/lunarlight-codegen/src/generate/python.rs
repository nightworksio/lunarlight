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
//! Or, as shapes, a `TypedDict` for each object, by the names the JSON has.
//!
//! What the generator writes for itself is imported under a name that
//! starts with `_`, which no type or field made from words is, and no
//! field is named as a built-in type the annotations name, which it would
//! hide in its class.

use lunarlight_schema::Constant;

use super::plan::{Body, Fields, Item, Member, PYTHON_BUILT_INS, Plan, Planned, Remaining, whole};
use super::preset::{Given, given};
use super::secret::reaches;
use super::{File, HEADER};
use crate::language::Language;
use crate::literal::Style;
use crate::reserved::Place;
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
/// `_unset.py` where a field may be left out. As `shapes`, each object is
/// the type of the dict `json.loads` makes of it.
pub(super) fn files(plan: &Plan, shapes: bool) -> Vec<File> {
    let mut files = Vec::with_capacity(plan.items.len().saturating_add(2));
    let mut unset = false;
    for (id, item) in plan.items.iter().enumerate() {
        let (text, wanted) = written(plan, id, item, shapes);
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
fn written(plan: &Plan, id: usize, item: &Item, shapes: bool) -> (String, bool) {
    let mut body = Writer::new(Language::Python);
    let name = &item.name;
    let mut unset = false;
    let mut dataclass = false;
    match &item.body {
        Body::Struct(fields) if shapes => typed_dict(&mut body, item, None, fields),
        Body::Variant {
            tag, value, fields, ..
        } if shapes => typed_dict(&mut body, item, Some((tag, value)), fields),
        Body::Unrecognised { tag, .. } if shapes => {
            let text = if tag.is_none() { " | str" } else { "" };
            body.line(&format!("type {name} = dict[str, _typing.Any]{text}"));
            documented(&mut body, item);
        }
        Body::Struct(fields) => {
            dataclass = true;
            unset = class(&mut body, plan, item, None, fields);
        }
        Body::Variant {
            member,
            tag,
            value,
            fields,
            ..
        } => {
            dataclass = true;
            unset = class(&mut body, plan, item, Some((member, tag, value)), fields);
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
            body.line(&unrecognised(tag.as_deref(), known, item.secret));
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
    plan: &Plan,
    item: &Item,
    tag: Option<(&String, &String, &String)>,
    fields: &Fields,
) -> bool {
    writer.line("@_dataclasses.dataclass(kw_only=True)");
    writer.open(&format!("class {}:", item.name));
    let typed = matches!(fields.rest, Remaining::Typed { .. });
    let members = tag.is_some() || !fields.fields.is_empty() || typed;
    head(writer, item, members);
    if let Some((member, json, value)) = tag {
        let value = literal(value);
        let kind = format!("_typing.Literal[{value}]");
        // It is hidden as the rest of its class is.
        let options = options(item.secret, json, member);
        let default = if options.is_empty() {
            value
        } else {
            format!(
                "_dataclasses.field(default={value}, {})",
                options.join(", ")
            )
        };
        writer.line(&format!("{member}: {kind} = {default}"));
    }
    let mut unset = false;
    for field in &fields.fields {
        let given = given(plan, field);
        unset |= !field.required && given.is_none();
        // Nothing holds a value to its type, so what a class would leave out
        // of itself may be there as it is.
        let secret = item.secret || reaches(plan, &field.ty);
        writer.line(&line(field, given, secret));
        if let Some(doc) = &field.doc {
            writer.doc(doc);
        }
    }
    if let Remaining::Typed { name, ty: rest } = &fields.rest {
        let secret = item.secret || reaches(plan, rest);
        let hidden = if secret { ", repr=False" } else { "" };
        writer.line(&format!(
            "{name}: dict[str, {}] = _dataclasses.field(default_factory=dict{hidden}, metadata={{\"rest\": True}})",
            ty(rest)
        ));
    }
    writer.dedent();
    unset
}

/// Writes the head of the class of `item`, which has `members` or none: its
/// doc, set apart from the members, or `pass` where it has neither, as a
/// class's body is never empty.
fn head(writer: &mut Writer, item: &Item, members: bool) {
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
}

/// What the field `name` of a dataclass is said to be beside its default:
/// no part of what its class prints, where it is `secret`, and its name in
/// the `json`, where the language names it otherwise.
fn options(secret: bool, json: &str, name: &str) -> Vec<String> {
    let mut options = Vec::with_capacity(3);
    if secret {
        options.push("repr=False".to_owned());
    }
    if json != name {
        options.push(format!("metadata={}", metadata(json)));
    }
    options
}

/// The member of `field`, a `secret` or not: one that may be left out
/// defaults to what its schema says, which is `given`, or to `_UNSET`, which
/// tells it apart from a `None` that is written.
fn line(field: &Member, given: Option<Given<'_>>, secret: bool) -> String {
    let unset = !field.required && given.is_none();
    let left = if unset { " | _Unset" } else { "" };
    let lead = format!("{}: {}{left}", field.name, ty(&field.ty));
    let mut options = options(secret, &field.json, &field.name);
    let value = match given {
        None if field.required => None,
        None => Some("_UNSET".to_owned()),
        // A class shares one default among the values made of it, so each
        // list and each dict is made anew.
        Some(Given::List) => {
            options.insert(0, "default_factory=list".to_owned());
            None
        }
        Some(Given::Map) => {
            options.insert(0, "default_factory=dict".to_owned());
            None
        }
        Some(Given::Null) => Some("None".to_owned()),
        Some(Given::Boolean(true)) => Some("True".to_owned()),
        Some(Given::Boolean(false)) => Some("False".to_owned()),
        Some(Given::Integer(value)) => Some(value.to_string()),
        Some(Given::Number(written)) => Some(written.to_owned()),
        Some(Given::String(text)) => Some(literal(text)),
        Some(Given::Word { word, .. }) => Some(literal(&word.value)),
    };
    match value {
        Some(value) if options.is_empty() => return format!("{lead} = {value}"),
        Some(value) => options.insert(0, format!("default={value}")),
        None => {}
    }
    if options.is_empty() {
        lead
    } else {
        format!("{lead} = _dataclasses.field({})", options.join(", "))
    }
}

/// Writes the type of the dict `json.loads` makes of `fields`, its tag and
/// that one's value first where it is a variant's: a class of `TypedDict`,
/// or, where a class can hold no member of a name, the call that makes one,
/// whose types are texts, as it runs before what they name is there. A
/// member the schema allows and does not name is no part of it.
fn typed_dict(writer: &mut Writer, item: &Item, tag: Option<(&String, &String)>, fields: &Fields) {
    let mut members: Vec<(&str, String, Option<&String>)> = Vec::new();
    if let Some((tag, value)) = tag {
        members.push((
            tag.as_str(),
            format!("_typing.Literal[{}]", literal(value)),
            None,
        ));
    }
    for field in &fields.fields {
        let mut written = ty(&field.ty);
        if !field.required {
            written = format!("_typing.NotRequired[{written}]");
        }
        members.push((field.json.as_str(), written, field.doc.as_ref()));
    }
    let mut named = Vec::new();
    item.body.refers(&mut named);
    let hides = |name: &str| {
        PYTHON_BUILT_INS.contains(&name) || named.iter().any(|other| other.name == name)
    };
    if members
        .iter()
        .all(|(name, ..)| !hides(name) && member_name(name))
    {
        writer.open(&format!("class {}(_typing.TypedDict):", item.name));
        head(writer, item, !members.is_empty());
        for (name, written, doc) in members {
            writer.line(&format!("{name}: {written}"));
            if let Some(doc) = doc {
                writer.doc(doc);
            }
        }
        writer.dedent();
        return;
    }
    writer.open(&format!("{} = _typing.TypedDict(", item.name));
    writer.line(&format!("{},", literal(&item.name)));
    writer.open("{");
    for (name, written, doc) in members {
        if let Some(doc) = doc {
            writer.comment(doc);
        }
        writer.line(&format!("{}: {},", literal(name), literal(&written)));
    }
    writer.close("},");
    writer.close(")");
    documented(writer, item);
}

/// Whether a class can hold a member `name`: an identifier no keyword is,
/// and with no two `_` before it, which Python takes for the class's own and
/// writes otherwise.
fn member_name(name: &str) -> bool {
    let letter = |byte: u8| byte.is_ascii_alphabetic() || byte == b'_';
    name.bytes().next().is_some_and(letter)
        && name
            .bytes()
            .all(|byte| letter(byte) || byte.is_ascii_digit())
        && !name.starts_with("__")
        && !Language::Python.is_reserved(name, Place::Member)
}

/// The field of a value whose `tag`, or whose own key where there is none,
/// is none of `known`. It is left out of what its class prints where it is a
/// `secret`.
fn unrecognised(tag: Option<&str>, known: &[String], secret: bool) -> String {
    let hidden = if secret { "repr=False, " } else { "" };
    let known: Vec<String> = known.iter().map(|value| literal(value)).collect();
    let known = known.join(", ");
    let (other, tag) = tag.map_or((" | str", String::new()), |tag| {
        ("", format!(", \"tag\": {}", literal(tag)))
    });
    format!(
        "value: dict[str, _typing.Any]{other} = \
         _dataclasses.field({hidden}metadata={{\"known\": [{known}]{tag}}})"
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
        Planned::Secret(inner) => ty(inner),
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
