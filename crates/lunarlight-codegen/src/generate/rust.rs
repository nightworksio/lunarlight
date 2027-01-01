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
use super::plan::{
    Body, Choice, Fields, Item, Members, Plan, Planned, Reference, Remaining, Word, whole,
};
use super::preset::{Given, given};
use super::rust_layout::{Attributed, Layout, Type, derive, version};
use super::secret::{holds, reaches};
use super::{File, HEADER};
use crate::Casing;
use crate::language::Language;
use crate::literal::Style;
use crate::reserved::Place;
use crate::writer::Writer;

mod texts;

use texts::{
    DERIVE, DERIVE_OPEN, DERIVE_OPEN_WORDS, DERIVE_SECRET, DERIVE_WORDS, OPEN_FUNCTIONS, OPTIONAL,
    PRESENT, SECRET_DOC, SECRET_LINES, SOME, SOME_DOC, SOME_FUNCTION, UNRECOGNISED_DOC, UNSAID_DOC,
    UNSAID_FUNCTION,
};

/// How the types of Rust are asked to be written.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Styled {
    /// One `Option` for a field that may be left out or null, which are then
    /// not told apart.
    pub(super) single: bool,
    /// The fields of a tagged union's variant in the variant, and not in a
    /// struct of its own.
    pub(super) within: bool,
}

/// The files of `plan`: a module for each type, and `mod.rs`.
pub(super) fn files(plan: &Plan, styled: Styled) -> Vec<File> {
    let writing = Rust { plan, styled };
    let mut files = Vec::with_capacity(plan.items.len().saturating_add(1));
    let mut some = false;
    for (id, item) in writing.written() {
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
    styled: Styled,
}

/// Where a field is written.
#[derive(Clone, Copy)]
struct Within {
    /// The item that holds it by value.
    owner: usize,
    at: Layout,
    /// What is before its name.
    lead: &'static str,
}

/// The functions of a module that say what a field is where it is left out,
/// which serde takes by name: each by its field's name, with a number where
/// another has it.
#[derive(Default)]
struct Defaults {
    written: Vec<(String, Type, String)>,
}

impl Defaults {
    /// The name of the function that gives `value`, of `ty`, for the field
    /// `field`.
    fn add(&mut self, field: &str, ty: Type, value: String) -> String {
        let base = format!("_default_{}", field.trim_start_matches("r#"));
        // Each number makes a name of its own, so of one more than are
        // taken, one is free.
        let name = (2..=self.written.len().saturating_add(1)).fold(base.clone(), |name, number| {
            if self.written.iter().any(|(taken, ..)| *taken == name) {
                format!("{base}_{number}")
            } else {
                name
            }
        });
        self.written.push((name.clone(), ty, value));
        name
    }

    /// Writes each, as rustfmt is to leave it, since a type and a string are
    /// as long as they are.
    fn write(self, writer: &mut Writer) {
        for (name, ty, value) in self.written {
            writer.blank();
            writer.line("#[rustfmt::skip]");
            writer.open(&format!("fn {name}() -> {} {{", ty.flat()));
            writer.line(&value);
            writer.close("}");
        }
    }
}

impl<'a> Rust<'a> {
    /// Each item that has a module, and its place: every one but a variant
    /// whose fields are in its union.
    fn written(&self) -> impl Iterator<Item = (usize, &'a Item)> {
        let plan = self.plan;
        let within = self.styled.within;
        plan.items.iter().enumerate().filter(move |(_, item)| {
            !matches!(&item.body, Body::Variant { union, .. }
                if within && plan.item(union.id).is_none_or(|union| !union.open))
        })
    }

    /// `mod.rs`: each type's module, each type re-exported, and the reader
    /// of a field that may be left out and may be null, where one is.
    fn module(&self, some: bool) -> String {
        let mut writer = Writer::new(Language::Rust);
        writer.comment(HEADER);
        let mut items: Vec<&Item> = self.written().map(|(_, item)| item).collect();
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
        if self.plan.secret {
            writer.blank();
            writer.doc(SECRET_DOC);
            put(&mut writer, derive(&DERIVE_SECRET));
            for line in SECRET_LINES {
                writer.line(line);
            }
            function(&mut writer, UNSAID_DOC, &UNSAID_FUNCTION);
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
            // An open one is read by what its tag says, which reads each
            // variant as a type of its own.
            Body::Tagged { tag, variants, .. } if self.styled.within && !item.open => {
                some = self.variants(&mut writer, id, item, tag, variants);
            }
            Body::Tagged { tag, variants, .. } => {
                self.tagged(&mut writer, id, item, tag, variants);
            }
            Body::Untagged(options) => self.untagged(&mut writer, id, item, options),
            Body::Words(words) => {
                worded(&mut writer, item, words, holds(self.plan, id));
            }
            Body::Alias(ty) if self.bares(ty) => {
                put(&mut writer, derive(&DERIVE_OPEN));
                writer.line("#[serde(transparent)]");
                let held = self.ty(ty, Some(id));
                put(&mut writer, TOP.wrapped(&item.name, &held));
                let read = "::serde::Deserialize::deserialize(deserializer).map(Self)";
                unsaid(&mut writer, &item.name, read);
            }
            Body::Alias(ty) if self.plan.names_itself(id) => {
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
        let guards = !item.open && holds(self.plan, id);
        remote(writer, guards);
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
            renamed(writer, &choice.value, Attributed::Item, MEMBER);
            put(writer, MEMBER.variant(&choice.name, &held));
        }
        if item.open {
            let other = unrecognised(variants.iter().map(|choice| choice.name.as_str()));
            writer.doc(UNRECOGNISED_DOC);
            writer.line("#[serde(untagged)]");
            put(writer, MEMBER.variant(&other, &self.unknown()));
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
                (&other, self.plan.secret),
            );
        } else {
            writer.close("}");
            guarded(writer, item, guards);
        }
    }

    /// Writes the enum of `item`, the one at `id`, of `variants`, each with
    /// its fields in it, and answers whether a field is read with `_some`.
    ///
    /// serde takes an enum to refuse members it does not know whole or not at
    /// all, so one is refused where no variant may have one.
    fn variants(
        &self,
        writer: &mut Writer,
        id: usize,
        item: &Item,
        tag: &str,
        variants: &[Choice],
    ) -> bool {
        put(writer, derive(&DERIVE));
        let guards = holds(self.plan, id);
        remote(writer, guards);
        let said = format!("tag = {}", literal(tag));
        put(writer, TOP.attribute(&said, Attributed::Item));
        let held: Vec<(&Choice, &Item, &Fields)> = variants
            .iter()
            .filter_map(|choice| {
                let item = self.plan.item(choice.item.id)?;
                match &item.body {
                    Body::Variant { fields, .. } => Some((choice, item, fields)),
                    _ => None,
                }
            })
            .collect();
        if held
            .iter()
            .all(|(.., fields)| matches!(fields.rest, Remaining::Closed))
        {
            writer.line("#[serde(deny_unknown_fields)]");
        }
        writer.open(&format!("pub enum {} {{", item.name));
        let mut defaults = Defaults::default();
        let mut some = false;
        let within = Within {
            owner: id,
            at: INNER,
            lead: "",
        };
        for (choice, variant, fields) in held {
            if let Some(doc) = &variant.doc {
                writer.doc(doc);
            }
            renamed(writer, &choice.value, Attributed::Item, MEMBER);
            if fields.fields.is_empty() && !matches!(fields.rest, Remaining::Typed { .. }) {
                writer.line(&format!("{} {{}},", choice.name));
                continue;
            }
            writer.open(&format!("{} {{", choice.name));
            some |= self.members(writer, fields, within, &mut defaults);
            writer.close("},");
        }
        writer.close("}");
        guarded(writer, item, guards);
        defaults.write(writer);
        some
    }

    /// Whether what reads a value of `planned` may say what it does not take,
    /// which is a secret or holds one: a list, a tuple or a map that holds
    /// one. A `_Secret` says nothing of it, nor does a type that holds one,
    /// and an `Option` is read as what it holds.
    fn bares(&self, planned: &Planned) -> bool {
        match planned {
            Planned::List(_) | Planned::Tuple(_) | Planned::Map(_) => reaches(self.plan, planned),
            Planned::Nullable(inner) => self.bares(inner),
            _ => false,
        }
    }

    /// The type of a value an open union was not generated with, which may
    /// hold a secret nothing marks.
    fn unknown(&self) -> Type {
        if self.plan.secret {
            secret(value())
        } else {
            value()
        }
    }

    /// Writes the enum of `item`, the one at `id`, of `options`, which serde
    /// tries in order, or tells apart by their keys where it is open.
    fn untagged(&self, writer: &mut Writer, id: usize, item: &Item, options: &[Planned]) {
        derive_open(writer, item.open, &DERIVE, &DERIVE_OPEN);
        let guards = !item.open && holds(self.plan, id);
        remote(writer, guards);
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
            put(writer, MEMBER.variant(&other, &self.unknown()));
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
                (&other, self.plan.secret),
            );
        } else {
            writer.close("}");
            guarded(writer, item, guards);
        }
    }

    /// Writes the struct of `item`, the one at `id`, of `fields`, and answers
    /// whether a field is read with `_some`.
    fn fields(&self, writer: &mut Writer, id: usize, item: &Item, fields: &Fields) -> bool {
        let name = &item.name;
        put(writer, derive(&DERIVE));
        let guards = holds(self.plan, id);
        remote(writer, guards);
        if !item.open && matches!(fields.rest, Remaining::Closed) {
            writer.line("#[serde(deny_unknown_fields)]");
        }
        if fields.fields.is_empty() && !matches!(fields.rest, Remaining::Typed { .. }) {
            writer.line(&format!("pub struct {name} {{}}"));
            guarded(writer, item, guards);
            return false;
        }
        let mut defaults = Defaults::default();
        let within = Within {
            owner: id,
            at: MEMBER,
            lead: "pub ",
        };
        writer.open(&format!("pub struct {name} {{"));
        let some = self.members(writer, fields, within, &mut defaults);
        writer.close("}");
        guarded(writer, item, guards);
        defaults.write(writer);
        some
    }

    /// Writes each of `fields` where `within` says, what it is where it is
    /// left out among `defaults`, and answers whether one is read with
    /// `_some`.
    fn members(
        &self,
        writer: &mut Writer,
        fields: &Fields,
        within: Within,
        defaults: &mut Defaults,
    ) -> bool {
        let Within { owner, at, lead } = within;
        let mut some = false;
        for field in &fields.fields {
            if let Some(doc) = &field.doc {
                writer.doc(doc);
            }
            if field.json != field.name.trim_start_matches("r#") {
                renamed(writer, &field.json, Attributed::Field, at);
            }
            let ty = if let Some(given) = given(self.plan, field) {
                let ty = self.ty(&field.ty, Some(owner));
                match self.preset(&field.ty, given) {
                    Some(value) => {
                        let name = defaults.add(&field.name, ty.clone(), value);
                        let said = format!("default = \"{name}\"");
                        put(writer, at.attribute(&said, Attributed::Field));
                    }
                    None => {
                        writer.line("#[serde(default)]");
                    }
                }
                ty
            } else {
                match (&field.ty, field.required) {
                    (Planned::Nullable(inner), true) => {
                        writer.line(PRESENT);
                        Type::option(self.ty(inner, Some(owner)))
                    }
                    (Planned::Nullable(inner), false) if self.styled.single => {
                        writer.line(OPTIONAL);
                        Type::option(self.ty(inner, Some(owner)))
                    }
                    (Planned::Nullable(inner), false) => {
                        some = true;
                        writer.line(OPTIONAL);
                        writer.line(SOME);
                        Type::option(Type::option(self.ty(inner, Some(owner))))
                    }
                    (ty, true) => self.ty(ty, Some(owner)),
                    (ty, false) => {
                        writer.line(OPTIONAL);
                        Type::option(self.ty(ty, Some(owner)))
                    }
                }
            };
            put(
                writer,
                at.assigned(&format!("{lead}{}:", field.name), &ty, ","),
            );
        }
        if let Remaining::Typed { name, ty } = &fields.rest {
            writer.line("#[serde(flatten)]");
            let lead = format!("{lead}{name}:");
            put(writer, at.assigned(&lead, &map(self.ty(ty, None)), ","));
        }
        some
    }

    /// What a field of `planned` is where it is left out, as Rust writes it:
    /// in an option for each `null` its type has beside it, and none where it
    /// is that `null`, which is the type's own default.
    fn preset(&self, planned: &Planned, given: Given<'_>) -> Option<String> {
        if let Planned::Nullable(inner) = planned {
            let inner = self.preset(inner, given)?;
            return Some(format!("::std::option::Option::Some({inner})"));
        }
        if let Planned::Item(named) = planned
            && let Some(Body::Alias(inner)) = self.plan.item(named.id).map(|item| &item.body)
        {
            return self.preset(inner, given);
        }
        Some(match given {
            Given::Null => return None,
            Given::Boolean(value) => value.to_string(),
            Given::Integer(value) => value.to_string(),
            Given::Number(written) if whole(written) => format!("{written}.0"),
            Given::Number(written) => written.to_owned(),
            Given::String(text) => format!("::std::string::String::from({})", literal(text)),
            Given::Word { set, word } => format!("super::{set}::{}", word.name),
            Given::List => "::std::vec::Vec::new()".to_owned(),
            Given::Map => "::std::collections::BTreeMap::new()".to_owned(),
        })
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
            Planned::Secret(inner) => secret(self.ty(inner, owner)),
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
        Planned::Nullable(inner) | Planned::Secret(inner) => variant(inner),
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
        Planned::Nullable(inner) | Planned::Secret(inner) => by_value(inner, into),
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

/// What is written two levels deep: a field of a variant.
const INNER: Layout = Layout::at(2);

/// Writes that what follows, of `kind` and `at` its depth, is `json` in the
/// JSON.
fn renamed(writer: &mut Writer, json: &str, kind: Attributed, at: Layout) {
    let said = format!("rename = {}", literal(json));
    put(writer, at.attribute(&said, kind));
}

/// The type of `name`, which has no argument.
fn named(name: &str) -> Type {
    Type::Name(name.to_owned())
}

/// The type of any value.
fn value() -> Type {
    named("::serde_json::Value")
}

/// The type of `ty` as a secret.
fn secret(ty: Type) -> Type {
    Type::Generic("super::_Secret", vec![ty])
}

/// The type of a string.
fn string() -> Type {
    named("::std::string::String")
}

/// The type of a map of `value` by its key.
fn map(value: Type) -> Type {
    Type::Generic("::std::collections::BTreeMap", vec![string(), value])
}

/// Writes that what is next is read and written by functions of its own,
/// where it `guards` a secret it holds: serde derives those, and [`guarded`]
/// writes how it is read, whose error says nothing of it.
fn remote(writer: &mut Writer, guards: bool) {
    if guards {
        writer.line("#[serde(remote = \"Self\")]");
    }
}

/// Writes how `item` is read and written where [`remote`] wrote that it is
/// so.
fn guarded(writer: &mut Writer, item: &Item, guards: bool) {
    if !guards {
        return;
    }
    writer.blank();
    writer.line("#[rustfmt::skip]");
    writer.open(&format!("impl ::serde::Serialize for {} {{", item.name));
    writer.line("fn serialize<S>(&self, serializer: S) -> ::std::result::Result<S::Ok, S::Error>");
    writer.line("where");
    writer.line("    S: ::serde::Serializer,");
    writer.open("{");
    writer.line("Self::serialize(self, serializer)");
    writer.close("}");
    writer.close("}");
    unsaid(writer, &item.name, "Self::deserialize(deserializer)");
}

/// Writes that the type `name` is `read`, and that an error of that says
/// nothing of the value.
fn unsaid(writer: &mut Writer, name: &str, read: &str) {
    writer.blank();
    writer.line("#[rustfmt::skip]");
    writer.open(&format!(
        "impl<'de> ::serde::Deserialize<'de> for {name} {{"
    ));
    writer.line("fn deserialize<D>(deserializer: D) -> ::std::result::Result<Self, D::Error>");
    writer.line("where");
    writer.line("    D: ::serde::Deserializer<'de>,");
    writer.open("{");
    writer.line(&format!("{read}.map_err(super::_unsaid)"));
    writer.close("}");
    writer.close("}");
}

/// Writes the enum of `item`, of `words`, which `guards` a secret or not.
fn worded(writer: &mut Writer, item: &Item, words: &[Word], guards: bool) {
    derive_open(writer, item.open, &DERIVE_WORDS, &DERIVE_OPEN_WORDS);
    remote(writer, guards);
    writer.open(&format!("pub enum {} {{", item.name));
    for word in words {
        renamed(writer, &word.value, Attributed::Item, MEMBER);
        writer.line(&format!("{},", word.name));
    }
    if item.open {
        let other = unrecognised(words.iter().map(|word| word.name.as_str()));
        writer.doc(UNRECOGNISED_DOC);
        writer.line("#[serde(untagged)]");
        put(writer, MEMBER.variant(&other, &string()));
    }
    writer.close("}");
    guarded(writer, item, guards);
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
/// and `other` is the variant of what none of them is, and whether that may
/// hold a secret.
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
    (other, secret): (&str, bool),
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
    let value = if secret {
        "super::_Secret::new(value)"
    } else {
        "value"
    };
    writer.line(&format!(
        "_ => ::std::result::Result::Ok(Self::{other}({value})),"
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
