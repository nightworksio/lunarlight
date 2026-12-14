//! The types of a plan in Rust, with serde.
//!
//! A module for each type, which `mod.rs` declares and re-exports, so that
//! each refers to another as `super::Name`. Every other path is written
//! whole, from the root of its crate, so that no type of the model, a
//! `String`, an `Option` or a `Vec`, hides the one meant.
//!
//! A struct holds another by value, so a struct that holds itself, or one
//! that holds it, has no size: each such field is boxed, and every other
//! is not. A type alias that names itself is no alias at all, so it is
//! written as a struct of one field that serde reads and writes as that
//! field.

use super::plan::{Body, Fields, Item, Members, Plan, Planned, Remaining};
use super::{File, HEADER};
use crate::casing::Casing;
use crate::language::Language;
use crate::literal::Style;
use crate::reserved::Place;
use crate::writer::Writer;

/// What a struct, a union and an alias written as a struct derive.
const DERIVE: [&str; 5] = [
    "::std::fmt::Debug",
    "::std::clone::Clone",
    "::std::cmp::PartialEq",
    "::serde::Serialize",
    "::serde::Deserialize",
];

/// What a closed set of strings derives.
const DERIVE_WORDS: [&str; 8] = [
    "::std::fmt::Debug",
    "::std::clone::Clone",
    "::std::marker::Copy",
    "::std::cmp::PartialEq",
    "::std::cmp::Eq",
    "::std::hash::Hash",
    "::serde::Serialize",
    "::serde::Deserialize",
];

/// The attribute that leaves out a field that is `None`, and reads one that
/// is not there as `None`.
const OPTIONAL: &str =
    "#[serde(default, skip_serializing_if = \"::std::option::Option::is_none\")]";

/// The attribute that reads a field that may be left out and may be null as
/// `Some(None)` where it is null.
const SOME: &str = "#[serde(deserialize_with = \"super::_some\")]";

/// The attribute that reads a field that may be null, and must be there,
/// through serde's own reading of an `Option`: one read through a function
/// of its own is not taken as `None` where it is left out.
const PRESENT: &str = "#[serde(deserialize_with = \"::serde::Deserialize::deserialize\")]";

/// What `_some` is said to do.
const SOME_DOC: &str = "Reads a field that may be left out and may be null: `None` where it is
left out, as its default says, and `Some(None)` where it is null.";

/// The lines of `_some`, which reads what may be null as an `Option` and
/// gives it as one that is there.
const SOME_FUNCTION: [&str; 7] = [
    "fn _some<'de, D, T>(deserializer: D) -> ::std::result::Result<::std::option::Option<T>, D::Error>",
    "where",
    "    D: ::serde::Deserializer<'de>,",
    "    T: ::serde::Deserialize<'de>,",
    "{",
    "    <T as ::serde::Deserialize<'de>>::deserialize(deserializer).map(::std::option::Option::Some)",
    "}",
];

/// The files of `plan`: a module for each type, and `mod.rs`.
pub(super) fn files(plan: &Plan) -> Vec<File> {
    let writing = Rust { plan };
    let mut files = Vec::with_capacity(plan.items.len().saturating_add(1));
    let mut some = false;
    for (id, item) in plan.items.iter().enumerate() {
        let (text, wanted) = writing.item(id, item);
        some |= wanted;
        files.push(File::new(format!("{}.rs", item.stem), text));
    }
    files.push(File::new("mod.rs".to_owned(), writing.module(some)));
    files
}

/// A plan, written in Rust.
struct Rust<'a> {
    plan: &'a Plan,
}

impl Rust<'_> {
    /// `mod.rs`: each type's module, each type re-exported, and the reader
    /// of a field that may be left out and may be null, where one is.
    fn module(&self, some: bool) -> String {
        let mut writer = Writer::new(Language::Rust);
        writer.comment(HEADER);
        let mut items: Vec<&Item> = self.plan.items.iter().collect();
        items.sort_by(|one, other| one.stem.cmp(&other.stem));
        if !items.is_empty() {
            writer.blank();
        }
        for item in &items {
            writer.line(&format!("mod {};", module(&item.stem)));
        }
        if !items.is_empty() {
            writer.blank();
        }
        for item in &items {
            writer.line(&format!("pub use {}::{};", module(&item.stem), item.name));
        }
        if some {
            writer.blank();
            writer.doc(SOME_DOC);
            for line in SOME_FUNCTION {
                writer.line(line);
            }
        }
        writer.finish()
    }

    /// The module of the item at `id`, and whether it reads a field with
    /// `_some`.
    fn item(&self, id: usize, item: &Item) -> (String, bool) {
        let mut writer = Writer::new(Language::Rust);
        writer.comment(HEADER);
        writer.blank();
        if let Some(doc) = &item.doc {
            writer.doc(doc);
        }
        let mut some = false;
        match &item.body {
            Body::Struct(fields) | Body::Variant { fields, .. } => {
                some = self.fields(&mut writer, id, &item.name, fields);
            }
            Body::Tagged { tag, variants } => {
                derive(&mut writer, &DERIVE);
                writer.line(&format!("#[serde(tag = {})]", literal(tag)));
                writer.open(&format!("pub enum {} {{", item.name));
                for choice in variants {
                    let doc = self.plan.item(choice.item).and_then(|item| item.doc.as_ref());
                    if let Some(doc) = doc {
                        writer.doc(doc);
                    }
                    let held = self.reference(choice.item, Some(id));
                    writer.line(&format!("#[serde(rename = {})]", literal(&choice.value)));
                    writer.line(&format!("{}({held}),", choice.name));
                }
                writer.close("}");
            }
            Body::Untagged(options) => {
                derive(&mut writer, &DERIVE);
                writer.line("#[serde(untagged)]");
                writer.open(&format!("pub enum {} {{", item.name));
                let mut names = Members::new(Language::Rust, &[]);
                for option in options {
                    let words = self.variant(option);
                    let name = names.take_cased(&words, "value", Casing::Pascal, Place::Type);
                    if matches!(option, Planned::Null) {
                        writer.line(&format!("{name},"));
                    } else {
                        writer.line(&format!("{name}({}),", self.ty(option, Some(id))));
                    }
                }
                writer.close("}");
            }
            Body::Words(words) => {
                derive(&mut writer, &DERIVE_WORDS);
                writer.open(&format!("pub enum {} {{", item.name));
                for word in words {
                    writer.line(&format!("#[serde(rename = {})]", literal(&word.value)));
                    writer.line(&format!("{},", word.name));
                }
                writer.close("}");
            }
            Body::Alias(ty) if self.names_itself(id) => {
                derive(&mut writer, &DERIVE);
                writer.line("#[serde(transparent)]");
                let held = self.ty(ty, Some(id));
                writer.line(&format!("pub struct {}(pub {held});", item.name));
            }
            Body::Alias(ty) => {
                writer.line(&format!("pub type {} = {};", item.name, self.ty(ty, Some(id))));
            }
        }
        (writer.finish(), some)
    }

    /// Writes the struct `name`, the item at `id`, of `fields`, and answers
    /// whether a field is read with `_some`.
    fn fields(&self, writer: &mut Writer, id: usize, name: &str, fields: &Fields) -> bool {
        derive(writer, &DERIVE);
        if matches!(fields.rest, Remaining::Closed) {
            writer.line("#[serde(deny_unknown_fields)]");
        }
        if fields.fields.is_empty() && !matches!(fields.rest, Remaining::Typed { .. }) {
            writer.line(&format!("pub struct {name} {{}}"));
            return false;
        }
        let mut some = false;
        writer.open(&format!("pub struct {name} {{"));
        for field in &fields.fields {
            if let Some(doc) = &field.doc {
                writer.doc(doc);
            }
            if field.json != field.name.trim_start_matches("r#") {
                writer.line(&format!("#[serde(rename = {})]", literal(&field.json)));
            }
            let ty = match (&field.ty, field.required) {
                (Planned::Nullable(inner), true) => {
                    writer.line(PRESENT);
                    option(&self.ty(inner, Some(id)))
                }
                (Planned::Nullable(inner), false) => {
                    some = true;
                    writer.line(OPTIONAL);
                    writer.line(SOME);
                    option(&option(&self.ty(inner, Some(id))))
                }
                (ty, true) => self.ty(ty, Some(id)),
                (ty, false) => {
                    writer.line(OPTIONAL);
                    option(&self.ty(ty, Some(id)))
                }
            };
            writer.line(&format!("pub {}: {ty},", field.name));
        }
        if let Remaining::Typed { name, ty } = &fields.rest {
            let value = self.ty(ty, None);
            writer.line("#[serde(flatten)]");
            writer.line(&format!(
                "pub {name}: ::std::collections::BTreeMap<::std::string::String, {value}>,"
            ));
        }
        writer.close("}");
        some
    }

    /// `planned` as a Rust type, in the item at `owner` where it is held by
    /// value there, and in a list or a map where it is not.
    fn ty(&self, planned: &Planned, owner: Option<usize>) -> String {
        match planned {
            Planned::Any | Planned::Constants(_) => "::serde_json::Value".to_owned(),
            Planned::Null => "()".to_owned(),
            Planned::Boolean => "bool".to_owned(),
            Planned::Integer => "i64".to_owned(),
            Planned::Number => "f64".to_owned(),
            Planned::String => "::std::string::String".to_owned(),
            Planned::List(item) => format!("::std::vec::Vec<{}>", self.ty(item, None)),
            Planned::Tuple(items) => {
                let written: Vec<String> = items.iter().map(|item| self.ty(item, owner)).collect();
                match written.as_slice() {
                    [] => "[::serde_json::Value; 0]".to_owned(),
                    [one] => format!("({one},)"),
                    _ => format!("({})", written.join(", ")),
                }
            }
            Planned::Map(value) => format!(
                "::std::collections::BTreeMap<::std::string::String, {}>",
                self.ty(value, None)
            ),
            Planned::Nullable(inner) => option(&self.ty(inner, owner)),
            Planned::Item(id) => self.reference(*id, owner),
        }
    }

    /// The type of the item at `id`, boxed where the item at `owner` holds
    /// it by value and it holds that item.
    fn reference(&self, id: usize, owner: Option<usize>) -> String {
        let name = format!("super::{}", self.plan.name(id));
        match owner {
            Some(owner) if self.reaches(id, owner) => format!("::std::boxed::Box<{name}>"),
            _ => name,
        }
    }

    /// The words a variant of an untagged union that holds `planned` is
    /// named by.
    fn variant(&self, planned: &Planned) -> String {
        match planned {
            Planned::Any | Planned::Constants(_) => "value".to_owned(),
            Planned::Null => "null".to_owned(),
            Planned::Boolean => "boolean".to_owned(),
            Planned::Integer => "integer".to_owned(),
            Planned::Number => "number".to_owned(),
            Planned::String => "string".to_owned(),
            Planned::List(_) => "list".to_owned(),
            Planned::Tuple(_) => "tuple".to_owned(),
            Planned::Map(_) => "map".to_owned(),
            Planned::Nullable(inner) => self.variant(inner),
            Planned::Item(id) => self.plan.name(*id).to_owned(),
        }
    }

    /// Whether the item at `from` holds the item at `to` by value, itself
    /// or through others it so holds.
    fn reaches(&self, from: usize, to: usize) -> bool {
        let mut seen = vec![false; self.plan.items.len()];
        let mut next = vec![from];
        while let Some(at) = next.pop() {
            if at == to {
                return true;
            }
            match seen.get_mut(at) {
                Some(visited) if !*visited => *visited = true,
                _ => continue,
            }
            if let Some(item) = self.plan.item(at) {
                held(&item.body, &mut next);
            }
        }
        false
    }

    /// Whether the alias at `id` names itself through aliases alone, which
    /// Rust cannot write as an alias.
    fn names_itself(&self, id: usize) -> bool {
        let mut seen = vec![false; self.plan.items.len()];
        let mut next = Vec::new();
        if let Some(Item {
            body: Body::Alias(ty),
            ..
        }) = self.plan.item(id)
        {
            ty.names(&mut next);
        }
        while let Some(at) = next.pop() {
            if at == id {
                return true;
            }
            match seen.get_mut(at) {
                Some(visited) if !*visited => *visited = true,
                _ => continue,
            }
            if let Some(Item {
                body: Body::Alias(ty),
                ..
            }) = self.plan.item(at)
            {
                ty.names(&mut next);
            }
        }
        false
    }
}

/// Adds the items `body` holds by value to `into`.
fn held(body: &Body, into: &mut Vec<usize>) {
    match body {
        Body::Struct(fields) | Body::Variant { fields, .. } => {
            for field in &fields.fields {
                by_value(&field.ty, into);
            }
        }
        Body::Tagged { variants, .. } => into.extend(variants.iter().map(|choice| choice.item)),
        Body::Untagged(options) => {
            for option in options {
                by_value(option, into);
            }
        }
        Body::Alias(ty) => by_value(ty, into),
        Body::Words(_) => {}
    }
}

/// Adds the items `planned` holds by value to `into`: not those of a list
/// or a map, which hold theirs behind a pointer.
fn by_value(planned: &Planned, into: &mut Vec<usize>) {
    match planned {
        Planned::Item(id) => into.push(*id),
        Planned::Nullable(inner) => by_value(inner, into),
        Planned::Tuple(items) => {
            for item in items {
                by_value(item, into);
            }
        }
        _ => {}
    }
}

/// Writes a `derive` of `traits`, one to a line, as rustfmt writes a list
/// too long for one.
fn derive(writer: &mut Writer, traits: &[&str]) {
    writer.open("#[derive(");
    for name in traits {
        writer.line(&format!("{name},"));
    }
    writer.close(")]");
}

/// `ty`, or nothing.
fn option(ty: &str) -> String {
    format!("::std::option::Option<{ty}>")
}

/// `text` as a Rust string literal.
fn literal(text: &str) -> String {
    Language::Rust.literal(text, Style::default())
}

/// The name a module whose file is `stem` is declared by: the stem, raw
/// where it is a keyword.
fn module(stem: &str) -> String {
    Language::Rust.unreserved(stem, Place::Variable).into_owned()
}
