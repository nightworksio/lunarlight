//! `Lunarlight\Yaml\Edit`: a YAML file edited a value at a time, over the
//! crate's `Yaml`.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_yaml::{Error, Kind};

use super::tree::Written;
use super::{Document, Node, Options, YamlError, utf8};
use crate::failure;
use crate::number::count;
use crate::thrown::made_by_factories;

/// A YAML file, read once and edited one edit after another, each made on
/// the file as the ones before it left it, with every other byte of it as
/// it was, comments and blank lines among them, as the crate's `Yaml` edits
/// one. A path is a list of steps, each a key of a mapping or, where the
/// value is a sequence, an index in decimal digits from 0. A refused edit
/// leaves the file as it was. What the file says is behind its methods, as
/// a file may hold a credential, and only `read()` makes one.
///
/// The file is none in an object PHP makes with no constructor, which PHP
/// never makes of a final class of an extension: it holds no document.
#[php_class]
#[php(name = "Lunarlight\\Yaml\\Edit")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Edit(Option<lunarlight_yaml::Yaml>);

#[php_impl]
impl Edit {
    /// The YAML file `text`, read within `options`, or the reader's own, as
    /// `Yaml::read()` reads it, and edited within them. A text that holds
    /// no document, such as one of comments alone, is taken: a key `put()`
    /// into it makes its document.
    ///
    /// # Errors
    ///
    /// A `YamlError` for whatever `Yaml::read()` refuses the text for, but
    /// `Reason::Empty`.
    #[php(sensitive(text))]
    pub fn read(text: BinarySlice<u8>, options: Option<&Options>) -> Result<Self, PhpException> {
        let text = utf8(text.into())?;
        let file = lunarlight_yaml::Yaml::read(text, &Options::read(options));
        file.map(|file| Self(Some(file))).map_err(YamlError::thrown)
    }

    /// The file as it is: as it was read, with every change made since.
    pub fn text(&self) -> String {
        self.0
            .as_ref()
            .map_or_else(String::new, |file| file.text().to_owned())
    }

    /// The file as it was read, before any change.
    pub fn original(&self) -> String {
        self.0
            .as_ref()
            .map_or_else(String::new, |file| file.original().to_owned())
    }

    /// The document the file holds as it is, or `null` for a file that
    /// holds none.
    pub fn document(&self) -> Option<Document> {
        let document = self.0.as_ref()?.document()?;
        Some(Document::of(document.clone()))
    }

    /// The value at `path` of the document the file holds as it is, through
    /// aliases as through any value, or `null` where the path names nothing.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a step is no string, and a `ValueError` where one
    /// is not UTF-8.
    #[php(sensitive(path))]
    pub fn get(&self, path: &ZendHashTable) -> Result<Option<Node>, PhpException> {
        let steps = steps(path)?;
        Ok(self.0.as_ref().and_then(|file| Node::in_file(file, &steps)))
    }

    /// Writes the scalar `path` names as `value`, `null`, a bool, an int,
    /// a string or a `Tree`, in the style the old one was written in where
    /// that style holds it, a block after `|` or `>` among them. A string is
    /// quoted where the readers `Options::$quoting` names would read it as
    /// anything else. A sequence or a mapping is a block below the key, or
    /// stands in brackets where the scalar does, and the comment beside the
    /// scalar stays where it is.
    ///
    /// # Errors
    ///
    /// A `YamlError`: `Reason::Empty` for a file that holds no document;
    /// `Reason::NoPath` where a key or an index on the path is not there,
    /// `Reason::Mismatch` where it steps into a scalar or names an item by
    /// what is no index, `Reason::NotScalar` where it names a sequence or a
    /// mapping, and `Reason::Shared` where it reaches its value through an
    /// alias or an anchor; `Reason::LongKey` where a key of `value` would be
    /// written in more than 1024 characters, and `Reason::Tag` where a tag
    /// in it is none, or the options take no tags; the bounds over the text
    /// that would be written, and a mapping of `value` with a key twice;
    /// and `Reason::Layout` where that text says anything else but the new
    /// value. A `TypeError` where a step is no string, or `value` is none
    /// of those; a `ValueError` where a step or `value` is not UTF-8.
    #[php(sensitive(path, value))]
    pub fn set(&mut self, path: &ZendHashTable, value: &Zval) -> Result<(), PhpException> {
        let steps = steps(path)?;
        let written = Written::read(value)?;
        self.edited(|file| file.set(&steps, written.tree()))
    }

    /// Writes the scalar `path` names as `value`, as `set()` writes it, and
    /// adds the keys on the way that a block mapping does not have, each in
    /// a line of its own after the mapping's last member. A file that holds
    /// no document is an empty mapping, and so is a null the path steps
    /// into.
    ///
    /// # Errors
    ///
    /// As `set()`, but for a key that is not there, and for a file that
    /// holds no document, which is refused only for the empty path;
    /// `Reason::Flow` where the key would be added to a flow mapping,
    /// `Reason::NoPath` where an index is not there, and `Reason::LongKey`
    /// where a key added would be written in more than 1024 characters,
    /// which a reader takes for no key on its line.
    #[php(sensitive(path, value))]
    pub fn put(&mut self, path: &ZendHashTable, value: &Zval) -> Result<(), PhpException> {
        let steps = steps(path)?;
        let written = Written::read(value)?;
        self.edited(|file| file.put(&steps, written.tree()))
    }

    /// Writes `value` at `path` as `put()` does, but for where the first key
    /// it adds goes: before the member at `index`, from 0, of the block
    /// mapping that lacks it, above the comments right above that member. A
    /// key that is there is set where it stands.
    ///
    /// # Errors
    ///
    /// As `put()`, `Reason::NoPath` where `index` is past the mapping's
    /// members, and a `ValueError` where it is below zero.
    #[php(sensitive(path, value))]
    pub fn put_at(
        &mut self,
        path: &ZendHashTable,
        index: i64,
        value: &Zval,
    ) -> Result<(), PhpException> {
        let index = count(index, "an index")?;
        let steps = steps(path)?;
        let written = Written::read(value)?;
        self.edited(|file| file.put_at(&steps, index, written.tree()))
    }

    /// Adds `value` as an item after the last of the sequence at `path`, a
    /// line of its own or in the brackets the others stand in. A null there
    /// is made a sequence of the one item.
    ///
    /// # Errors
    ///
    /// As `set()`, but `Reason::Mismatch` where `path` names no sequence and
    /// no null,
    /// and `Reason::Layout` where the item cannot be written there with
    /// every other value as it is.
    #[php(sensitive(path, value))]
    pub fn push(&mut self, path: &ZendHashTable, value: &Zval) -> Result<(), PhpException> {
        let steps = steps(path)?;
        let written = Written::read(value)?;
        self.edited(|file| file.push(&steps, written.tree()))
    }

    /// Adds `value` to the sequence at `path` as its item at `index`, from
    /// 0, before the one that has it.
    ///
    /// # Errors
    ///
    /// As `push()`, `Reason::NoPath` where `index` is past the end, and a
    /// `ValueError` where it is below zero.
    #[php(sensitive(path, value))]
    pub fn insert_at(
        &mut self,
        path: &ZendHashTable,
        index: i64,
        value: &Zval,
    ) -> Result<(), PhpException> {
        let index = count(index, "an index")?;
        let steps = steps(path)?;
        let written = Written::read(value)?;
        self.edited(|file| file.insert_at(&steps, index, written.tree()))
    }

    /// Takes out the item at `index`, from 0, of the sequence at `path`,
    /// whatever it is. The comments around it stay.
    ///
    /// # Errors
    ///
    /// As `insertAt()`, and `Reason::Shared` where the item holds an
    /// anchor.
    #[php(sensitive(path))]
    pub fn remove_at(&mut self, path: &ZendHashTable, index: i64) -> Result<(), PhpException> {
        let index = count(index, "an index")?;
        let steps = steps(path)?;
        self.edited(|file| file.remove_at(&steps, index))
    }
}

impl Edit {
    /// Makes `edit` on the file.
    ///
    /// # Errors
    ///
    /// A `YamlError` of what the crate refuses the edit for, and of
    /// `Reason::Empty` for an object that holds no file.
    fn edited(
        &mut self,
        edit: impl FnOnce(&mut lunarlight_yaml::Yaml) -> Result<(), Error>,
    ) -> Result<(), PhpException> {
        let made = match self.0.as_mut() {
            Some(file) => edit(file),
            None => Err(Error::new(Kind::Empty, "", 0)),
        };
        made.map_err(YamlError::thrown)
    }
}

/// The steps of `path`, as text.
///
/// # Errors
///
/// A `TypeError` where a step is no string, and a `ValueError` where one is
/// not UTF-8.
fn steps(path: &ZendHashTable) -> Result<Vec<&str>, PhpException> {
    path.values()
        .map(|step| {
            let step = step
                .zend_str()
                .ok_or_else(|| failure::type_error("a step is a string"))?;
            step.as_str()
                .map_err(|_| failure::value_error("a step is UTF-8"))
        })
        .collect()
}
