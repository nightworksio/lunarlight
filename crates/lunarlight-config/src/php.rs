//! A PHP file that returns an array, as a framework's settings and its
//! translations are written: read, and edited a value at a time with every
//! other byte as it was.
//!
//! The file is never run. Its array is read as PHP reads it, each element
//! a string that says a text, an array, or any other expression, which is
//! kept as it is written: a call, a constant, a number, `true`, a string
//! PHP works out a part of. Such a value can be stepped past, taken out or
//! written over, and is never read as text.
//!
//! A key is a step of a path as PHP reads it: a string, or an integer in
//! decimal, so that `'7'` and `7` are one key and `'07'` is another. An
//! element written with no key has the one PHP gives it, as PHP 8.3 does.
//! Where a key is written twice, PHP keeps the last, and so does each edit.
//!
//! A change rewrites the bytes it is about and keeps the rest: a string's
//! quotes and the escapes of what did not change, `[]` or `array()`, the
//! `=>` of an array aligned in a column, a comma after the last element or
//! none, and the comments above an element, which are taken out with it.

use std::fmt;

use lunarlight_said::Message;

use crate::lined::lines;
use crate::messages;
use crate::path::steps;
use crate::{Error, Limits};

mod edit;
mod layout;
mod literal;
mod read;
mod scan;
mod write;

use read::{Array, Node};

/// How deep arrays may be nested in one another, and code within strings
/// within code, before the file is refused: deeper than a file of settings
/// goes, and shallow enough that nothing is held for each level that a
/// file of nothing but brackets could make many of.
pub const MOST_DEPTH: usize = 80;

/// Why [`Php`] refuses a file, or a value to write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Reason {
    /// The file is not PHP as this reader reads it: a string, a comment,
    /// a heredoc or a bracket that nothing closes, a bracket that closes
    /// another's, an element or a key that is nothing, or an element of an
    /// array followed by what is neither a comma nor its closing bracket.
    Refused,
    /// The file returns no array that is written in it: it has no `<?php`,
    /// no `return` outside every bracket, or it returns something else.
    NoArray,
    /// A value to write is an [`Expression`](Value::Expression), which is
    /// only ever kept as the file writes it.
    Expression,
}

impl Reason {
    /// The reason's name, in `snake_case`: what a caller logs and matches
    /// on, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Refused => "php",
            Self::NoArray => "php_no_array",
            Self::Expression => "php_expression",
        }
    }
}

impl Reason {
    pub(crate) const fn message(self) -> Message<'static> {
        match self {
            Self::Refused => messages::php_refused(),
            Self::NoArray => messages::php_no_array(),
            Self::Expression => messages::php_expression(),
        }
    }
}

lunarlight_said::says!(Reason);

/// A value of a PHP file's array.
#[derive(Clone, PartialEq, Eq)]
pub enum Value {
    /// A string, in single or in double quotes, that says this text.
    Text(String),
    /// An array, each element with its key, in the order PHP holds them.
    ///
    /// A key is `None` where PHP gives it one: read, where that key is not
    /// known before the file runs, as after a spread; written, the element
    /// is written with no key. An array whose keys are `0`, `1` and so on
    /// in order is written with none, as a list.
    Array(Vec<(Option<String>, Value)>),
    /// Any other expression, kept as the file writes it.
    Expression,
}

impl Value {
    /// Refuses a value whose arrays nest past [`MOST_DEPTH`], an array in
    /// no other one deep: no file may hold it, and every edit refuses it
    /// so.
    ///
    /// A program that builds a value a level at a time asks it at each, so
    /// that what it builds stays within the depth: copying a value, and
    /// dropping it, take a call for each level, and a value deep enough
    /// would use up the stack first. The arrays are counted on a stack of
    /// their own and never past the bound, so no value is too deep to ask.
    ///
    /// # Errors
    ///
    /// [`Kind::TooDeep`](crate::Kind::TooDeep) with [`MOST_DEPTH`], at no
    /// place and about no setting, as an edit of the file's own array
    /// refuses it.
    ///
    /// ```
    /// use lunarlight_config::php::{MOST_DEPTH, Value};
    /// use lunarlight_config::Kind;
    ///
    /// let mut value = Value::Text("v".to_owned());
    /// for _ in 0..MOST_DEPTH {
    ///     value = Value::Array(vec![(None, value)]);
    /// }
    /// assert!(value.within_depth().is_ok());
    /// let deeper = Value::Array(vec![(None, value)]);
    /// assert_eq!(deeper.within_depth().unwrap_err().reason(), Kind::TooDeep { limit: MOST_DEPTH });
    /// ```
    pub fn within_depth(&self) -> Result<(), Error> {
        edit::Edit::within(0, self, &[])
    }
}

impl fmt::Debug for Value {
    /// Which kind of value it is, and not what it says: a setting may be a
    /// credential.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Text(_) => "Text",
            Self::Array(_) => "Array",
            Self::Expression => "Expression",
        })
    }
}

/// A PHP file that returns an array, read, and edited a value at a time.
///
/// Its edits are those of [`Toml`](crate::Toml) and mean what they mean
/// there: `set` a value the file has, `put` one with the arrays on the way
/// added, `insert` a key an array lacks, `insert_at` an index among its
/// elements, `remove` and `rename`.
///
/// A text written over a string keeps its quotes, and the start and the
/// end of what it writes that say the same; any other is written in the
/// quotes most of the file's strings are in, single where as many are in
/// each, or in double quotes where it holds a control character but the
/// tab. A key is written as an integer where PHP reads it as one. An array
/// is written as the array it goes into is, `[]` or `array()`, on lines of
/// their own where that array's elements are, and on one line otherwise.
///
/// An edit reads the whole file again, within its limits, so that the place
/// of everything after it is right. Each takes as long as [`read`](Self::read)
/// does, however little it changes.
#[derive(Clone, PartialEq, Eq)]
pub struct Php {
    original: String,
    text: String,
    root: Array,
    limits: Limits,
}

impl fmt::Debug for Php {
    /// How many elements its array has, and not what they say.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Php")
            .field("elements", &self.root.items.len())
            .finish_non_exhaustive()
    }
}

impl Php {
    /// The PHP file `text`.
    ///
    /// # Errors
    ///
    /// [`Kind::TooLarge`](crate::Kind::TooLarge) and [`Kind::TooManyLines`](crate::Kind::TooManyLines) for a file past
    /// `limits`, and a [`Kind::Php`](crate::Kind::Php) for one that is refused, at the byte
    /// the reader stops at: [`Reason::NoArray`] where it returns no array
    /// written in it and [`Reason::Refused`] where it is not PHP; and
    /// [`Kind::TooDeep`](crate::Kind::TooDeep) for one nested past
    /// [`MOST_DEPTH`], at the bracket or the string one level too deep.
    pub fn read(text: &str, limits: Limits) -> Result<Self, Error> {
        Ok(Self {
            root: root(text, limits)?,
            original: text.to_owned(),
            text: text.to_owned(),
            limits,
        })
    }

    /// The file as it is: as it was read, with every change made since.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The file as it was read, before any change.
    #[must_use]
    pub fn original(&self) -> &str {
        &self.original
    }

    /// The value at `path`, the array the file returns for the empty path.
    /// Nothing where the path names nothing, or steps into a value that is
    /// no array.
    #[must_use]
    pub fn get<S: AsRef<str>>(&self, path: &[S]) -> Option<Value> {
        match path.split_last() {
            None => Some(value(&self.root)),
            Some((last, before)) => {
                let array = self.array(before)?;
                Some(node_value(&array.get(last.as_ref())?.1.value))
            }
        }
    }

    /// The array at `steps`, where they name one.
    fn array<S: AsRef<str>>(&self, steps: &[S]) -> Option<&Array> {
        let mut array = &self.root;
        for step in steps {
            let (_, item) = array.get(step.as_ref())?;
            let Node::Array(inner) = &item.value else {
                return None;
            };
            array = inner;
        }
        Some(array)
    }

    /// Sets the value at `path`, which the file has, to `value`, as
    /// [`Php`] writes one. A value the same as the one there changes
    /// nothing.
    ///
    /// # Errors
    ///
    /// [`Kind::NoPath`](crate::Kind::NoPath) where the file has no value at `path`, the empty
    /// path among them, at the first byte of the array the path stops in;
    /// [`Kind::Mismatch`](crate::Kind::Mismatch) where it steps into a value that is no array, at
    /// that value. [`Reason::Expression`] for a value that holds an
    /// expression, [`Kind::TooDeep`](crate::Kind::TooDeep) at no place for one whose arrays
    /// go past [`MOST_DEPTH`] with one for each step of the path, and the
    /// bounds of the limits the file was read within over the file it
    /// would make.
    pub fn set<S: AsRef<str>>(&mut self, path: &[S], value: &Value) -> Result<(), Error> {
        let text = self.edit().set(&steps(path), value)?;
        self.made(text, path)
    }

    /// Sets the value at `path` as [`set`](Self::set) does, and adds the
    /// keys on the way that are missing, each an array of the next.
    ///
    /// # Errors
    ///
    /// As [`set`](Self::set), but for [`Kind::NoPath`](crate::Kind::NoPath), which only the
    /// empty path is.
    pub fn put<S: AsRef<str>>(&mut self, path: &[S], value: &Value) -> Result<(), Error> {
        let text = self.edit().put(&steps(path), value)?;
        self.made(text, path)
    }

    /// Adds the key `key` with `value` to the array at `path`, the one the
    /// file returns for the empty path, after its last element.
    ///
    /// # Errors
    ///
    /// As [`set`](Self::set) where the file has no array at `path`, and
    /// [`Kind::KeyExists`](crate::Kind::KeyExists) where that array has `key`, at the element
    /// that has it. A value is refused as there, `key` a step of its path.
    pub fn insert<S: AsRef<str>>(
        &mut self,
        path: &[S],
        key: &str,
        value: &Value,
    ) -> Result<(), Error> {
        let edit = self.edit();
        let text = edit.insert(&steps(path), None, key, value)?;
        self.made(text, path)
    }

    /// Adds the key `key` with `value` to the array at `path`, as
    /// [`insert`](Self::insert) does, at `index` among its elements in the
    /// order the file writes them: `0` for the first, and the number of
    /// elements for after the last. It is written before the comments
    /// above the element at `index`, which stay with that element.
    ///
    /// An element after it written with no key is given the key PHP gave
    /// it, where PHP would number it otherwise behind the new one:
    /// `['a', 'b']` with `2 => 'x'` added at `0` is `[2 => 'x', 0 => 'a', 1 => 'b']`,
    /// so that `1` still reads `'b'`.
    ///
    /// # Errors
    ///
    /// As [`insert`](Self::insert), and [`Kind::NoPath`](crate::Kind::NoPath) where `index` is
    /// past the last element, at the array.
    pub fn insert_at<S: AsRef<str>>(
        &mut self,
        path: &[S],
        index: usize,
        key: &str,
        value: &Value,
    ) -> Result<(), Error> {
        let edit = self.edit();
        let text = edit.insert(&steps(path), Some(index), key, value)?;
        self.made(text, path)
    }

    /// Takes out the element at `path`: the one PHP keeps, where the key is
    /// written twice, so that the one before it is what the key then reads.
    /// An element on lines of its own goes with those lines and the
    /// comments above it; one on a line with others, with the comma and
    /// the space that part it from them.
    ///
    /// An element written with no key is taken out of a list, which closes
    /// up behind it as PHP numbers it: `['a', 'b']` without `0` is
    /// `['b']`, which `0` reads. The elements after one written with a key
    /// keep the keys PHP gave them, written where PHP would number them
    /// otherwise: `[5 => 'a', 'b']` without `5` is `[6 => 'b']`.
    ///
    /// # Errors
    ///
    /// As [`set`](Self::set).
    pub fn remove<S: AsRef<str>>(&mut self, path: &[S]) -> Result<(), Error> {
        let text = self.edit().remove(&steps(path))?;
        self.made(text, path)
    }

    /// Gives the element at `path` the key `key`, written as its key is,
    /// in its quotes, and with its `=>` in the column of the array's
    /// others where they are aligned. An element written with no key is
    /// given one.
    ///
    /// An element after it written with no key is given the key PHP gave
    /// it, where PHP would number it otherwise: `['x', 'y']` with `0`
    /// renamed `k` is `['k' => 'x', 1 => 'y']`, so that `1` still reads
    /// `'y'`.
    ///
    /// # Errors
    ///
    /// As [`set`](Self::set), and [`Kind::KeyExists`](crate::Kind::KeyExists) where the array has
    /// `key` already, at the element that has it.
    pub fn rename<S: AsRef<str>>(&mut self, path: &[S], key: &str) -> Result<(), Error> {
        let text = self.edit().rename(&steps(path), key)?;
        self.made(text, path)
    }

    /// An edit of the file, which writes no further than its bytes: what
    /// passes them is refused once it is read back.
    fn edit(&self) -> edit::Edit<'_> {
        edit::Edit::new(&self.text, &self.root, self.limits.most_bytes())
    }

    /// Takes `text`, which an edit of the value at `path` made, as the
    /// file: read within the file's limits, so that a file an edit makes
    /// too large is refused, about the path.
    fn made<S: AsRef<str>>(&mut self, text: Option<String>, path: &[S]) -> Result<(), Error> {
        let Some(text) = text else {
            return Ok(());
        };
        self.root = root(&text, self.limits).map_err(|error| error.about(path))?;
        self.text = text;
        Ok(())
    }
}

/// The array the file `text` returns, read within `limits`.
fn root(text: &str, limits: Limits) -> Result<Array, Error> {
    lines(text, limits)?;
    read::read(text)
}

/// What `array` holds, as PHP holds it: a key written twice at the place
/// it is first written, with the value it is last given.
fn value(array: &Array) -> Value {
    let mut entries: Vec<(Option<String>, Value)> = Vec::new();
    let mut places = std::collections::HashMap::new();
    for item in &array.items {
        let held = node_value(&item.value);
        let place = item.name.as_ref().and_then(|name| places.get(name));
        if let Some(entry) = place.and_then(|&place| entries.get_mut::<usize>(place)) {
            entry.1 = held;
            continue;
        }
        if let Some(name) = &item.name {
            places.insert(name.clone(), entries.len());
        }
        entries.push((item.name.clone(), held));
    }
    Value::Array(entries)
}

/// What `node` holds.
fn node_value(node: &Node) -> Value {
    match node {
        Node::Text { said, .. } => Value::Text(said.clone()),
        Node::Array(array) => value(array),
        Node::Kept(_) => Value::Expression,
    }
}

#[cfg(test)]
mod tests;
