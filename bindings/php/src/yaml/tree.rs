//! `Lunarlight\Yaml\Tree`: a value an edit writes that is more than one
//! plain scalar, over the crate's `Tree`.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ClassRef, ZendHashTable, Zval};
use lunarlight_yaml::Scalar;

use crate::failure;
use crate::thrown::never_made;

/// How deep a value is built.
const MOST_DEPTH: usize = 256;

/// A value an `Edit` writes that is more than `null`, a bool, an int or a
/// string: a sequence or a mapping of values, or a text with a tag. In a
/// block a sequence and a mapping are lines of their own, and in brackets
/// they are written in some of their own. It may hold a credential, so a
/// dump shows nothing of it, and only its factories make one.
#[php_class]
#[php(name = "Lunarlight\\Yaml\\Tree")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Tree(Written);

#[php_impl]
impl Tree {
    /// How many sequences and mappings deep a value is built: more than a
    /// file kept by hand nests, and few enough that building one costs
    /// little.
    const MOST_DEPTH: i64 = 256;

    /// Refuses to make one: only its factories do (see `never_made`).
    ///
    /// # Errors
    ///
    /// Always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The sequence of `items`, each `null`, a bool, an int, a string or a
    /// `Tree`, in their order.
    ///
    /// # Errors
    ///
    /// A `TypeError` where an item is none of those, and a `ValueError`
    /// where one is a string that is not UTF-8, or the sequence nests deeper
    /// than `MOST_DEPTH`.
    #[php(sensitive(items))]
    pub fn sequence(items: &ZendHashTable) -> Result<Self, PhpException> {
        let items = items.values().map(Written::read);
        within(Written::Sequence(items.collect::<Result<_, _>>()?))
    }

    /// The mapping of `entries`, each a list of a key and its value, which
    /// is what an item of `sequence()` may be, in their order. An array of
    /// PHP makes an int of a key that is a whole number, and holds no key
    /// twice, so the keys are not its own.
    ///
    /// # Errors
    ///
    /// A `TypeError` where an entry is no such list, and a `ValueError` as
    /// `sequence()` throws one.
    #[php(sensitive(entries))]
    pub fn mapping(entries: &ZendHashTable) -> Result<Self, PhpException> {
        let entries = entries.values().map(entry);
        within(Written::Mapping(entries.collect::<Result<_, _>>()?))
    }

    /// The text `text` with the tag `tag`, as it is written, with its `!`:
    /// `Tree::tagged('!secret', 'db_password')` is `!secret db_password`. An
    /// edit writes one only where its `Options` take tags.
    #[php(sensitive(text))]
    pub fn tagged(tag: &str, text: &str) -> Self {
        Self(Written::Tagged(tag.to_owned(), text.to_owned()))
    }
}

/// A value an edit writes, held for as long as PHP holds it.
#[derive(Clone)]
pub(super) enum Written {
    Null,
    Bool(bool),
    Integer(i64),
    Text(String),
    Tagged(String, String),
    Sequence(Vec<Self>),
    Mapping(Vec<(String, Self)>),
}

impl Written {
    /// `value` as an edit writes it.
    ///
    /// # Errors
    ///
    /// A `TypeError` where it is no null, bool, int, string or `Tree`, and a
    /// `ValueError` where it is a string that is not UTF-8.
    pub(super) fn read(value: &Zval) -> Result<Self, PhpException> {
        if value.is_null() {
            return Ok(Self::Null);
        }
        if let Some(flag) = value.bool() {
            return Ok(Self::Bool(flag));
        }
        if let Some(integer) = value.long() {
            return Ok(Self::Integer(integer));
        }
        if let Some(tree) = value.extract::<ClassRef<Tree>>() {
            return Ok(tree.0.clone());
        }
        let text = value.zend_str().ok_or_else(|| {
            failure::type_error(
                "a value is null, a bool, an int, a string or a Lunarlight\\Yaml\\Tree",
            )
        })?;
        let text = text
            .as_str()
            .map_err(|_| failure::value_error("a value is UTF-8"))?;
        Ok(Self::Text(text.to_owned()))
    }

    /// The crate's value this is, which reads its texts from here. It nests
    /// no deeper than [`MOST_DEPTH`].
    pub(super) fn tree(&self) -> lunarlight_yaml::Tree<'_> {
        match self {
            Self::Null => Scalar::Null.into(),
            Self::Bool(flag) => Scalar::Bool(*flag).into(),
            Self::Integer(integer) => Scalar::Integer(*integer).into(),
            Self::Text(text) => Scalar::Text(text).into(),
            Self::Tagged(tag, text) => Scalar::Tagged { tag, text }.into(),
            Self::Sequence(items) => {
                lunarlight_yaml::Tree::Sequence(items.iter().map(Self::tree).collect())
            }
            Self::Mapping(entries) => {
                let entries = entries.iter().map(|(key, value)| (&**key, value.tree()));
                lunarlight_yaml::Tree::Mapping(entries.collect())
            }
        }
    }

    /// How many sequences and mappings it nests: none for a scalar, and one
    /// for a collection that holds no other.
    fn depth(&self) -> usize {
        match self {
            Self::Sequence(items) => 1 + items.iter().map(Self::depth).max().unwrap_or(0),
            Self::Mapping(entries) => {
                let depths = entries.iter().map(|(_, value)| value.depth());
                1 + depths.max().unwrap_or(0)
            }
            _ => 0,
        }
    }
}

/// The key and the value of `entry`, a list of the two.
///
/// # Errors
///
/// A `TypeError` where it is anything else, or the value is none an edit
/// writes, and a `ValueError` where a text in it is not UTF-8.
fn entry(entry: &Zval) -> Result<(String, Written), PhpException> {
    let pair = entry
        .array()
        .filter(|pair| pair.len() == 2)
        .and_then(|pair| Some((pair.get_index(0)?.zend_str()?, pair.get_index(1)?)));
    let (key, value) =
        pair.ok_or_else(|| failure::type_error("an entry is a list of a key and its value"))?;
    let key = key
        .as_str()
        .map_err(|_| failure::value_error("a key is UTF-8"))?;
    Ok((key.to_owned(), Written::read(value)?))
}

/// `value`, where it nests no deeper than [`MOST_DEPTH`].
///
/// A value is built a level at a time, each over a copy of those within it,
/// so a deeper one is refused as it is built, before it costs time that
/// grows with the square of its depth or uses up the stack.
///
/// # Errors
///
/// A `ValueError` where it nests deeper.
fn within(value: Written) -> Result<Tree, PhpException> {
    if value.depth() > MOST_DEPTH {
        return Err(failure::value_error(format!(
            "a value nests at most {MOST_DEPTH} sequences and mappings deep"
        )));
    }
    Ok(Tree(value))
}
