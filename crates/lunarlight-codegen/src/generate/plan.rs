//! A model's types, each named for one language, before any is written.
//!
//! Every type that is written gets a name of its own here, which the files
//! of each language then refer to it by: every named type of the model,
//! under its name, as it is where every language writes a type by it, a
//! capital and then letters, digits and `_` (`PanelArray_of_Downloader`),
//! and otherwise made of its words (`body-setup-answer` makes
//! `BodySetupAnswer`); the type of the document, under the root's name, where
//! the model gives it none; and every type written in place, under a name
//! made from where it is. A struct a field holds in place is named by its
//! type and the field (`Pet` and `owner` make `PetOwner`), an item of a
//! list by `Item`, a value of a map by `Value`, an element of a tuple by
//! `Item` and its place from one, an option of a union by `Option` and
//! its place from one, a variant of a tagged union by its tag's value
//! (`ShapeCircle`), and what a named type is where it is not null by
//! `Value`. A union whose options written in place are each an object of
//! one member that is always there, no two of one member, as serde writes
//! an enum tagged by its variants' names, names each of those by its member
//! instead (`Answer` and `indexer-protocol` make `AnswerIndexerProtocol`).
//! A closed set of strings is a type of its own too, and so is each variant
//! of a tagged union, as a struct of its fields.
//!
//! A name is unique among the types, in any case, and so is the file each
//! is written to: one that is taken is a [`Collision`], and takes the first
//! number from 2 that makes it free, so the names of the model's own types,
//! taken first, never yield to a name the generator makes. Each language
//! keeps the names of its own files, `mod.rs` in Rust and `index.ts` in TypeScript,
//! from the types; every other name the generator uses for itself starts
//! with `_` before a letter, which no name made from words does. A field is
//! named the same way among its struct's, and in Python it is kept clear of
//! the built-in types the generator writes, which a field of the same name
//! would hide in its class, by the `_` a keyword is.
//!
//! What names nothing of the schema's is no collision: a variant of a Rust
//! enum, which is named after its type, the field of the generator's own
//! that holds a struct's other members, which yields to every field, and the
//! type of a value a union was not generated with, which yields to every
//! type.

use std::collections::BTreeMap;

use lunarlight_schema::{Constant, Definition, Model, Preset, Rest, Shape, Struct, Type};

use super::collision::Collision;
use super::open::{opened, told_apart};
use super::shapes;
use super::width::Width;
use crate::Casing;
use crate::doc::{blockless, inert};
use crate::language::Language;
use crate::reserved::Place;
use crate::scope::Scope;

/// The built-in names a Python dataclass the generator writes refers to,
/// which a field of the same name would hide from the fields after it.
pub(super) const PYTHON_BUILT_INS: [&str; 7] =
    ["bool", "dict", "float", "int", "list", "str", "tuple"];

/// How the types are asked to be written.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Asked {
    /// Each open where a value the schema does not say can be told apart.
    pub(super) open: bool,
    /// As what a JSON reader gives: phpstan's types of arrays, or Python's
    /// of dicts.
    pub(super) shapes: Shapes,
    /// A field that may be left out as what its schema's `default` says.
    pub(super) defaults: bool,
    /// What a description of the schema is written as.
    pub(super) descriptions: Descriptions,
}

/// Whether the types are asked for as shapes, the later the more is asked.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Shapes {
    /// As classes.
    #[default]
    Unasked,
    /// As shapes, of a model that holds no secret.
    Safe,
    /// As shapes, also where one holds a secret, which it prints.
    WithSecrets,
}

/// What a description of the schema is written into a doc comment as.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Descriptions {
    /// Plain text to whatever reads a doc comment, as [`inert`] writes it.
    #[default]
    Inert,
    /// The Markdown its schema has, for a schema the caller vouches for,
    /// and in Rust with no block of code, as [`blockless`] writes it.
    Live,
}

impl Descriptions {
    /// `doc` as it is handed to the writer of a doc comment, which keeps
    /// the comment whole whatever this hands it.
    fn said(self, language: Language, doc: Option<&str>) -> Option<String> {
        doc.map(|doc| match (self, language) {
            (Self::Inert, _) => inert(doc),
            // Rustdoc runs a block of code as a test, whoever wrote it.
            (Self::Live, Language::Rust) => blockless(doc),
            (Self::Live, _) => doc.to_owned(),
        })
    }
}

/// Every type to write, each by its place.
pub(super) struct Plan {
    pub(super) items: Vec<Item>,
    /// The item of each of the model's names.
    pub(super) named: BTreeMap<String, Reference>,
    /// Each name that was taken when another wanted it, which has a number.
    pub(super) collisions: Vec<Collision>,
    /// Whether any of the items holds a secret.
    pub(super) secret: bool,
}

/// A type to write: its name, the stem of the file it is written to, its
/// doc and what it is.
pub(super) struct Item {
    pub(super) name: String,
    pub(super) stem: String,
    pub(super) doc: Option<String>,
    pub(super) body: Body,
    /// Whether it holds a value the schema does not say, as [`opened`] finds
    /// where the generator is asked for open types.
    pub(super) open: bool,
    /// Whether all it holds is a secret: where it is written in place in one,
    /// and where it is a value a union was not generated with and any type
    /// holds one, as nothing marks what that value holds.
    pub(super) secret: bool,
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
    Tagged {
        tag: String,
        variants: Vec<Choice>,
        /// The item of a value none of them is, where one is written.
        other: Option<Reference>,
    },
    /// One of several types.
    Untagged(Vec<Planned>),
    /// One of several strings.
    Words(Vec<Word>),
    /// Another type under this name.
    Alias(Planned),
    /// A value the union `of` was not generated with: one whose `tag`,
    /// where the union is a tagged one, or whose own key, holds none of
    /// `known`. Rust writes it as a variant.
    Unrecognised {
        of: Reference,
        tag: Option<String>,
        known: Vec<String>,
    },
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
/// its type, whether it is always there, its doc, and what its schema's
/// `default` says, where the types are asked for with their defaults.
pub(super) struct Member {
    pub(super) json: String,
    pub(super) name: String,
    pub(super) ty: Planned,
    pub(super) required: bool,
    pub(super) doc: Option<String>,
    pub(super) preset: Option<Preset>,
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
    /// A value nothing prints.
    Secret(Box<Planned>),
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
            Self::Tagged {
                variants, other, ..
            } => {
                into.extend(variants.iter().map(|choice| &choice.item));
                into.extend(other);
            }
            Self::Untagged(options) => {
                for option in options {
                    option.names(into);
                }
            }
            Self::Alias(ty) => ty.names(into),
            Self::Words(_) | Self::Unrecognised { .. } => {}
        }
    }
}

impl Planned {
    /// Adds every item it names to `into`.
    pub(super) fn names<'a>(&'a self, into: &mut Vec<&'a Reference>) {
        match self {
            Self::Item(item) => into.push(item),
            Self::Nullable(inner) | Self::Secret(inner) | Self::List(inner) | Self::Map(inner) => {
                inner.names(into);
            }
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

/// Where a plan's closed sets of strings and its unions are in the model, each
/// beside its item's place.
#[derive(Default)]
pub(super) struct Sources<'m> {
    pub(super) words: Vec<(usize, &'m Type)>,
    pub(super) unions: Vec<(usize, &'m Shape)>,
}

impl Plan {
    /// The types of `model` to write in `language`, the document's type
    /// named `root` where the model names it nothing, as it is `asked`.
    pub(super) fn new(model: &Model, language: Language, root: &str, asked: Asked) -> Self {
        Self::sourced(model, language, root, asked).0
    }

    /// The types of `model` as [`new`](Self::new) plans them, and where each
    /// closed set of strings and each union of them is in it.
    pub(super) fn sourced<'m>(
        model: &'m Model,
        language: Language,
        root: &str,
        asked: Asked,
    ) -> (Self, Sources<'m>) {
        let mut planner = Planner {
            language,
            shapes: asked.shapes > Shapes::Unasked && language == Language::Php,
            // A shape is the JSON as it came, whose field that is left out is
            // not there.
            defaults: asked.defaults && asked.shapes == Shapes::Unasked,
            secret: false,
            within: 0,
            descriptions: asked.descriptions,
            items: Vec::new(),
            names: Vec::new(),
            named: BTreeMap::new(),
            collisions: Vec::new(),
            sources: Sources::default(),
        };
        let defined: Vec<(&Definition, Reference)> = model
            .definitions()
            .iter()
            .map(|definition| {
                let doc = asked.descriptions.said(language, definition.doc.as_deref());
                let item = planner.named(&definition.name, doc);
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
                other => planner.aliased(other, &item),
            };
            planner.set(&item, body);
        }
        if asked.open {
            planner.open();
        }
        // A shape writes a field and a word as the JSON does, by no name.
        if asked.shapes > Shapes::Unasked {
            planner.collisions.retain(|found| found.within().is_none());
        }
        let plan = Self {
            items: planner.items,
            named: planner.named,
            collisions: planner.collisions,
            secret: planner.secret,
        };
        (plan, planner.sources)
    }

    /// The item at `id`.
    pub(super) fn item(&self, id: usize) -> Option<&Item> {
        self.items.get(id)
    }

    /// Whether the alias at `id` names itself through aliases alone, which
    /// Rust cannot write as an alias.
    pub(super) fn names_itself(&self, id: usize) -> bool {
        let mut seen = vec![false; self.items.len()];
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
        }) = self.item(id)
        {
            let mut named = Vec::new();
            ty.names(&mut named);
            into.extend(named.into_iter().map(|item| item.id));
        }
    }
}

/// Whether `name`, a type's name in the model, is one every language writes
/// a type by as it is: a capital, then letters, digits and `_`. A word a
/// language keeps for itself is spelled as any type's name is (`List_` in
/// PHP), and is the same word made of its words.
fn kept(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes.next().is_some_and(|first| first.is_ascii_uppercase())
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

/// The stem of the file each language writes for itself, which no type's
/// file may have.
const fn reserved_stem(language: Language) -> Option<&'static str> {
    match language {
        Language::Rust => Some("mod"),
        Language::TypeScript => Some("index"),
        Language::Php | Language::Python => None,
    }
}

/// What makes a plan: the items so far, each name and stem taken, and the
/// item of each of the model's names.
struct Planner<'m> {
    language: Language,
    /// Whether a name is one of phpstan's types and not a class.
    shapes: bool,
    /// Whether a field holds what its schema's `default` says.
    defaults: bool,
    /// Whether a secret was planned.
    secret: bool,
    /// How many secrets what is being planned is written in place in.
    within: usize,
    /// What a description is written as.
    descriptions: Descriptions,
    /// Each item, any value until it is read.
    items: Vec<Item>,
    /// Every name taken, in lower case, with what took it.
    names: Vec<(String, String)>,
    /// The item of each of the model's names.
    named: BTreeMap<String, Reference>,
    /// Each name that was taken when another wanted it.
    collisions: Vec<Collision>,
    /// Where each closed set of strings and each union is in the model.
    sources: Sources<'m>,
}

impl<'m> Planner<'m> {
    /// The item of the model's type `name`: the one taken for it, or a new
    /// one with `doc`. Every name is taken before anything refers to one,
    /// so a reference finds the item of its name.
    fn named(&mut self, name: &str, doc: Option<String>) -> Reference {
        if let Some(known) = self.named.get(name) {
            return known.clone();
        }
        let item = self.taken(name, doc, kept(name));
        self.named.insert(name.to_owned(), item.clone());
        item
    }

    /// Sets what `item` is.
    fn set(&mut self, item: &Reference, body: Body) {
        if let Some(taken) = self.items.get_mut(item.id) {
            taken.body = body;
        }
    }

    /// Opens every item that can be, each union of them with a type of its
    /// own for a value it does not say, but in Rust, whose enum has a
    /// variant for one.
    fn open(&mut self) {
        let open = opened(&self.items);
        for (item, open) in self.items.iter_mut().zip(open) {
            item.open = open;
        }
        if self.language == Language::Rust {
            return;
        }
        let mut unions = Vec::new();
        for (id, item) in self.items.iter().enumerate() {
            let Some((tag, known)) = told_apart(&self.items, &item.body) else {
                continue;
            };
            let of = Reference {
                id,
                name: item.name.clone(),
                stem: item.stem.clone(),
            };
            unions.push((of, item.open, tag, known));
        }
        for (of, open, tag, known) in unions {
            if !open {
                continue;
            }
            let doc = format!(
                "A `{}` this type was not generated with, as it came.",
                of.name
            );
            // The generator names it, so a type of the schema's that has the
            // name is no collision with it.
            let found = self.collisions.len();
            let item = self.take(&format!("{} unrecognised", of.name), Some(doc));
            self.collisions.truncate(found);
            if let Some(taken) = self.items.get_mut(item.id) {
                taken.secret = self.secret;
            }
            let union = self.items.get_mut(of.id).map(|union| &mut union.body);
            if let Some(Body::Tagged { other, .. }) = union {
                *other = Some(item.clone());
            } else if let Some(Body::Untagged(options)) =
                self.items.get_mut(of.id).map(|union| &mut union.body)
            {
                options.push(Planned::Item(item.clone()));
            }
            self.set(&item, Body::Unrecognised { of, tag, known });
        }
    }

    /// A new item named after `text`, with `doc`, which is any value until
    /// it is read.
    fn take(&mut self, text: &str, doc: Option<String>) -> Reference {
        self.taken(text, doc, false)
    }

    /// A new item named after `text`, as it is where `kept`, with `doc`,
    /// which is any value until it is read.
    fn taken(&mut self, text: &str, doc: Option<String>, kept: bool) -> Reference {
        let (name, stem) = self.free(text, kept);
        self.names
            .push((name.to_ascii_lowercase(), text.to_owned()));
        let id = self.items.len();
        self.items.push(Item {
            name: name.clone(),
            stem: stem.clone(),
            doc,
            body: Body::Alias(Planned::Any),
            open: false,
            secret: self.within > 0,
        });
        Reference { id, name, stem }
    }

    /// The name of a type `text` gives, and the stem of its file, each
    /// free: as it is, or with the first number from 2 that frees both. A
    /// text with no letter, or one whose first word starts with a digit, is
    /// named as a type, so that no name starts with the `_` a digit is
    /// given: that name would be its file's stem too, and a Rust module or
    /// a Python field of the same name would hide it. A text `kept` is the
    /// name itself, and its number is written after it.
    fn free(&mut self, text: &str, kept: bool) -> (String, String) {
        let first = text.bytes().find(u8::is_ascii_alphanumeric);
        let lettered = if first.is_some_and(|byte| byte.is_ascii_alphabetic()) {
            text.to_owned()
        } else {
            format!("type {text}")
        };
        // Every text named here holds a letter, so each has a word.
        let named = |number: Option<usize>| {
            let cased = match number {
                Some(number) if kept => format!("{text}{number}"),
                Some(number) => Casing::Pascal.of(&format!("{lettered} {number}")),
                None if kept => text.to_owned(),
                None => Casing::Pascal.of(&lettered),
            };
            let mut name = self.language.spelled(&cased, Place::Type);
            if self.shapes {
                name = shapes::unreserved(name);
            }
            let stem = stem(self.language, &name);
            (name, stem)
        };
        // What has the name: the text that took it, or nothing where its
        // file is the language's own. Another type's file is taken only
        // where its name is: a stem is the words of its name.
        let taken = |(name, stem): &(String, String)| {
            if reserved_stem(self.language) == Some(stem.as_str()) {
                return Some(None);
            }
            let name = name.to_ascii_lowercase();
            let mut before = self.names.iter();
            let (_, text) = before.find(|(other, _)| *other == name)?;
            Some(Some(text.clone()))
        };
        let first = named(None);
        let Some(before) = taken(&first) else {
            return first;
        };
        // Each number makes a name of its own, so of one more than are taken,
        // the language's own file among them, one is free.
        let free = (2_usize..)
            .take(self.names.len().saturating_add(2))
            .map(|number| named(Some(number)))
            .find(|next| taken(next).is_none());
        let collision = Collision::new(first.0.clone(), None, before, text.to_owned());
        self.collisions.push(collision);
        free.unwrap_or(first)
    }

    /// The name of the field or the value `text` of the type `within`, taken
    /// among `members`, which `taken` answers with what has it already.
    fn member(&mut self, within: &str, text: &str, taken: Name) -> String {
        if let Some((name, first)) = taken.wanted {
            self.collisions.push(Collision::new(
                name,
                Some(within.to_owned()),
                Some(first),
                text.to_owned(),
            ));
        }
        taken.name
    }

    /// What `shape`, the type of `item`, is.
    fn shape(&mut self, shape: &'m Shape, item: &Reference) -> Body {
        let name = &item.name;
        if matches!(shape, Shape::Tagged(_) | Shape::Untagged(_)) {
            self.sources.unions.push((item.id, shape));
        }
        match shape {
            Shape::Struct(fields) => {
                let members = self.members();
                Body::Struct(self.fields(fields, name, members))
            }
            Shape::Tagged(tagged) => {
                let mut called = Members::new(self.language, Place::Type, &[]);
                let mut variants = Vec::with_capacity(tagged.variants.len());
                for variant in &tagged.variants {
                    let doc = self
                        .descriptions
                        .said(self.language, variant.doc.as_deref());
                    let taken = self.take(&format!("{name} {}", variant.value), doc);
                    // The field the tag is is named first, so that a field
                    // is named alike in every language, Rust's enum holding
                    // the tag all the same.
                    let mut members = self.members();
                    let member = members.take(&tagged.tag, "tag").name;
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
                    let called = called.take_cased(value, "variant", Casing::Pascal);
                    variants.push(Choice {
                        value: value.clone(),
                        name: called.name,
                        item: taken,
                    });
                }
                Body::Tagged {
                    tag: tagged.tag.clone(),
                    variants,
                    other: None,
                }
            }
            Shape::Untagged(options) => {
                let keys = keyed(options);
                let mut planned = Vec::with_capacity(options.len());
                for (at, option) in options.iter().enumerate() {
                    let key = keys
                        .as_ref()
                        .and_then(|keys| keys.get(at).copied().flatten());
                    let base = key.map_or_else(
                        || format!("{name} option {}", at.saturating_add(1)),
                        |key| format!("{name} {key}"),
                    );
                    planned.push(self.planned(option, &base));
                }
                Body::Untagged(planned)
            }
            Shape::Alias(ty) => self.aliased(ty, item),
            // A shape the model reads and this generator does not know is
            // written as any value, which holds whatever it is.
            _ => Body::Alias(Planned::Any),
        }
    }

    /// What `ty`, named by `item`, is: the closed set of strings it is, or
    /// another name of it.
    fn aliased(&mut self, ty: &'m Type, item: &Reference) -> Body {
        let texts = match ty {
            Type::Enum(values) => strings(values),
            _ => None,
        };
        match texts {
            Some(texts) => {
                self.sources.words.push((item.id, ty));
                Body::Words(self.words(texts, &item.name))
            }
            None => Body::Alias(self.planned(ty, &within(ty, &item.name))),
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
        Members::fields(self.language, reserved)
    }

    /// The fields of `fields`, named among `members`, the types in place in
    /// them named after `base`.
    fn fields(&mut self, fields: &'m Struct, base: &str, mut members: Members) -> Fields {
        let mut written = Vec::with_capacity(fields.fields.len());
        for field in &fields.fields {
            let taken = members.take(&field.name, "field");
            let name = self.member(base, &field.name, taken);
            let ty = self.planned(&field.ty, &format!("{base} {}", field.name));
            written.push(Member {
                json: field.name.clone(),
                name,
                ty,
                required: field.required,
                doc: self.descriptions.said(self.language, field.doc.as_deref()),
                preset: field.preset.clone().filter(|_| self.defaults),
            });
        }
        let rest = match &fields.rest {
            Rest::Closed => Remaining::Closed,
            Rest::Typed(ty) => Remaining::Typed {
                name: members.take("rest", "rest").name,
                ty: self.planned(ty, &format!("{base} value")),
            },
            // An open object keeps its other members, and so does one whose
            // others are of a kind this generator does not know.
            _ => Remaining::Open,
        };
        Fields {
            fields: written,
            rest,
        }
    }

    /// The words of the closed set `within` of `values`, each once, each
    /// named where the language names one, as TypeScript and Python do not.
    fn words(&mut self, values: Vec<String>, within: &str) -> Vec<Word> {
        let written = matches!(self.language, Language::Rust | Language::Php);
        let place = if self.language == Language::Php {
            Place::Member
        } else {
            Place::Type
        };
        let mut names = Members::new(self.language, place, &[]);
        let mut words: Vec<Word> = Vec::with_capacity(values.len());
        for value in values {
            if words.iter().any(|word| word.value == value) {
                continue;
            }
            let mut taken = names.take_cased(&value, "value", Casing::Pascal);
            taken.wanted = taken.wanted.filter(|_| written);
            let name = self.member(within, &value, taken);
            words.push(Word { value, name });
        }
        words
    }

    /// `ty`, each type written in place in it an item named after `base`
    /// and where it is.
    fn planned(&mut self, ty: &'m Type, base: &str) -> Planned {
        match ty {
            Type::Null => Planned::Null,
            Type::Boolean => Planned::Boolean,
            Type::Integer(format) => Planned::Integer(Width::of(format.as_deref())),
            // Any other format is a check of a value, and the type is the
            // same.
            Type::Number(_) => Planned::Number,
            Type::String(_) => Planned::String,
            Type::Enum(values) => self.constants(ty, values, base),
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
            Type::Secret(inner) => {
                self.secret = true;
                self.within = self.within.saturating_add(1);
                let inner = self.planned(inner, base);
                self.within = self.within.saturating_sub(1);
                Planned::Secret(Box::new(inner))
            }
            Type::Named(name) => Planned::Item(self.named(name, None)),
            Type::Inline(shape) => {
                let item = self.take(base, None);
                let body = self.shape(shape, &item);
                self.set(&item, body);
                Planned::Item(item)
            }
            // Any value, as a type the model reads and this generator does
            // not know is written too, which holds whatever it is.
            _ => Planned::Any,
        }
    }

    /// A closed set of `values`: a type of its own where they are strings,
    /// that type or null where `null` is among them too, and otherwise the
    /// values themselves.
    fn constants(&mut self, ty: &'m Type, values: &[Constant], base: &str) -> Planned {
        if let Some(texts) = strings(values) {
            return self.word_item(ty, texts, base);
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
            return Planned::Nullable(Box::new(self.word_item(ty, texts, base)));
        }
        Planned::Constants(values.to_vec())
    }

    /// An item of the strings `texts` of `ty`, named after `base`.
    fn word_item(&mut self, ty: &'m Type, texts: Vec<String>, base: &str) -> Planned {
        let item = self.take(base, None);
        self.sources.words.push((item.id, ty));
        let words = self.words(texts, &item.name);
        self.set(&item, Body::Words(words));
        Planned::Item(item)
    }
}

/// The member each of a union's `options` written in place is known by,
/// none for one that is not written in place: the one member of an object
/// that is always there, as serde writes an enum tagged by the names of its
/// variants. None where an option written in place is anything else, or two
/// are known by one member.
pub(super) fn keyed(options: &[Type]) -> Option<Vec<Option<&str>>> {
    let mut keys: Vec<Option<&str>> = Vec::with_capacity(options.len());
    for option in options {
        let key = match option.plain() {
            Type::Inline(shape) => match shape.as_ref() {
                Shape::Struct(Struct {
                    fields,
                    rest: Rest::Closed | Rest::Open,
                    ..
                }) => match fields.as_slice() {
                    [field] if field.required => Some(field.name.as_str()),
                    _ => return None,
                },
                _ => return None,
            },
            Type::Nullable(inner) if matches!(inner.plain(), Type::Inline(_)) => return None,
            _ => None,
        };
        if key.is_some() && keys.contains(&key) {
            return None;
        }
        keys.push(key);
    }
    Some(keys)
}

/// What a type written in place in `ty`, which has the name `name`, is named
/// after: `name`, or what its value is where `ty` is that type or null, which
/// are two types and cannot both have it.
fn within(ty: &Type, name: &str) -> String {
    let inner = match ty {
        Type::Nullable(inner) => inner.plain(),
        other => other.plain(),
    };
    if matches!(inner, Type::Enum(_) | Type::Inline(_)) {
        format!("{name} value")
    } else {
        name.to_owned()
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

/// A name as it is taken among a struct's members or an enum's variants.
pub(super) struct Name {
    /// The name, free.
    pub(super) name: String,
    /// The name that was wanted, and the text that has it, where it was
    /// taken.
    wanted: Option<(String, String)>,
}

/// The names of the members of one struct, or the variants of one enum, as
/// they are taken: a [`Scope`] of them, which numbers one that is taken.
pub(super) struct Members {
    scope: Scope,
}

impl Members {
    /// Members of `place` in `language`, none of which may be one of
    /// `reserved`.
    pub(super) fn new(language: Language, place: Place, reserved: &[&str]) -> Self {
        Self {
            scope: Scope::new(language, place).keeping(reserved),
        }
    }

    /// The fields of a struct in `language`, none of which may be one of
    /// `reserved`: members, and in PHP the parameters of a constructor
    /// that promotes them.
    pub(super) fn fields(language: Language, reserved: &[&str]) -> Self {
        let place = match language {
            Language::Php => Place::Variable,
            Language::Rust | Language::TypeScript | Language::Python => Place::Member,
        };
        Self::new(language, place, reserved)
    }

    /// The name of a field `text` names, in the casing the language names
    /// a field in: the JSON's own in TypeScript, which any text can be.
    pub(super) fn take(&mut self, text: &str, fallback: &str) -> Name {
        match self.scope.language() {
            Language::TypeScript => Name {
                name: text.to_owned(),
                wanted: None,
            },
            Language::Rust | Language::Python => self.take_cased(text, fallback, Casing::Snake),
            Language::Php => self.take_cased(text, fallback, Casing::Camel),
        }
    }

    /// The name `text` gives in `casing`, or `fallback`, a word, gives
    /// where it holds no word, free among those taken: as it is, or with
    /// the first number from 2 that frees it.
    pub(super) fn take_cased(&mut self, text: &str, fallback: &str, casing: Casing) -> Name {
        let mut cased = casing.of(text);
        if cased.is_empty() {
            cased = casing.of(fallback);
        }
        let named = self.scope.take(&cased, casing, text);
        Name {
            name: named.name,
            wanted: named.wanted,
        }
    }
}
