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

use lunarlight_schema::{Constant, Definition, Model, Rest, Shape, Struct, Type};

use super::width::Width;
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

/// An item another refers to: its place among the plan's items, and the
/// name and stem it is written by, so that a writer names it as it is
/// without looking it up.
#[derive(Clone)]
pub(super) struct Reference {
    pub(super) id: usize,
    pub(super) name: String,
    pub(super) stem: String,
}

/// What a type to write is.
pub(super) enum Body {
    /// Fields by name.
    Struct(Fields),
    /// A variant of the tagged union `union`: the fields beside its tag,
    /// the tag's name as the JSON writes it and as a field is named, and
    /// the tag's value.
    Variant {
        union: Reference,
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

/// A variant of a tagged union: its tag's value, its name, and the item of
/// its fields.
pub(super) struct Choice {
    pub(super) value: String,
    pub(super) name: String,
    pub(super) item: Reference,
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
    Integer(Width),
    Number,
    String,
    /// One of these values, which no type of its own holds.
    Constants(Vec<Constant>),
    List(Box<Planned>),
    Tuple(Vec<Planned>),
    Map(Box<Planned>),
    Nullable(Box<Planned>),
    /// The type written by this item.
    Item(Reference),
}

impl Body {
    /// Adds every item it refers to by name to `into`.
    pub(super) fn refers<'a>(&'a self, into: &mut Vec<&'a Reference>) {
        match self {
            Self::Struct(fields) | Self::Variant { fields, .. } => {
                for field in &fields.fields {
                    field.ty.names(into);
                }
                if let Remaining::Typed { ty, .. } = &fields.rest {
                    ty.names(into);
                }
            }
            Self::Tagged { variants, .. } => {
                into.extend(variants.iter().map(|choice| &choice.item));
            }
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
    pub(super) fn names<'a>(&'a self, into: &mut Vec<&'a Reference>) {
        match self {
            Self::Item(item) => into.push(item),
            Self::Nullable(inner) | Self::List(inner) | Self::Map(inner) => inner.names(into),
            Self::Tuple(items) => {
                for item in items {
                    item.names(into);
                }
            }
            Self::Any
            | Self::Null
            | Self::Boolean
            | Self::Integer(_)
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
            names: Vec::new(),
            stems: reserved_stems(language)
                .iter()
                .map(|stem| (*stem).to_owned())
                .collect(),
            named: BTreeMap::new(),
        };
        let defined: Vec<(&Definition, Reference)> = model
            .definitions()
            .iter()
            .map(|definition| {
                let item = planner.named(&definition.name, definition.doc.clone());
                (definition, item)
            })
            .collect();
        // A document of `$defs` alone says nothing of its own value, and is
        // its named types.
        let entry = match model.entry() {
            Type::Named(_) => None,
            Type::Any if !defined.is_empty() => None,
            other => Some((planner.take(root, None), other)),
        };
        for (definition, item) in &defined {
            let body = planner.shape(&definition.shape, item);
            planner.set(item, body);
        }
        if let Some((item, entry)) = entry {
            let body = match entry {
                Type::Inline(shape) => planner.shape(shape, &item),
                other => planner.shape(&Shape::Alias(other.clone()), &item),
            };
            planner.set(&item, body);
        }
        Self {
            items: planner.items,
        }
    }

    /// The item at `id`.
    pub(super) fn item(&self, id: usize) -> Option<&Item> {
        self.items.get(id)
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
    /// Each item, any value until it is read.
    items: Vec<Item>,
    /// Every name taken, in lower case.
    names: Vec<String>,
    /// Every stem taken, in lower case.
    stems: Vec<String>,
    /// The item of each of the model's names.
    named: BTreeMap<String, Reference>,
}

impl Planner {
    /// The item of the model's type `name`: the one taken for it, or a new
    /// one with `doc`. Every name is taken before anything refers to one,
    /// so a reference finds the item of its name.
    fn named(&mut self, name: &str, doc: Option<String>) -> Reference {
        if let Some(known) = self.named.get(name) {
            return known.clone();
        }
        let item = self.take(name, doc);
        self.named.insert(name.to_owned(), item.clone());
        item
    }

    /// Sets what `item` is.
    fn set(&mut self, item: &Reference, body: Body) {
        if let Some(taken) = self.items.get_mut(item.id) {
            taken.body = body;
        }
    }

    /// A new item named after `text`, with `doc`, which is any value until
    /// it is read.
    fn take(&mut self, text: &str, doc: Option<String>) -> Reference {
        let (name, stem) = self.free(text);
        self.names.push(name.to_ascii_lowercase());
        self.stems.push(stem.to_ascii_lowercase());
        let id = self.items.len();
        self.items.push(Item {
            name: name.clone(),
            stem: stem.clone(),
            doc,
            body: Body::Alias(Planned::Any),
        });
        Reference { id, name, stem }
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
        // Every text named here holds a letter, so each has a word.
        let named = |text: &str| {
            let name = self.language.spelled(&Casing::Pascal.of(text), Place::Type);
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

    /// What `shape`, the type of `item`, is.
    fn shape(&mut self, shape: &Shape, item: &Reference) -> Body {
        let name = &item.name;
        match shape {
            Shape::Struct(fields) => {
                let members = self.members();
                Body::Struct(self.fields(fields, name, members))
            }
            Shape::Tagged(tagged) => {
                let mut called = Members::new(self.language, &[]);
                let mut variants = Vec::with_capacity(tagged.variants.len());
                for variant in &tagged.variants {
                    let taken =
                        self.take(&format!("{name} {}", variant.value), variant.doc.clone());
                    // The field the tag is is named first, so that a field
                    // is named alike in every language, Rust's enum holding
                    // the tag all the same.
                    let mut members = self.members();
                    let member = members.take(&tagged.tag, "tag", Place::Member);
                    let fields = self.fields(&variant.fields, &taken.name, members);
                    self.set(
                        &taken,
                        Body::Variant {
                            union: item.clone(),
                            tag: tagged.tag.clone(),
                            member,
                            value: variant.value.clone(),
                            fields,
                        },
                    );
                    let value = &variant.value;
                    let variant_name =
                        called.take_cased(value, "variant", Casing::Pascal, Place::Type);
                    variants.push(Choice {
                        value: value.clone(),
                        name: variant_name,
                        item: taken,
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
            Shape::Alias(ty) => {
                let texts = match ty {
                    Type::Enum(values) => strings(values),
                    _ => None,
                };
                match texts {
                    Some(texts) => Body::Words(self.words(texts)),
                    None => Body::Alias(self.planned(ty, name)),
                }
            }
        }
    }

    /// The names of one struct's members, in Python kept clear of the
    /// built-in types the generator refers to.
    fn members(&self) -> Members {
        let reserved: &[&str] = if self.language == Language::Python {
            &PYTHON_BUILT_INS
        } else {
            &[]
        };
        Members::new(self.language, reserved)
    }

    /// The fields of `fields`, named among `members`, the types in place in
    /// them named after `base`.
    fn fields(&mut self, fields: &Struct, base: &str, mut members: Members) -> Fields {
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
        Fields {
            fields: written,
            rest,
        }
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
            Type::Integer(format) => Planned::Integer(Width::of(format.as_deref())),
            // Any other format is a check of a value, and the type is the
            // same.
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
            Type::Named(name) => Planned::Item(self.named(name, None)),
            Type::Inline(shape) => {
                let item = self.take(base, None);
                let body = self.shape(shape, &item);
                self.set(&item, body);
                Planned::Item(item)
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
        // Where no null is among them, the values present are `values`,
        // which are not all strings: what is left are strings only where a
        // null was taken out.
        let present: Vec<Constant> = values
            .iter()
            .filter(|value| !matches!(value, Constant::Null))
            .cloned()
            .collect();
        if let Some(texts) = strings(&present) {
            return Planned::Nullable(Box::new(self.word_item(texts, base)));
        }
        Planned::Constants(values.to_vec())
    }

    /// An item of the strings `texts`, named after `base`.
    fn word_item(&mut self, texts: Vec<String>, base: &str) -> Planned {
        let item = self.take(base, None);
        let words = self.words(texts);
        self.set(&item, Body::Words(words));
        Planned::Item(item)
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
            let module = language.spelled(&Casing::Snake.of(name), Place::Variable);
            module
                .strip_prefix("r#")
                .map_or_else(|| module.clone(), str::to_owned)
        }
        Language::TypeScript => Casing::Kebab.of(name),
        Language::Python => language.spelled(&Casing::Snake.of(name), Place::Variable),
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

    /// The name `text` gives in `casing` in `place`, or `fallback`, a word,
    /// gives where it holds no word, free among those taken: as it is, or
    /// with the first number from 2 that frees it.
    pub(super) fn take_cased(
        &mut self,
        text: &str,
        fallback: &str,
        casing: Casing,
        place: Place,
    ) -> String {
        let language = self.language;
        let named = |text: &str| language.spelled(&casing.of(text), place);
        let base = if casing.of(text).is_empty() {
            fallback
        } else {
            text
        };
        let mut name = named(base);
        let mut number: usize = 2;
        while self.taken.contains(&name) {
            name = named(&format!("{base} {number}"));
            number = number.saturating_add(1);
        }
        self.taken.push(name.clone());
        name
    }
}
