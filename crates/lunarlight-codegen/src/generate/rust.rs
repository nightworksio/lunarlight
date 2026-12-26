//! The types of a plan in Rust, with serde.
//!
//! A module for each type, which `mod.rs` declares and re-exports, so that
//! each refers to another as `super::Name`. It re-exports each through
//! `self::`, since a module named as a crate, `uuid` for a type `Uuid`
//! or `serde` for one named `Serde`, is ambiguous beside that crate
//! otherwise. Every other path is written whole, from the root of its
//! crate, so that no type of the model, a `String`, an `Option` or a `Vec`,
//! hides the one meant.
//!
//! A struct holds another by value, so a struct that holds itself, or one
//! that holds it, has no size: each such field is boxed, and every other
//! is not. A type alias that names itself is no alias at all, so it is
//! written as a struct of one field that serde reads and writes as that
//! field.
//!
//! A description is written as plain text, so that rustdoc runs no example
//! in it as a test of the crate the types are in, and links nothing in it.
//! Where its Markdown is kept instead, it is handed over with no block of
//! code in it.
//!
//! Each file is written as rustfmt writes it, so that `cargo fmt --check`
//! passes over the crate the types are in: a line a name makes too wide is
//! broken where rustfmt breaks it.

use super::layout::put;
use super::open::keys;
use super::plan::{Body, Choice, Fields, Item, Members, Plan, Planned, Reference, Remaining, Word};
use super::rust_layout::{Attributed, Layout, Type, derive, version};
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

/// What an open closed set of strings derives: a string it was not generated
/// with is no `Copy`.
const DERIVE_OPEN_WORDS: [&str; 7] = [
    "::std::fmt::Debug",
    "::std::clone::Clone",
    "::std::cmp::PartialEq",
    "::std::cmp::Eq",
    "::std::hash::Hash",
    "::serde::Serialize",
    "::serde::Deserialize",
];

/// What an open union derives, whose `Deserialize` is written out: one serde
/// derives tries a variant of any value after the others, and so says of a
/// known tag's value that nothing takes it, rather than what is wrong.
const DERIVE_OPEN: [&str; 4] = [
    "::std::fmt::Debug",
    "::std::clone::Clone",
    "::std::cmp::PartialEq",
    "::serde::Serialize",
];

/// The doc of the variant of an open type that holds any other value.
const UNRECOGNISED_DOC: &str = "A value this type was not generated with, as it came.";

/// What the functions an open union is read with are said to do, and their
/// lines, each beside its name. A function shares no namespace with a type's
/// module, and no type is named in lower case, so none is hidden by one.
const OPEN_FUNCTIONS: [(&str, &str, &[&str]); 4] = [
    (
        "tag_of",
        "The string `value` holds under `tag`, which says which variant it is.",
        &[
            "fn tag_of<'a, E>(",
            "    value: &'a ::serde_json::Value,",
            "    tag: &'static str,",
            ") -> ::std::result::Result<&'a str, E>",
            "where",
            "    E: ::serde::de::Error,",
            "{",
            "    match value.get(tag) {",
            "        ::std::option::Option::Some(::serde_json::Value::String(found)) => {",
            "            ::std::result::Result::Ok(found)",
            "        }",
            "        ::std::option::Option::Some(_) => {",
            "            ::std::result::Result::Err(E::custom(::std::format_args!(\"`{tag}` is not a string\")))",
            "        }",
            "        ::std::option::Option::None => ::std::result::Result::Err(E::missing_field(tag)),",
            "    }",
            "}",
        ],
    ),
    (
        "without_tag",
        "`value` without the member `tag`, as a variant's fields are written.",
        &[
            "fn without_tag(mut value: ::serde_json::Value, tag: &str) -> ::serde_json::Value {",
            "    if let ::std::option::Option::Some(members) = value.as_object_mut() {",
            "        members.remove(tag);",
            "    }",
            "    value",
            "}",
        ],
    ),
    (
        "key_of",
        "What says which variant `value` is: itself where it is a string, or the
name of its one member.",
        &[
            "fn key_of<E>(value: &::serde_json::Value) -> ::std::result::Result<&str, E>",
            "where",
            "    E: ::serde::de::Error,",
            "{",
            "    let key = match value {",
            "        ::serde_json::Value::String(key) => ::std::option::Option::Some(key),",
            "        ::serde_json::Value::Object(members) if members.len() == 1 => members.keys().next(),",
            "        _ => ::std::option::Option::None,",
            "    };",
            "    key.map(::std::string::String::as_str)",
            "        .ok_or_else(|| E::custom(\"neither a string nor an object of one member\"))",
            "}",
        ],
    ),
    (
        "read_as",
        "`value`, read as what its tag or its key says it is.",
        &[
            "fn read_as<T, E>(value: ::serde_json::Value) -> ::std::result::Result<T, E>",
            "where",
            "    T: ::serde::de::DeserializeOwned,",
            "    E: ::serde::de::Error,",
            "{",
            "    ::serde_json::from_value(value).map_err(E::custom)",
            "}",
        ],
    ),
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
        // A plan holds a type at least, the document's own or a named one.
        writer.blank();
        for item in &items {
            writer.line(&format!("mod {};", module(&item.stem)));
        }
        writer.blank();
        // rustfmt puts a `use` where its path's number says, and a `mod`
        // where its name's bytes do.
        let mut used = items.clone();
        used.sort_by(|one, other| version(&one.stem, &other.stem));
        for item in &used {
            writer.line(&format!(
                "pub use self::{}::{};",
                module(&item.stem),
                item.name
            ));
        }
        if some {
            function(&mut writer, SOME_DOC, &SOME_FUNCTION);
        }
        let mut wanted: Vec<&str> = Vec::new();
        for item in items.iter().filter(|item| item.open) {
            match item.body {
                Body::Tagged { .. } => wanted.extend(["tag_of", "without_tag", "read_as"]),
                Body::Untagged(_) => wanted.extend(["key_of", "read_as"]),
                _ => {}
            }
        }
        for (name, doc, lines) in OPEN_FUNCTIONS {
            if wanted.contains(&name) {
                function(&mut writer, doc, lines);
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
        // A name the schema gives keeps a `_` it is written with, which Rust
        // takes in a type's name and warns of.
        if item.name.trim_matches('_').contains('_') {
            writer.line("#[allow(non_camel_case_types)]");
        }
        let mut some = false;
        match &item.body {
            Body::Struct(fields) | Body::Variant { fields, .. } => {
                some = self.fields(&mut writer, id, item, fields);
            }
            Body::Tagged { tag, variants, .. } => {
                self.tagged(&mut writer, id, item, tag, variants);
            }
            Body::Untagged(options) => self.untagged(&mut writer, id, item, options),
            Body::Words(words) => worded(&mut writer, item, words),
            Body::Alias(ty) if self.names_itself(id) => {
                put(&mut writer, derive(&DERIVE));
                writer.line("#[serde(transparent)]");
                let held = self.ty(ty, Some(id));
                put(&mut writer, TOP.wrapped(&item.name, &held));
            }
            Body::Alias(ty) => {
                let lead = format!("pub type {} =", item.name);
                put(
                    &mut writer,
                    TOP.assigned(&lead, &self.ty(ty, Some(id)), ";"),
                );
            }
            // An enum has a variant for it, so no plan for Rust holds one, and
            // one that did would be the value that variant holds.
            Body::Unrecognised { .. } => {
                writer.line(&format!("pub type {} = ::serde_json::Value;", item.name));
            }
        }
        (writer.finish(), some)
    }

    /// Writes the enum of `item`, the one at `id`, of `variants`, which serde
    /// tells apart by the member `tag`.
    fn tagged(&self, writer: &mut Writer, id: usize, item: &Item, tag: &str, variants: &[Choice]) {
        derive_open(writer, item.open, &DERIVE, &DERIVE_OPEN);
        let said = format!("tag = {}", literal(tag));
        put(writer, TOP.attribute(&said, Attributed::Item));
        writer.open(&format!("pub enum {} {{", item.name));
        for choice in variants {
            let doc = self
                .plan
                .item(choice.item.id)
                .and_then(|item| item.doc.as_ref());
            if let Some(doc) = doc {
                writer.doc(doc);
            }
            let held = self.reference(&choice.item, Some(id));
            renamed(writer, &choice.value, Attributed::Item);
            put(writer, MEMBER.variant(&choice.name, &held));
        }
        if item.open {
            let other = unrecognised(variants.iter().map(|choice| choice.name.as_str()));
            writer.doc(UNRECOGNISED_DOC);
            writer.line("#[serde(untagged)]");
            put(writer, MEMBER.variant(&other, &value()));
            writer.close("}");
            let tag = literal(tag);
            let read: Vec<(String, String)> = variants
                .iter()
                .map(|choice| (literal(&choice.value), choice.name.clone()))
                .collect();
            reading(
                writer,
                &item.name,
                &format!("tag_of::<D::Error>(&value, {tag})"),
                &format!("super::without_tag(value, {tag})"),
                &read,
                &other,
            );
        } else {
            writer.close("}");
        }
    }

    /// Writes the enum of `item`, the one at `id`, of `options`, which serde
    /// tries in order, or tells apart by their keys where it is open.
    fn untagged(&self, writer: &mut Writer, id: usize, item: &Item, options: &[Planned]) {
        derive_open(writer, item.open, &DERIVE, &DERIVE_OPEN);
        writer.line("#[serde(untagged)]");
        writer.open(&format!("pub enum {} {{", item.name));
        let mut names = Members::new(Language::Rust, Place::Type, &[]);
        let mut variants = Vec::with_capacity(options.len());
        for option in options {
            let words = variant(option);
            let taken = names.take_cased(&words, "value", Casing::Pascal);
            let name = taken.name;
            if matches!(option, Planned::Null) {
                writer.line(&format!("{name},"));
            } else {
                put(writer, MEMBER.variant(&name, &self.ty(option, Some(id))));
            }
            variants.push(name);
        }
        if item.open {
            let other = unrecognised(variants.iter().map(String::as_str));
            writer.doc(UNRECOGNISED_DOC);
            put(writer, MEMBER.variant(&other, &value()));
            writer.close("}");
            let keys = keys(&self.plan.items, options).unwrap_or_default();
            let read: Vec<(String, String)> = keys
                .iter()
                .map(|keys| {
                    let keys: Vec<String> = keys.iter().map(|key| literal(key)).collect();
                    keys.join(" | ")
                })
                .zip(variants)
                .collect();
            reading(
                writer,
                &item.name,
                "key_of::<D::Error>(&value)",
                "value",
                &read,
                &other,
            );
        } else {
            writer.close("}");
        }
    }

    /// Writes the struct of `item`, the one at `id`, of `fields`, and answers
    /// whether a field is read with `_some`.
    fn fields(&self, writer: &mut Writer, id: usize, item: &Item, fields: &Fields) -> bool {
        let name = &item.name;
        put(writer, derive(&DERIVE));
        if !item.open && matches!(fields.rest, Remaining::Closed) {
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
                renamed(writer, &field.json, Attributed::Field);
            }
            let ty = match (&field.ty, field.required) {
                (Planned::Nullable(inner), true) => {
                    writer.line(PRESENT);
                    Type::option(self.ty(inner, Some(id)))
                }
                (Planned::Nullable(inner), false) => {
                    some = true;
                    writer.line(OPTIONAL);
                    writer.line(SOME);
                    Type::option(Type::option(self.ty(inner, Some(id))))
                }
                (ty, true) => self.ty(ty, Some(id)),
                (ty, false) => {
                    writer.line(OPTIONAL);
                    Type::option(self.ty(ty, Some(id)))
                }
            };
            let lead = format!("pub {}:", field.name);
            put(writer, MEMBER.assigned(&lead, &ty, ","));
        }
        if let Remaining::Typed { name, ty } = &fields.rest {
            writer.line("#[serde(flatten)]");
            let lead = format!("pub {name}:");
            put(writer, MEMBER.assigned(&lead, &map(self.ty(ty, None)), ","));
        }
        writer.close("}");
        some
    }

    /// `planned` as a Rust type, in the item at `owner` where it is held by
    /// value there, and in a list or a map where it is not.
    fn ty(&self, planned: &Planned, owner: Option<usize>) -> Type {
        match planned {
            Planned::Any | Planned::Constants(_) => value(),
            Planned::Null => named("()"),
            Planned::Boolean => named("bool"),
            Planned::Integer(width) => named(width.rust()),
            Planned::Number => named("f64"),
            Planned::String => string(),
            Planned::List(item) => Type::Generic("::std::vec::Vec", vec![self.ty(item, None)]),
            // A schema's tuple holds an element at least, which its
            // `prefixItems` says.
            Planned::Tuple(items) => {
                Type::Tuple(items.iter().map(|item| self.ty(item, owner)).collect())
            }
            Planned::Map(value) => map(self.ty(value, None)),
            Planned::Nullable(inner) => Type::option(self.ty(inner, owner)),
            Planned::Item(item) => self.reference(item, owner),
        }
    }

    /// The type of `item`, boxed where the item at `owner` holds it by
    /// value and it holds that item.
    fn reference(&self, item: &Reference, owner: Option<usize>) -> Type {
        let name = Type::Name(format!("super::{}", item.name));
        match owner {
            Some(owner) if self.reaches(item.id, owner) => {
                Type::Generic("::std::boxed::Box", vec![name])
            }
            _ => name,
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
        self.aliased(id, &mut next);
        while let Some(at) = next.pop() {
            if at == id {
                return true;
            }
            match seen.get_mut(at) {
                Some(visited) if !*visited => *visited = true,
                _ => continue,
            }
            self.aliased(at, &mut next);
        }
        false
    }

    /// Adds to `into` the items the item at `id` names, where it is an
    /// alias: none where it is anything else.
    fn aliased(&self, id: usize, into: &mut Vec<usize>) {
        if let Some(Item {
            body: Body::Alias(ty),
            ..
        }) = self.plan.item(id)
        {
            let mut named = Vec::new();
            ty.names(&mut named);
            into.extend(named.into_iter().map(|item| item.id));
        }
    }
}

/// The words a variant of an untagged union that holds `planned` is
/// named by.
fn variant(planned: &Planned) -> String {
    match planned {
        Planned::Any | Planned::Constants(_) => "value".to_owned(),
        Planned::Null => "null".to_owned(),
        Planned::Boolean => "boolean".to_owned(),
        Planned::Integer(_) => "integer".to_owned(),
        Planned::Number => "number".to_owned(),
        Planned::String => "string".to_owned(),
        Planned::List(_) => "list".to_owned(),
        Planned::Tuple(_) => "tuple".to_owned(),
        Planned::Map(_) => "map".to_owned(),
        Planned::Nullable(inner) => variant(inner),
        Planned::Item(item) => item.name.clone(),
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
        Body::Tagged { variants, .. } => into.extend(variants.iter().map(|choice| choice.item.id)),
        Body::Untagged(options) => {
            for option in options {
                by_value(option, into);
            }
        }
        Body::Alias(ty) => by_value(ty, into),
        Body::Words(_) | Body::Unrecognised { .. } => {}
    }
}

/// Adds the items `planned` holds by value to `into`: not those of a list
/// or a map, which hold theirs behind a pointer.
fn by_value(planned: &Planned, into: &mut Vec<usize>) {
    match planned {
        Planned::Item(item) => into.push(item.id),
        Planned::Nullable(inner) => by_value(inner, into),
        Planned::Tuple(items) => {
            for item in items {
                by_value(item, into);
            }
        }
        _ => {}
    }
}

/// What is written at no depth: a type, and what is said of it.
const TOP: Layout = Layout::at(0);

/// What is written a level deep: a field, a variant, and what is said of
/// either.
const MEMBER: Layout = Layout::at(1);

/// Writes that what follows, of `kind`, is `json` in the JSON.
fn renamed(writer: &mut Writer, json: &str, kind: Attributed) {
    let said = format!("rename = {}", literal(json));
    put(writer, MEMBER.attribute(&said, kind));
}

/// The type of `name`, which has no argument.
fn named(name: &str) -> Type {
    Type::Name(name.to_owned())
}

/// The type of any value.
fn value() -> Type {
    named("::serde_json::Value")
}

/// The type of a string.
fn string() -> Type {
    named("::std::string::String")
}

/// The type of a map of `value` by its key.
fn map(value: Type) -> Type {
    Type::Generic("::std::collections::BTreeMap", vec![string(), value])
}

/// Writes the enum of `item`, of `words`.
fn worded(writer: &mut Writer, item: &Item, words: &[Word]) {
    derive_open(writer, item.open, &DERIVE_WORDS, &DERIVE_OPEN_WORDS);
    writer.open(&format!("pub enum {} {{", item.name));
    for word in words {
        renamed(writer, &word.value, Attributed::Item);
        writer.line(&format!("{},", word.name));
    }
    if item.open {
        let other = unrecognised(words.iter().map(|word| word.name.as_str()));
        writer.doc(UNRECOGNISED_DOC);
        writer.line("#[serde(untagged)]");
        put(writer, MEMBER.variant(&other, &string()));
    }
    writer.close("}");
}

/// Writes a `derive` of `closed`, or, where the enum is `open`, of `opened`,
/// and that a match on it is to expect a variant it has not got: the next
/// client may name what this one does not recognise.
fn derive_open(writer: &mut Writer, open: bool, closed: &[&str], opened: &[&str]) {
    if open {
        put(writer, derive(opened));
        writer.line("#[non_exhaustive]");
    } else {
        put(writer, derive(closed));
    }
}

/// The name of the variant of any other value, free among `names`.
fn unrecognised<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let mut taken = Members::new(Language::Rust, Place::Type, &[]);
    for name in names {
        taken.take_cased(name, "value", Casing::Pascal);
    }
    taken
        .take_cased("unrecognised", "value", Casing::Pascal)
        .name
}

/// Writes how the enum `name` is read: `asked`, a function of `mod.rs`,
/// says which variant the value is, each of `variants` a pattern of what it
/// says and the variant's name, `held` is the value as a variant holds it,
/// and `other` is the variant of what none of them is.
///
/// A pattern and a variant's name are as long as a schema makes them, and
/// rustfmt breaks an arm of the two in more ways than its width says. So
/// the `impl` is marked as one rustfmt leaves as it is written.
fn reading(
    writer: &mut Writer,
    name: &str,
    asked: &str,
    held: &str,
    variants: &[(String, String)],
    other: &str,
) {
    writer.blank();
    writer.line("#[rustfmt::skip]");
    writer.open(&format!(
        "impl<'de> ::serde::Deserialize<'de> for {name} {{"
    ));
    writer.line("fn deserialize<D>(deserializer: D) -> ::std::result::Result<Self, D::Error>");
    writer.line("where");
    writer.line("    D: ::serde::Deserializer<'de>,");
    writer.open("{");
    writer.line(
        "let value = <::serde_json::Value as ::serde::Deserialize>::deserialize(deserializer)?;",
    );
    writer.open(&format!("match super::{asked}? {{"));
    for (pattern, variant) in variants {
        writer.line(&format!(
            "{pattern} => super::read_as({held}).map(Self::{variant}),"
        ));
    }
    writer.line(&format!(
        "_ => ::std::result::Result::Ok(Self::{other}(value)),"
    ));
    writer.close("}");
    writer.close("}");
    writer.close("}");
}

/// Writes a function of `mod.rs`, after a blank line, with its doc.
fn function(writer: &mut Writer, doc: &str, lines: &[&str]) {
    writer.blank();
    writer.doc(doc);
    for line in lines {
        writer.line(line);
    }
}

/// `text` as a Rust string literal.
fn literal(text: &str) -> String {
    Language::Rust.literal(text, Style::default())
}

/// The name a module whose file is `stem` is declared by: the stem, raw
/// where it is a keyword.
fn module(stem: &str) -> String {
    Language::Rust
        .unreserved(stem, Place::Variable)
        .into_owned()
}
