//! A YAML file, edited a value at a time with every other byte as it was.

use std::fmt;

use crate::edit::{Adds, Tree, added_item, edited, index, removed_item};
use crate::{Document, Error, Kind, Node, Options, Value, read};

/// A YAML file: its text, and the document it holds, edited one edit after
/// another, each made on the file as the ones before it left it.
///
/// The file is read once, and the document is kept between edits, so an
/// edit reads only the text it writes, once, to hold it to the bounds and
/// to the old one: an edit that would change any other value is refused
/// as [`Kind::Layout`]. A refused edit leaves the file as it was.
///
/// A path is a list of steps. A step names a key of a mapping, or, where
/// the value is a sequence, the item at an index written in decimal
/// digits, from 0, without a leading zero. The empty path names the
/// document's own value.
///
/// [`set`](Self::set) writes over a scalar the file has, [`put`](Self::put)
/// does so with the keys on the way that a block mapping does not have
/// added, and [`put_at`](Self::put_at) adds them before a member it names.
/// [`push`](Self::push) and [`insert_at`](Self::insert_at) add an item to a
/// sequence, and [`remove_at`](Self::remove_at) takes one out. Each writes a
/// [`Scalar`](crate::Scalar), or a [`Tree`] of them. What is written follows
/// the text, as [the crate says](crate#editing).
///
/// ```
/// use lunarlight_yaml::{Options, Scalar, Yaml};
///
/// let text = "# Where the service is reached.\nservice:\n  url: http://a:80 # inside\n";
/// let mut yaml = Yaml::read(text, &Options::new())?;
/// yaml.set(&["service", "url"], Scalar::Text("http://b:80"))?;
/// yaml.put(&["service", "port"], Scalar::Integer(80))?;
/// assert_eq!(
///     yaml.text(),
///     "# Where the service is reached.\nservice:\n  url: http://b:80 # inside\n  port: 80\n"
/// );
/// assert_eq!(yaml.get(&["service", "port"]).and_then(|port| port.as_i64()), Some(80));
/// assert_eq!(yaml.original(), text);
/// # Ok::<(), lunarlight_yaml::Error>(())
/// ```
#[derive(Clone)]
pub struct Yaml {
    original: String,
    text: String,
    /// None for a text that holds no document, which only a key put gives
    /// one.
    document: Option<Document>,
    options: Options,
}

impl fmt::Debug for Yaml {
    /// How many values it holds, and not what they say: a file may hold a
    /// credential.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Yaml")
            .field("values", &self.document.as_ref().map_or(0, Document::len))
            .finish_non_exhaustive()
    }
}

impl PartialEq for Yaml {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text && self.options == other.options
    }
}

impl Eq for Yaml {}

impl Yaml {
    /// The YAML file `text`, read within `options` as [`read`] reads it,
    /// and edited within them. A text that holds no document, such as one
    /// of comments alone, is taken: a key [`put`](Self::put) into it makes
    /// its document, and every other edit refuses it as [`Kind::Empty`].
    ///
    /// # Errors
    ///
    /// Whatever [`read`] refuses the text for, but [`Kind::Empty`].
    pub fn read(text: &str, options: &Options) -> Result<Self, Error> {
        let document = match read(text, options) {
            Ok(document) => Some(document),
            Err(error) if error.reason() == Kind::Empty => None,
            Err(error) => return Err(error),
        };
        Ok(Self {
            original: text.to_owned(),
            text: text.to_owned(),
            document,
            options: *options,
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

    /// The document the file holds as it is, and none for a file that
    /// holds none.
    #[must_use]
    pub const fn document(&self) -> Option<&Document> {
        self.document.as_ref()
    }

    /// The value at `path`, through aliases as through any value, and none
    /// where the path names nothing or the file holds no document.
    #[must_use]
    pub fn get<S: AsRef<str>>(&self, path: &[S]) -> Option<Node<'_>> {
        let root = self.document.as_ref()?.root();
        path.iter().try_fold(root, |node, step| {
            let step = step.as_ref();
            match node.value() {
                Value::Sequence(items) => items.get(index(step)?),
                _ => node.get(step),
            }
        })
    }

    /// Writes the scalar `path` names as `value`, in the style the old one
    /// was written in where that style holds it, and leaves a value that
    /// already says what `value` does as it is.
    ///
    /// A sequence or a mapping is written over it as a block, below its key
    /// or after its `-`, or in brackets where the scalar stands in some. A
    /// comment beside the scalar stays where it is.
    ///
    /// ```
    /// use lunarlight_yaml::{Options, Scalar, Tree, Yaml};
    ///
    /// let mut yaml = Yaml::read("keys: none # for now\nport: 80\n", &Options::new())?;
    /// yaml.set(&["keys"], Tree::Sequence(vec![Scalar::Text("a").into()]))?;
    /// assert_eq!(yaml.text(), "keys: # for now\n  - a\nport: 80\n");
    /// # Ok::<(), lunarlight_yaml::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`Kind::Empty`] for a file that holds no document. [`Kind::NoPath`]
    /// where a key or an index on the path is not there,
    /// [`Kind::Mismatch`] where the path steps into a scalar, or names a
    /// sequence's item by what is no index, [`Kind::NotScalar`] where the
    /// path names a sequence or a mapping, and [`Kind::Shared`] where it
    /// reaches its value through an alias or an anchor, which would change
    /// other values with it. At the old value too, [`Kind::LongKey`] where a
    /// key of `value` would be written in more than 1024 characters, and
    /// [`Kind::Tag`] where a [`Scalar::Tagged`](crate::Scalar::Tagged) in it
    /// has a tag that is none, or the options take no tags. The bounds of the
    /// options over the text that would be written, and a mapping of `value`
    /// with a key twice, as [`read`] refuses them. [`Kind::Layout`] where the
    /// text that would be written says anything else but the new value, at
    /// the old value.
    pub fn set<'t, S: AsRef<str>>(
        &mut self,
        path: &[S],
        value: impl Into<Tree<'t>>,
    ) -> Result<(), Error> {
        self.held()?;
        self.placed(&steps(path), &value.into(), Adds::Nothing)
    }

    /// Writes the scalar `path` names as `value`, as [`set`](Self::set)
    /// writes it, and adds the keys on the way that a block mapping does not
    /// have, each as a mapping within the one before, in a line of its own
    /// after the mapping's last member, at the column of its keys. A file
    /// that holds no document is an empty mapping, and so is a null the path
    /// steps into, as the value of `a:` is where nothing is written after it.
    ///
    /// # Errors
    ///
    /// As [`set`](Self::set), but for a key that is not there, which is
    /// added, and for a file that holds no document, which is refused only
    /// for the empty path. [`Kind::Flow`] where the key would be added to a
    /// flow mapping, such as `{a: 1}`, and [`Kind::NoPath`] where an index
    /// is not there: no item is added to a sequence. [`Kind::TooDeep`]
    /// where the path has more steps than the depth of the options, before
    /// anything is written, at the end of the mapping the keys would be
    /// added to, and [`Kind::LongKey`] there where a key added would be
    /// written in more than 1024 characters, its quotes among them, which a
    /// reader takes for no key on its line. [`Kind::Layout`] there where
    /// the text that would be written says anything else but the keys
    /// added.
    pub fn put<'t, S: AsRef<str>>(
        &mut self,
        path: &[S],
        value: impl Into<Tree<'t>>,
    ) -> Result<(), Error> {
        self.added(path, &value.into(), Adds::Last)
    }

    /// Writes `value` at `path` as [`put`](Self::put) does, but for where the
    /// first key it adds goes: before the member at `index`, from 0, of the
    /// block mapping that lacks it, and above the comments right above that
    /// member. The number of its members is the place [`put`](Self::put)
    /// writes at. A key that is there is set where it stands, whatever
    /// `index` is.
    ///
    /// ```
    /// use lunarlight_yaml::{Options, Scalar, Yaml};
    ///
    /// let text = "name: web\n# What it listens on.\nport: 80\n";
    /// let mut yaml = Yaml::read(text, &Options::new())?;
    /// yaml.put_at(&["image"], 1, Scalar::Text("nginx"))?;
    /// assert_eq!(
    ///     yaml.text(),
    ///     "name: web\nimage: nginx\n# What it listens on.\nport: 80\n"
    /// );
    /// # Ok::<(), lunarlight_yaml::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// As [`put`](Self::put), and [`Kind::NoPath`] where `index` is past the
    /// mapping's members.
    pub fn put_at<'t, S: AsRef<str>>(
        &mut self,
        path: &[S],
        index: usize,
        value: impl Into<Tree<'t>>,
    ) -> Result<(), Error> {
        self.added(path, &value.into(), Adds::At(index))
    }

    /// Adds `value` as an item after the last of the sequence at `path`: a
    /// line of its own at the column of the others' `-`, or in the brackets
    /// they stand in. A null there, as the value of `hosts:` is where nothing
    /// is written after it, is made a sequence of the one item.
    ///
    /// ```
    /// use lunarlight_yaml::{Options, Scalar, Yaml};
    ///
    /// let text = "hosts:\n  - a # the first\n  # The one beside it.\n  - b\nport: 80\n";
    /// let mut yaml = Yaml::read(text, &Options::new())?;
    /// yaml.push(&["hosts"], Scalar::Text("c"))?;
    /// assert_eq!(yaml.text(), text.replace("  - b\n", "  - b\n  - c\n"));
    /// # Ok::<(), lunarlight_yaml::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`Kind::Empty`] for a file that holds no document. [`Kind::NoPath`]
    /// where a key or an index on the path is not there, [`Kind::Mismatch`]
    /// where the path steps into a scalar, names an item by what is no index
    /// or names what is no sequence and no null, and [`Kind::Shared`] where
    /// it reaches the sequence through an alias or an anchor. At the
    /// sequence, [`Kind::LongKey`] and [`Kind::Tag`] as
    /// [`set`](Self::set) says, and [`Kind::Layout`] where the item cannot be
    /// written there with every other value as it is.
    /// The bounds of the options over the text that would be written, as
    /// [`read`] refuses it.
    pub fn push<'t, S: AsRef<str>>(
        &mut self,
        path: &[S],
        value: impl Into<Tree<'t>>,
    ) -> Result<(), Error> {
        self.held()?;
        let written = added_item(&self.text, &steps(path), None, value.into(), &self.options)?;
        self.made(written);
        Ok(())
    }

    /// Adds `value` to the sequence at `path` as its item at `index`, from
    /// 0, before the one that has it. The number of its items is the index
    /// after its last.
    ///
    /// # Errors
    ///
    /// As [`push`](Self::push), and [`Kind::NoPath`] where `index` is past
    /// the sequence's end.
    pub fn insert_at<'t, S: AsRef<str>>(
        &mut self,
        path: &[S],
        index: usize,
        value: impl Into<Tree<'t>>,
    ) -> Result<(), Error> {
        self.held()?;
        let steps = steps(path);
        let written = added_item(&self.text, &steps, Some(index), value.into(), &self.options)?;
        self.made(written);
        Ok(())
    }

    /// Takes out the item at `index`, from 0, of the sequence at `path`,
    /// whatever the item is: its own lines, and a comment at the end of the
    /// last of them. Every other comment stays, and `[]` is left of a block
    /// sequence whose last item goes.
    ///
    /// ```
    /// use lunarlight_yaml::{Options, Yaml};
    ///
    /// let mut yaml = Yaml::read("hosts:\n  # Kept.\n  - a\n  - b\n", &Options::new())?;
    /// yaml.remove_at(&["hosts"], 0)?;
    /// assert_eq!(yaml.text(), "hosts:\n  # Kept.\n  - b\n");
    /// yaml.remove_at(&["hosts"], 0)?;
    /// assert_eq!(yaml.text(), "hosts: []\n  # Kept.\n");
    /// # Ok::<(), lunarlight_yaml::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// As [`push`](Self::push), [`Kind::NoPath`] where the sequence has no
    /// such item, and [`Kind::Shared`] where the item holds an anchor, which
    /// an alias elsewhere may name.
    pub fn remove_at<S: AsRef<str>>(&mut self, path: &[S], index: usize) -> Result<(), Error> {
        self.held()?;
        let written = removed_item(&self.text, &steps(path), index, &self.options)?;
        self.made(written);
        Ok(())
    }

    /// Writes `value` at the path of `steps`, which the file has, or which
    /// has keys added as `adds` says.
    fn placed(&mut self, steps: &[&str], value: &Tree<'_>, adds: Adds) -> Result<(), Error> {
        let document = self.document.is_some();
        let written = edited(&self.text, document, steps, value, &self.options, adds)?;
        self.made(written);
        Ok(())
    }

    /// Writes `value` at `path` with the keys on the way added as `adds`
    /// says. A file that holds no document has no value of its own for the
    /// empty path to name.
    fn added<S: AsRef<str>>(
        &mut self,
        path: &[S],
        value: &Tree<'_>,
        adds: Adds,
    ) -> Result<(), Error> {
        if path.is_empty() {
            self.held()?;
        }
        self.placed(&steps(path), value, adds)
    }

    /// Refuses an edit of a file that holds no document as [`read`] refuses
    /// the file, at its end.
    fn held(&self) -> Result<(), Error> {
        match self.document {
            Some(_) => Ok(()),
            None => Err(Error::new(Kind::Empty, &self.text, self.text.len())),
        }
    }

    /// Takes in the text an edit wrote, and the document it reads as.
    fn made(&mut self, (text, document): (String, Document)) {
        self.text = text;
        self.document = Some(document);
    }
}

/// The steps of `path`, as text.
fn steps<S: AsRef<str>>(path: &[S]) -> Vec<&str> {
    path.iter().map(AsRef::as_ref).collect()
}

#[cfg(test)]
mod tests;
