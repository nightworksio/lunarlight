//! `Lunarlight\Codegen\Model`, the types of a schema read once, which
//! what writes a client beside the generator asks the names and the objects
//! of, and `Opened`, which of its parts a generator opens, each by its
//! place.
//!
//! PHP holds no part of a model to ask the crate's `Opened` of, so an
//! `Opened` names each part by its place, a list of texts: `["type", name]`
//! for a named type and `["entry"]` for the document's own, then, part by
//! part, `"field"` and its name, `"rest"` for the type of the members beside
//! a struct's fields, `"variant"` and its tag's value, `"option"` and its
//! place from 0, `"item"` for a list's, `"element"` and its place from 0 for
//! a tuple's, `"value"` for a map's and `"inner"` for what may be null. A
//! type written in place, and a named type's own, is at the place of what
//! holds it.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use lunarlight_schema::{Rest, Shape, Struct, Type};

use super::{Language, generate};
use crate::thrown::made_by_factories;

/// The types of a schema, read once from its documents, for what writes a
/// client beside a `Generator`: the name each is written by in a language,
/// and the objects a value of one may be. The documents are kept out of a
/// trace, as a schema's examples may hold anything.
#[php_class]
#[php(name = "Lunarlight\\Codegen\\Model")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Model(lunarlight_schema::Model);

#[php_impl]
impl Model {
    /// The types of the schema `documents` hold, each a name and its text,
    /// read from the one `entry` names, or from the first. A name PHP keeps
    /// as an integer key is read as its digits. `secret` names the keyword
    /// that marks a secret, and none is marked where it is null.
    ///
    /// # Errors
    ///
    /// A `ValueError` where the documents are not a schema, which says why
    /// and where as the schema crate does, or a text is not UTF-8, and a
    /// `TypeError` where a document's text is no string.
    #[php(sensitive(documents))]
    pub fn __construct(
        documents: &ZendHashTable,
        entry: Option<&str>,
        secret: Option<&str>,
    ) -> Result<Self, PhpException> {
        generate::model(documents, entry, secret).map(Self)
    }

    /// The name `language` writes each object a value of the type `name`
    /// is one of by, each once: a struct or a tagged union, and of a union,
    /// each of its options, a type named so or an object written in place
    /// that its one member names. Null where a value of it may be something
    /// else, or the model has no type of that name.
    pub fn objects(&self, language: Language, name: &str) -> Option<Vec<String>> {
        lunarlight_codegen::Objects::new(&self.0, language.read()).named(name)
    }

    /// The name `language` writes each of the model's types by, under its
    /// name in the model, in the order of those names' bytes. A name of
    /// digits is a key PHP keeps as an integer.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the array.
    pub fn names(&self, language: Language) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut names = ZendHashTable::new();
        for (name, written) in lunarlight_codegen::names(&self.0, language.read()) {
            names.insert(name.as_str(), written)?;
        }
        Ok(names)
    }

    /// Which of its parts a `Generator` asked for open types opens, the same
    /// in every language.
    pub fn opened(&self) -> Opened {
        Opened::of(&self.0)
    }
}

/// Which parts of a `Model` a `Generator` asked for open types opens, each
/// by its place, for what reads a value by the model rather than by the
/// types, as a client in TypeScript does. Each part is listed before what
/// it holds, and a named type's in the order of their names' bytes, before
/// the document's own.
#[php_class]
#[php(name = "Lunarlight\\Codegen\\Opened")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Debug, Clone, Default)]
pub struct Opened {
    open: Vec<Vec<String>>,
    unions: Vec<(Vec<String>, Vec<String>)>,
}

#[php_impl]
impl Opened {
    /// The place of each closed set of strings, `null` among them or not,
    /// that is opened, and so holds any string.
    pub fn open(&self) -> Vec<Vec<String>> {
        self.open.clone()
    }

    /// Each union that is opened: its place, `at`, and what it tells its
    /// values apart by, `known`: the values of its tag, or, where it has
    /// none, each string an option is and the name of each object's one
    /// member. A value of any other is one the union does not name.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the arrays.
    pub fn unions(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut unions = ZendHashTable::new();
        for (at, known) in &self.unions {
            let mut union = ZendHashTable::new();
            union.insert("at", at.clone())?;
            union.insert("known", known.clone())?;
            unions.push(union)?;
        }
        Ok(unions)
    }
}

impl Opened {
    /// The parts of `model` the crate's `Opened` opens, each by its place.
    fn of(model: &lunarlight_schema::Model) -> Self {
        let opened = lunarlight_codegen::Opened::of(model);
        let mut found = Found {
            opened: &opened,
            held: Self::default(),
        };
        for definition in model.definitions() {
            let at = ["type".to_owned(), definition.name.clone()];
            found.shape(&definition.shape, &at);
        }
        found.ty(model.entry(), &["entry".to_owned()]);
        found.held
    }
}

/// The parts of a model found opened so far, each by its place.
struct Found<'a, 'm> {
    opened: &'a lunarlight_codegen::Opened<'m>,
    held: Opened,
}

/// `at` and then `more`.
fn within(at: &[String], more: &[&str]) -> Vec<String> {
    let more = more.iter().map(|part| (*part).to_owned());
    at.iter().cloned().chain(more).collect()
}

impl Found<'_, '_> {
    /// Finds what of `shape`, at `at`, is opened, and of what it holds.
    fn shape(&mut self, shape: &Shape, at: &[String]) {
        if let Some(known) = self.opened.known(shape) {
            self.held.unions.push((at.to_vec(), known.to_vec()));
        }
        match shape {
            Shape::Struct(fields) => self.fields(fields, at),
            Shape::Tagged(tagged) => {
                for variant in &tagged.variants {
                    self.fields(&variant.fields, &within(at, &["variant", &variant.value]));
                }
            }
            Shape::Untagged(options) => {
                for (place, option) in options.iter().enumerate() {
                    self.ty(option, &within(at, &["option", &place.to_string()]));
                }
            }
            // A shape the crate reads and this class does not know has no
            // place of its own to name.
            _ => {
                if let Shape::Alias(ty) = shape {
                    self.ty(ty, at);
                }
            }
        }
    }

    /// Finds what the fields of `fields`, at `at`, hold that is opened.
    fn fields(&mut self, fields: &Struct, at: &[String]) {
        for field in &fields.fields {
            self.ty(&field.ty, &within(at, &["field", &field.name]));
        }
        if let Rest::Typed(ty) = &fields.rest {
            self.ty(ty, &within(at, &["rest"]));
        }
    }

    /// Finds what of `ty`, at `at`, is opened, and of what it holds.
    fn ty(&mut self, ty: &Type, at: &[String]) {
        match ty {
            Type::Enum(_) => {
                if self.opened.holds_any(ty) {
                    self.held.open.push(at.to_vec());
                }
            }
            Type::List(item) => self.ty(item, &within(at, &["item"])),
            Type::Tuple(items) => {
                for (place, item) in items.iter().enumerate() {
                    self.ty(item, &within(at, &["element", &place.to_string()]));
                }
            }
            Type::Map(value) => self.ty(value, &within(at, &["value"])),
            Type::Nullable(inner) => self.ty(inner, &within(at, &["inner"])),
            // Where it is in the schema is where what it marks is.
            Type::Secret(inner) => self.ty(inner, at),
            Type::Inline(shape) => self.shape(shape, at),
            // Nothing else holds a closed set of strings or a union.
            _ => {}
        }
    }
}
