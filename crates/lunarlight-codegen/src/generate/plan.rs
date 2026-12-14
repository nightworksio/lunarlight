//! A model's types, each named for one language, before any is written.
//!
//! Every type that is written gets a name of its own here, which the files
//! of each language then refer to it by: every named type of the model,
//! under its name; the type of the document, under the root's name, where
//! the model gives it none; and every type written in place, under a name
//! made from where it is. A struct a field holds in place is named by its
//! type and the field (`Pet` and `owner` make `PetOwner`), an item of a
//! list by `Item`, a value of a map by `Value`, an element of a tuple by
//! `Item` and its place from one, an option of a union by `Option` and
//! its place from one, and a variant of a tagged union by its tag's value
//! (`ShapeCircle`). A closed set of strings is a type of its own too, and
//! so is each variant of a tagged union, as a struct of its fields.
//!
//! A name is unique among the types, in any case, and so is the file each
//! is written to: one that is taken takes the first number from 2 that
//! makes it free, so the names of the model's own types, taken first,
//! never yield to a name the generator makes. Each language keeps the
//! names of its own files, `mod.rs` in Rust and `index.ts` in TypeScript,
//! from the types; every other name the generator uses for itself starts
//! with `_` before a letter, which no name made from words does. A field is
//! named the same way among its struct's, and in Python it is kept clear of
//! the built-in types the generator writes, which a field of the same name
//! would hide in its class.

use std::collections::BTreeMap;

use lunarlight_schema::{Constant, Model, Rest, Shape, Struct, Type};

use crate::casing::Casing;
use crate::language::Language;
use crate::reserved::Place;

/// The built-in names a Python dataclass the generator writes refers to,
/// which a field of the same name would hide from the fields after it.
const PYTHON_BUILT_INS: [&str; 7] = ["bool", "dict", "float", "int", "list", "str", "tuple"];

/// Every type to write, each by its place.
pub(super) struct Plan {
    pub(super) items: Vec<Item>,
}

/// A type to write: its name, the stem of the file it is written to, its
/// doc and what it is.
pub(super) struct Item {
    pub(super) name: String,
    pub(super) stem: String,
    pub(super) doc: Option<String>,
    pub(super) body: Body,
}

/// What a type to write is.
pub(super) enum Body {
    /// Fields by name.
    Struct(Fields),
    /// A variant of the tagged union `union`: the fields beside its tag,
    /// the tag's name as the JSON writes it and as a field is named, and
    /// the tag's value.
    Variant {
        union: usize,
        tag: String,
        member: String,
        value: String,
        fields: Fields,
    },
    /// One of several variants, by the value under `tag`.
    Tagged { tag: String, variants: Vec<Choice> },
    /// One of several types.
    Untagged(Vec<Planned>),
    /// One of several strings.
    Words(Vec<Word>),
    /// Another type under this name.
    Alias(Planned),
}

/// A variant of a tagged union: its tag's value, its name, and the type of
/// its fields.
pub(super) struct Choice {
    pub(super) value: String,
    pub(super) name: String,
    pub(super) item: usize,
}

/// A string of a closed set, and the name it is written by.
pub(super) struct Word {
    pub(super) value: String,
    pub(super) name: String,
}

/// The fields of a struct, and what other members it may have.
pub(super) struct Fields {
    pub(super) fields: Vec<Member>,
    pub(super) rest: Remaining,
}

/// A field: its name as the JSON writes it and as the language names it,
/// its type, whether it is always there, and its doc.
pub(super) struct Member {
    pub(super) json: String,
    pub(super) name: String,
    pub(super) ty: Planned,
    pub(super) required: bool,
    pub(super) doc: Option<String>,
}

/// What members a struct may have beside its fields.
pub(super) enum Remaining {
    /// None.
    Closed,
    /// Any, which the struct does not keep.
    Open,
    /// Any, each of `ty`, kept in a field of the generator's named `name`.
    Typed { name: String, ty: Planned },
}

/// A type, with every type that is written by its name a reference to it.
pub(super) enum Planned {
    Any,
    Null,
    Boolean,
    Integer,
    Number,
    String,
    /// One of these values, which no type of its own holds.
    Constants(Vec<Constant>),
    List(Box<Planned>),
    Tuple(Vec<Planned>),
    Map(Box<Planned>),
    Nullable(Box<Planned>),
    /// The type written by the item at this place.
    Item(usize),
}

impl Body {
    /// Adds every item it refers to by name to `into`.
    pub(super) fn refers(&self, into: &mut Vec<usize>) {
        match self {
            Self::Struct(fields) | Self::Variant { fields, .. } => {
                for field in &fields.fields {
                    field.ty.names(into);
                }
                if let Remaining::Typed { ty, .. } = &fields.rest {
                    ty.names(into);
                }
            }
            Self::Tagged { variants, .. } => into.extend(variants.iter().map(|choice| choice.item)),
            Self::Untagged(options) => {
                for option in options {
                    option.names(into);
                }
            }
            Self::Alias(ty) => ty.names(into),
            Self::Words(_) => {}
        }
    }
}

impl Planned {
    /// Adds every item it names to `into`.
    pub(super) fn names(&self, into: &mut Vec<usize>) {
        match self {
            Self::Item(id) => into.push(*id),
            Self::Nullable(inner) | Self::List(inner) | Self::Map(inner) => inner.names(into),
            Self::Tuple(items) => {
                for item in items {
                    item.names(into);
                }
            }
            Self::Any
            | Self::Null
            | Self::Boolean
            | Self::Integer
            | Self::Number
            | Self::String
            | Self::Constants(_) => {}
        }
    }
}

impl Plan {
    /// The types of `model` to write in `language`, the document's type
    /// named `root` where the model names it nothing.
    pub(super) fn new(model: &Model, language: Language, root: &str) -> Self {
        let mut planner = Planner {
            language,
            items: Vec::new(),
            bodies: Vec::new(),
            names: Vec::new(),
            stems: reserved_stems(language)
                .iter()
                .map(|stem| (*stem).to_owned())
                .collect(),
            named: BTreeMap::new(),
        };
        for definition in model.definitions() {
            let id = planner.take(&definition.name, definition.doc.clone());
            planner.named.insert(definition.name.clone(), id);
        }
        // A document of `$defs` alone says nothing of its own value, and is
        // its named types.
        let entry = match model.entry() {
            Type::Named(_) => None,
            Type::Any if !model.definitions().is_empty() => None,
            other => Some((planner.take(root, None), other)),
        };
        for (at, definition) in model.definitions().iter().enumerate() {
            let body = planner.shape(&definition.shape, at);
            planner.set(at, body);
        }
        if let Some((id, entry)) = entry {
            let body = match entry {
                Type::Inline(shape) => planner.shape(shape, id),
                other => planner.shape(&Shape::Alias(other.clone()), id),
            };
            planner.set(id, body);
        }
        let items = planner
            .items
            .into_iter()
            .zip(planner.bodies)
            .map(|((name, stem, doc), body)| Item {
                name,
                stem,
                doc,
                body: body.unwrap_or(Body::Alias(Planned::Any)),
            })
            .collect();
        Self { items }
    }

    /// The item at `id`.
    pub(super) fn item(&self, id: usize) -> Option<&Item> {
        self.items.get(id)
    }

    /// The name of the item at `id`, or nothing where there is none.
    pub(super) fn name(&self, id: usize) -> &str {
        self.item(id).map_or("", |item| item.name.as_str())
    }

    /// The stem of the file of the item at `id`.
    pub(super) fn stem(&self, id: usize) -> &str {
        self.item(id).map_or("", |item| item.stem.as_str())
    }
}

/// The stems of the files each language writes for itself, which no type's
/// file may have.
const fn reserved_stems(language: Language) -> &'static [&'static str] {
    match language {
        Language::Rust => &["mod"],
        Language::TypeScript => &["index"],
        Language::Php | Language::Python => &[],
    }
}

/// What makes a plan: the items so far, each name and stem taken, and the
/// item of each of the model's names.
struct Planner {
    language: Language,
    /// The name, stem and doc of each item.
    items: Vec<(String, String, Option<String>)>,
    /// What each item is, once it is read.
    bodies: Vec<Option<Body>>,
    /// Every name taken, in lower case.
    names: Vec<String>,
    /// Every stem taken, in lower case.
    stems: Vec<String>,
    /// The item of each of the model's names.
    named: BTreeMap<String, usize>,
}

impl Planner {
    /// The name of the item at `id`.
    fn name_of(&self, id: usize) -> String {
        self.items
            .get(id)
            .map_or_else(String::new, |(name, _, _)| name.clone())
    }

    /// Sets what the item at `id` is.
    fn set(&mut self, id: usize, body: Body) {
        if let Some(slot) = self.bodies.get_mut(id) {
            *slot = Some(body);
        }
    }

    /// A new item named after `text`, with `doc`, and its place.
    fn take(&mut self, text: &str, doc: Option<String>) -> usize {
        let (name, stem) = self.free(text);
        self.names.push(name.to_ascii_lowercase());
        self.stems.push(stem.to_ascii_lowercase());
        let id = self.items.len();
        self.items.push((name, stem, doc));
        self.bodies.push(None);
        id
    }

    /// The name of a type `text` gives, and the stem of its file, each
    /// free: as it is, or with the first number from 2 that frees both. A
    /// text with no letter, or one whose first word starts with a digit, is
    /// named as a type, so that no name starts with the `_` a digit is
    /// given: that name would be its file's stem too, and a Rust module or
    /// a Python field of the same name would hide it.
    fn free(&self, text: &str) -> (String, String) {
        let first = text.bytes().find(u8::is_ascii_alphanumeric);
        let lettered = if first.is_some_and(|byte| byte.is_ascii_alphabetic()) {
            text.to_owned()
        } else {
            format!("type {text}")
        };
        let named = |text: &str| {
            let name = self
                .language
                .identifier(text, Casing::Pascal, Place::Type)
                .unwrap_or_default();
            let stem = stem(self.language, &name);
            (name, stem)
        };
        let taken = |(name, stem): &(String, String)| {
            self.names.contains(&name.to_ascii_lowercase())
                || self.stems.contains(&stem.to_ascii_lowercase())
        };
        let first = named(&lettered);
        if !taken(&first) {
            return first;
        }
        let mut number: usize = 2;
        loop {
            let next = named(&format!("{lettered} {number}"));
            if !taken(&next) {
                return next;
            }
            number = number.saturating_add(1);
        }
    }

    /// What `shape`, the type of the item at `id`, is.
    fn shape(&mut self, shape: &Shape, id: usize) -> Body {
        let name = self.name_of(id);
        match shape {
            Shape::Struct(fields) => Body::Struct(self.fields(fields, &name, None).0),
            Shape::Tagged(tagged) => {
                let mut names = Members::new(self.language, &[]);
                let mut variants = Vec::with_capacity(tagged.variants.len());
                for variant in &tagged.variants {
                    let item = self.take(&format!("{name} {}", variant.value), variant.doc.clone());
                    let base = self.name_of(item);
                    let (fields, member) = self.fields(&variant.fields, &base, Some(&tagged.tag));
                    self.set(
                        item,
                        Body::Variant {
                            union: id,
                            tag: tagged.tag.clone(),
                            member: member.unwrap_or_default(),
                            value: variant.value.clone(),
                            fields,
                        },
                    );
                    let value = &variant.value;
                    let called = names.take_cased(value, "variant", Casing::Pascal, Place::Type);
                    variants.push(Choice {
                        value: value.clone(),
                        name: called,
                        item,
                    });
                }
                Body::Tagged {
                    tag: tagged.tag.clone(),
                    variants,
                }
            }
            Shape::Untagged(options) => {
                let mut planned = Vec::with_capacity(options.len());
                for (at, option) in options.iter().enumerate() {
                    let base = format!("{name} option {}", at.saturating_add(1));
                    planned.push(self.planned(option, &base));
                }
                Body::Untagged(planned)
            }
            Shape::Alias(Type::Enum(values)) if strings(values).is_some() => {
                Body::Words(self.words(strings(values).unwrap_or_default()))
            }
            Shape::Alias(ty) => Body::Alias(self.planned(ty, &name)),
        }
    }

    /// The fields of `fields`, the types in place in them named after
    /// `base`; where they are a variant's, the field its tag is is named
    /// first, and its name is given too. Rust's enum holds the tag, and
    /// names it all the same, so that a field is named alike in every
    /// language.
    fn fields(
        &mut self,
        fields: &Struct,
        base: &str,
        tag: Option<&str>,
    ) -> (Fields, Option<String>) {
        let reserved: &[&str] = if self.language == Language::Python {
            &PYTHON_BUILT_INS
        } else {
            &[]
        };
        let mut members = Members::new(self.language, reserved);
        let member = tag.map(|tag| members.take(tag, "tag", Place::Member));
        let mut written = Vec::with_capacity(fields.fields.len());
        for field in &fields.fields {
            let name = members.take(&field.name, "field", Place::Member);
            let ty = self.planned(&field.ty, &format!("{base} {}", field.name));
            written.push(Member {
                json: field.name.clone(),
                name,
                ty,
                required: field.required,
                doc: field.doc.clone(),
            });
        }
        let rest = match &fields.rest {
            Rest::Closed => Remaining::Closed,
            Rest::Open => Remaining::Open,
            Rest::Typed(ty) => Remaining::Typed {
                name: members.take("rest", "rest", Place::Member),
                ty: self.planned(ty, &format!("{base} value")),
            },
        };
        (
            Fields {
                fields: written,
                rest,
            },
            member,
        )
    }

    /// The words of a closed set of `values`, each once, each named.
    fn words(&self, values: Vec<String>) -> Vec<Word> {
        let place = if self.language == Language::Php {
            Place::Member
        } else {
            Place::Type
        };
        let mut names = Members::new(self.language, &[]);
        let mut words: Vec<Word> = Vec::with_capacity(values.len());
        for value in values {
            if words.iter().any(|word| word.value == value) {
                continue;
            }
            let name = names.take_cased(&value, "value", Casing::Pascal, place);
            words.push(Word { value, name });
        }
        words
    }

    /// `ty`, each type written in place in it an item named after `base`
    /// and where it is.
    fn planned(&mut self, ty: &Type, base: &str) -> Planned {
        match ty {
            Type::Any => Planned::Any,
            Type::Null => Planned::Null,
            Type::Boolean => Planned::Boolean,
            // A format is a check of a value, and the type is the same.
            Type::Integer(_) => Planned::Integer,
            Type::Number(_) => Planned::Number,
            Type::String(_) => Planned::String,
            Type::Enum(values) => self.constants(values, base),
            Type::List(item) => {
                let item = self.planned(item, &format!("{base} item"));
                Planned::List(Box::new(item))
            }
            Type::Tuple(items) => Planned::Tuple(
                items
                    .iter()
                    .enumerate()
                    .map(|(at, item)| {
                        self.planned(item, &format!("{base} item {}", at.saturating_add(1)))
                    })
                    .collect(),
            ),
            Type::Map(value) => {
                let value = self.planned(value, &format!("{base} value"));
                Planned::Map(Box::new(value))
            }
            Type::Nullable(inner) => Planned::Nullable(Box::new(self.planned(inner, base))),
            Type::Named(name) => self
                .named
                .get(name)
                .map_or(Planned::Any, |id| Planned::Item(*id)),
            Type::Inline(shape) => {
                let id = self.take(base, None);
                let body = self.shape(shape, id);
                self.set(id, body);
                Planned::Item(id)
            }
        }
    }

    /// A closed set of `values`: a type of its own where they are strings,
    /// that type or null where `null` is among them too, and otherwise the
    /// values themselves.
    fn constants(&mut self, values: &[Constant], base: &str) -> Planned {
        if let Some(texts) = strings(values) {
            return self.word_item(texts, base);
        }
        let nulls = values
            .iter()
            .filter(|value| matches!(value, Constant::Null))
            .count();
        let present: Vec<Constant> = values
            .iter()
            .filter(|value| !matches!(value, Constant::Null))
            .cloned()
            .collect();
        if nulls > 0
            && let Some(texts) = strings(&present)
        {
            return Planned::Nullable(Box::new(self.word_item(texts, base)));
        }
        Planned::Constants(values.to_vec())
    }

    /// An item of the strings `texts`, named after `base`.
    fn word_item(&mut self, texts: Vec<String>, base: &str) -> Planned {
        let id = self.take(base, None);
        let words = self.words(texts);
        self.set(id, Body::Words(words));
        Planned::Item(id)
    }
}

/// The strings of `values`, where there is at least one and they are all
/// strings.
fn strings(values: &[Constant]) -> Option<Vec<String>> {
    if values.is_empty() {
        return None;
    }
    values
        .iter()
        .map(|value| match value {
            Constant::String(text) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// Whether a number is written as a whole one: digits alone, after a sign
/// or none, which each language reads as an integer rather than a float.
pub(super) fn whole(written: &str) -> bool {
    let digits = written.strip_prefix('-').unwrap_or(written);
    !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
}

/// The stem of the file the type `name` is written to in `language`: the
/// module in Rust and Python, the file in TypeScript, the class in PHP.
fn stem(language: Language, name: &str) -> String {
    match language {
        Language::Rust => {
            let module = language
                .identifier(name, Casing::Snake, Place::Variable)
                .unwrap_or_default();
            module
                .strip_prefix("r#")
                .map_or_else(|| module.clone(), str::to_owned)
        }
        Language::TypeScript => Casing::Kebab.of(name),
        Language::Python => language
            .identifier(name, Casing::Snake, Place::Variable)
            .unwrap_or_default(),
        Language::Php => name.to_owned(),
    }
}

/// The names of the members of one struct, or the variants of one enum, as
/// they are taken.
pub(super) struct Members {
    language: Language,
    taken: Vec<String>,
}

impl Members {
    /// Members of `language`, none of which may be one of `reserved`.
    pub(super) fn new(language: Language, reserved: &[&str]) -> Self {
        Self {
            language,
            taken: reserved.iter().map(|name| (*name).to_owned()).collect(),
        }
    }

    /// The name of a field `text` names, in the casing the language names
    /// a field in: the JSON's own in TypeScript, which any text can be.
    pub(super) fn take(&mut self, text: &str, fallback: &str, place: Place) -> String {
        match self.language {
            Language::TypeScript => text.to_owned(),
            Language::Rust | Language::Python => {
                self.take_cased(text, fallback, Casing::Snake, place)
            }
            Language::Php => self.take_cased(text, fallback, Casing::Camel, Place::Variable),
        }
    }

    /// The name `text` gives in `casing` in `place`, or `fallback` gives
    /// where it holds no word, free among those taken: as it is, or with
    /// the first number from 2 that frees it.
    pub(super) fn take_cased(
        &mut self,
        text: &str,
        fallback: &str,
        casing: Casing,
        place: Place,
    ) -> String {
        let named = |text: &str| self.language.identifier(text, casing, place);
        let (base, first) = match named(text) {
            Some(name) => (text.to_owned(), name),
            None => (fallback.to_owned(), named(fallback).unwrap_or_default()),
        };
        let mut name = first;
        let mut number: usize = 2;
        while self.taken.contains(&name) {
            name = named(&format!("{base} {number}")).unwrap_or_default();
            number = number.saturating_add(1);
        }
        self.taken.push(name.clone());
        name
    }
}
