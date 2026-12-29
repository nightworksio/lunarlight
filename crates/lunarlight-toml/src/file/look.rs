//! What a file writes at a path, for a caller that walks it: the keys of
//! a table, how many items an array holds, and where a value is written;
//! and whether each value it writes without quotes is spelt as TOML
//! spells one.

use std::ops::Range;

use super::{Toml, refused, steps};
use crate::document::{Refusal, Scalar, Shape};
use crate::{Error, Kind, Reason, spelt};

impl Toml {
    /// The keys of the table at `path`, in the order the file names them,
    /// the file's own for the empty path: a table a header opens, one
    /// dotted keys make and an inline table alike. Nothing where the path
    /// names no table, an array of tables among what is none: its items
    /// are tables, each at its index.
    ///
    /// With [`len`](Self::len) it walks a file whose values
    /// [`get`](Self::get) does not read whole, a float or a date among
    /// them: a step below a table is one of its keys, and a step below an
    /// array an index under its length.
    ///
    /// ```
    /// use lunarlight_toml::{Limits, Toml};
    ///
    /// let text = "title = \"a\"\n[hero]\nname = \"b\"\nsince = 1979-05-27\n";
    /// let file = Toml::read(text, Limits::new())?;
    /// assert_eq!(file.keys(&[] as &[&str]), Some(vec!["title".to_owned(), "hero".to_owned()]));
    /// assert_eq!(file.keys(&["hero"]), Some(vec!["name".to_owned(), "since".to_owned()]));
    /// assert_eq!(file.keys(&["title"]), None);
    /// # Ok::<(), lunarlight_toml::Error>(())
    /// ```
    #[must_use]
    pub fn keys<S: AsRef<str>>(&self, path: &[S]) -> Option<Vec<String>> {
        let node = self.document.walk(&steps(path)).found()?;
        self.document.table(node)?;
        let keys = self
            .document
            .members(node)
            .into_iter()
            .filter_map(|member| self.document.nodes.get(member))
            .map(|held| held.key.clone())
            .collect();
        Some(keys)
    }

    /// How many items the array or the array of tables at `path` holds.
    /// Nothing where the path names neither.
    ///
    /// ```
    /// use lunarlight_toml::{Limits, Toml};
    ///
    /// let file = Toml::read("ports = [80, 443]\n[[hooks]]\nid = \"a\"\n", Limits::new())?;
    /// assert_eq!(file.len(&["ports"]), Some(2));
    /// assert_eq!(file.len(&["hooks"]), Some(1));
    /// assert_eq!(file.len(&["hooks", "0"]), None);
    /// # Ok::<(), lunarlight_toml::Error>(())
    /// ```
    #[must_use]
    pub fn len<S: AsRef<str>>(&self, path: &[S]) -> Option<usize> {
        let node = self.document.walk(&steps(path)).found()?;
        match &self.document.nodes.get(node)?.shape {
            Shape::Array(items) | Shape::Tables(items) => Some(items.len()),
            Shape::Table(_) | Shape::Scalar(_) => None,
        }
    }

    /// Where the value at `path` is written, in bytes of
    /// [`text`](Self::text): a string with its quotes, an array with its
    /// brackets, an inline table with its braces, and any other value from
    /// its first byte to its last. They are the bytes [`set`](Self::set)
    /// writes a value over.
    ///
    /// A table a header opens or dotted keys make, an array of tables and
    /// an item of one are written by no one value: each answers the empty
    /// range at the first byte that names it, and the file's own table,
    /// the empty path, the one where the file starts. Nothing where the
    /// path names nothing.
    ///
    /// ```
    /// use lunarlight_toml::{Limits, Toml};
    ///
    /// let file = Toml::read("[hero]\nname = 'Kelp' # hers\n", Limits::new())?;
    /// assert_eq!(file.span(&["hero", "name"]), Some(14..20));
    /// assert_eq!(file.span(&["hero"]), Some(1..1));
    /// assert_eq!(file.span(&["hero", "age"]), None);
    /// # Ok::<(), lunarlight_toml::Error>(())
    /// ```
    #[must_use]
    pub fn span<S: AsRef<str>>(&self, path: &[S]) -> Option<Range<usize>> {
        let node = self.document.walk(&steps(path)).found()?;
        self.document.nodes.get(node).map(|held| held.value.clone())
    }

    /// Holds every value the file writes without quotes to how TOML spells
    /// one, as [`spelt`] reads it: a boolean, an integer, a float, a date
    /// or a time.
    ///
    /// [`read`](Self::read) leaves the spelling of such a value to the
    /// program the file is for, so that a file is edited whatever its
    /// numbers say. A caller that is that program, and takes the file as
    /// TOML whole, asks here once it is read.
    ///
    /// # Errors
    ///
    /// [`Reason::Refused`](crate::Reason::Refused) at the first byte of the
    /// first value that is spelt as none of them, about the setting there.
    ///
    /// ```
    /// use lunarlight_toml::{Limits, Toml};
    ///
    /// let file = Toml::read("port = 080\nsince = 1979-05-27\n", Limits::new())?;
    /// let error = file.spelling().unwrap_err();
    /// assert_eq!((error.kind(), error.at(), error.line()), ("toml", Some(7), Some(1)));
    /// assert!(Toml::read("since = 1979-05-27\n", Limits::new())?.spelling().is_ok());
    /// # Ok::<(), lunarlight_toml::Error>(())
    /// ```
    pub fn spelling(&self) -> Result<(), Error> {
        let bare = self
            .document
            .nodes
            .iter()
            .filter(|held| matches!(held.shape, Shape::Scalar(Scalar::Bare)));
        let misspelt = bare
            .filter(|held| self.text.get(held.value.clone()).and_then(spelt).is_none())
            .map(|held| held.value.start)
            .min();
        match misspelt {
            Some(at) => Err(refused(
                &self.text,
                Refusal {
                    kind: Kind::Refused(Reason::Refused),
                    at,
                },
            )),
            None => Ok(()),
        }
    }
}
