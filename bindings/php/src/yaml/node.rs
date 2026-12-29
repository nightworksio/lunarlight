//! `Lunarlight\Yaml\Document`, and its `Node`s, `Sequence`s, `Mapping`s
//! and `Key`s, each over the document the crate read.
//!
//! The crate lends a value of a document for as long as the document is
//! held, and PHP holds a value for as long as it likes. So each object
//! here shares the document, and is the steps from its own value to the
//! one it is: a value is found again by them, a mapping's by its key,
//! halving, and a sequence's by its index, as the crate finds one.

use std::sync::Arc;

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use ext_php_rs::zend::ce;
use lunarlight_yaml::Value;

use super::Style;
use crate::number::whole;
use crate::thrown::made_by_factories;

/// A step from a document's own value to one within it.
#[derive(Clone)]
enum Step {
    /// The value of a mapping's key.
    Key(Box<str>),
    /// A sequence's item, by its index from 0.
    Item(usize),
}

/// A value of a document, as PHP holds one: the document, shared, and the
/// steps to it from the document's own value. One of no document is what
/// an object PHP makes with no constructor holds, which PHP never makes of
/// a final class of an extension.
#[derive(Clone, Default)]
struct Place {
    document: Option<Arc<lunarlight_yaml::Document>>,
    steps: Vec<Step>,
}

impl Place {
    /// The value, found again by its steps.
    fn found(&self) -> Option<lunarlight_yaml::Node<'_>> {
        let root = self
            .document
            .as_deref()
            .map(lunarlight_yaml::Document::root)?;
        self.steps.iter().try_fold(root, |node, step| match step {
            Step::Key(name) => node.get(name),
            Step::Item(index) => node.item(*index),
        })
    }

    /// The value `step` takes from this one.
    fn then(&self, step: Step) -> Self {
        let mut steps = self.steps.clone();
        steps.push(step);
        Self {
            document: self.document.clone(),
            steps,
        }
    }
}

/// One YAML document, read: its own value, and how many values are
/// written in it. An alias writes none, and neither does a key.
#[php_class]
#[php(name = "Lunarlight\\Yaml\\Document")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(implements(ce = ce::countable, stub = "\\Countable"))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Document(Place);

impl Document {
    /// The document the crate read.
    pub(super) fn of(document: lunarlight_yaml::Document) -> Self {
        Self(Place {
            document: Some(Arc::new(document)),
            steps: Vec::new(),
        })
    }
}

#[php_impl]
impl Document {
    /// The document's own value.
    pub fn root(&self) -> Node {
        Node(self.0.clone())
    }

    /// How many values are written in the document.
    pub fn count(&self) -> i64 {
        whole(
            self.0
                .document
                .as_deref()
                .map_or(0, lunarlight_yaml::Document::len),
        )
    }
}

/// A value of a document, and where it starts. What it says is behind its
/// methods, as a document may hold a credential.
#[php_class]
#[php(name = "Lunarlight\\Yaml\\Node")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Node(Place);

impl Node {
    /// The value at `path` of the document `file` holds as it is, as the
    /// file finds it, through aliases as through any value: each step an
    /// item where the value before it is a sequence, and a key otherwise.
    pub(super) fn in_file(file: &lunarlight_yaml::Yaml, path: &[&str]) -> Option<Self> {
        file.get(path)?;
        let steps = path.iter().enumerate().map(|(depth, step)| {
            let before = file.get(path.get(..depth)?)?;
            Some(match before.value() {
                // The file found an item there, by an index it reads.
                Value::Sequence(_) => Step::Item(step.parse().ok()?),
                _ => Step::Key((*step).into()),
            })
        });
        Some(Self(Place {
            document: Some(Arc::new(file.document()?.clone())),
            steps: steps.collect::<Option<_>>()?,
        }))
    }
}

#[php_impl]
impl Node {
    /// The kind of the value: `null`, `bool`, `integer`, `float`,
    /// `string`, `sequence` or `mapping`.
    #[php(getter)]
    pub fn get_kind(&self) -> &'static str {
        self.0.found().map_or("null", |node| node.value().kind())
    }

    /// Where the value starts, in bytes from the start of the text: at its
    /// anchor where it has one, at its quote or its block mark, and for a
    /// block collection where its first item or key is marked. A value an
    /// alias names is where its anchor is, wherever the alias is.
    #[php(getter)]
    pub fn get_at(&self) -> i64 {
        whole(self.0.found().map_or(0, lunarlight_yaml::Node::at))
    }

    /// The tag the value is written with, as it is written, where the
    /// options take tags: only a scalar has one, and it is then text.
    #[php(getter)]
    pub fn get_tag(&self) -> Option<String> {
        self.0
            .found()
            .and_then(lunarlight_yaml::Node::tag)
            .map(str::to_owned)
    }

    /// How a text value is written: plainly, in quotes or as a block.
    /// `null` for any other value.
    #[php(getter)]
    pub fn get_style(&self) -> Option<Style> {
        self.0
            .found()
            .and_then(lunarlight_yaml::Node::style)
            .and_then(Style::of)
    }

    /// What the value is: `null`, a bool, an int, a float, a string, a
    /// `Sequence` or a `Mapping`. A scalar written without quotes is what
    /// the core schema of YAML 1.2 says it is; one written in quotes or as
    /// a block is text.
    ///
    /// # Errors
    ///
    /// None in practice: memory for a string or an object.
    pub fn value(&self) -> Result<Zval, PhpException> {
        let value = self
            .0
            .found()
            .map_or(Value::Null, lunarlight_yaml::Node::value);
        let made = match value {
            Value::Null => Ok(Zval::new()),
            Value::Bool(value) => value.into_zval(false),
            Value::Integer(value) => value.into_zval(false),
            Value::Float(value) => value.into_zval(false),
            Value::String(text) => text.into_zval(false),
            Value::Sequence(sequence) => Sequence {
                place: self.0.clone(),
                items: sequence.len(),
            }
            .into_zval(false),
            Value::Mapping(mapping) => Mapping {
                place: self.0.clone(),
                keys: mapping
                    .members()
                    .map(|(key, _)| (key.name().into(), key.at()))
                    .collect(),
            }
            .into_zval(false),
        };
        made.map_err(PhpException::from)
    }

    /// Where the value's own text starts in `text`, the text the document
    /// was read from: past its anchor, its tag and what stands between
    /// them and it. Any value but text is at `$at`. A text that is not
    /// UTF-8 is read with U+FFFD for what is not.
    #[php(sensitive(text))]
    pub fn text_at(&self, text: BinarySlice<u8>) -> i64 {
        let text = String::from_utf8_lossy(text.into());
        whole(self.0.found().map_or(0, |node| node.text_at(&text)))
    }

    /// Whether the value is a null.
    pub fn is_null(&self) -> bool {
        self.0.found().is_none_or(lunarlight_yaml::Node::is_null)
    }

    /// The boolean, where the value is one.
    pub fn as_bool(&self) -> Option<bool> {
        self.0.found().and_then(lunarlight_yaml::Node::as_bool)
    }

    /// The integer, where the value is one: a float is none, whatever it
    /// says.
    pub fn as_int(&self) -> Option<i64> {
        self.0.found().and_then(lunarlight_yaml::Node::as_i64)
    }

    /// The float, where the value is one: an integer is none.
    pub fn as_float(&self) -> Option<f64> {
        self.0.found().and_then(lunarlight_yaml::Node::as_f64)
    }

    /// The text, where the value is text: a number or a boolean is none.
    pub fn as_string(&self) -> Option<String> {
        self.0
            .found()
            .and_then(lunarlight_yaml::Node::as_str)
            .map(str::to_owned)
    }

    /// The value of the key `name`, where this is a mapping that has it.
    #[php(sensitive(name))]
    pub fn get(&self, name: &str) -> Option<Node> {
        let found = self.0.found().and_then(|node| node.get(name));
        found.map(|_| Self(self.0.then(Step::Key(name.into()))))
    }

    /// The item at `index`, from 0, where this is a sequence that has it.
    pub fn item(&self, index: i64) -> Option<Node> {
        let index = usize::try_from(index).ok()?;
        let found = self.0.found().and_then(|node| node.item(index));
        found.map(|_| Self(self.0.then(Step::Item(index))))
    }
}

/// The items of a sequence, in the order they are written.
#[php_class]
#[php(name = "Lunarlight\\Yaml\\Sequence")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(implements(ce = ce::countable, stub = "\\Countable"))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Sequence {
    place: Place,
    items: usize,
}

#[php_impl]
impl Sequence {
    /// How many items it has.
    pub fn count(&self) -> i64 {
        whole(self.items)
    }

    /// The item at `index`, from 0, where it has one.
    pub fn get(&self, index: i64) -> Option<Node> {
        Node(self.place.clone()).item(index)
    }

    /// Every item, in the order they are written.
    pub fn items(&self) -> Vec<Node> {
        let items = 0..self.items;
        items
            .map(|index| Node(self.place.then(Step::Item(index))))
            .collect()
    }
}

/// The members of a mapping, each a key and its value, in the order they
/// are written. No mapping has a key twice.
#[php_class]
#[php(name = "Lunarlight\\Yaml\\Mapping")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(implements(ce = ce::countable, stub = "\\Countable"))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Mapping {
    place: Place,
    /// Each key and where it starts, in the order they are written.
    keys: Vec<(Box<str>, usize)>,
}

#[php_impl]
impl Mapping {
    /// How many members it has.
    pub fn count(&self) -> i64 {
        whole(self.keys.len())
    }

    /// The value of the key `name`, found by halving the keys, however
    /// many the mapping has.
    #[php(sensitive(name))]
    pub fn get(&self, name: &str) -> Option<Node> {
        Node(self.place.clone()).get(name)
    }

    /// Every member, in the order they are written: its key and its value,
    /// `[Key, Node]`.
    ///
    /// # Errors
    ///
    /// None in practice: memory for an array.
    pub fn members(&self) -> Result<Vec<Zval>, PhpException> {
        let members = self.keys.iter().map(|(name, at)| {
            let value = Node(self.place.then(Step::Key(name.clone())));
            let mut member = ZendHashTable::new();
            member.push(Key {
                name: name.clone(),
                at: *at,
            })?;
            member.push(value)?;
            member.into_zval(false)
        });
        members
            .collect::<Result<_, _>>()
            .map_err(PhpException::from)
    }
}

/// A key of a mapping: text, what its scalar says, however it is written.
/// What it says is behind `name()`, as a key may hold a credential.
#[php_class]
#[php(name = "Lunarlight\\Yaml\\Key")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Key {
    name: Box<str>,
    at: usize,
}

#[php_impl]
impl Key {
    /// Where the key starts, in bytes from the start of the text.
    #[php(getter)]
    pub fn get_at(&self) -> i64 {
        whole(self.at)
    }

    /// What the key says.
    pub fn name(&self) -> String {
        self.name.to_string()
    }
}
