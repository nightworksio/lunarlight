//! A value an edit writes, and the pieces it is written and checked by.
//!
//! What an edit writes is taken apart into [`Piece`]s, one for each event
//! the text it writes reads as. The writer writes them in order, and the
//! check holds the events that are read back to them one for one, so what
//! is written and what is asked of it cannot come apart.

use super::{MOST_KEY_CHARS, Scalar, spell};
use crate::{Kind, Options};

/// A value an edit writes: a scalar, or a sequence or a mapping of values.
///
/// Every edit takes one, and a [`Scalar`] wherever a value is one scalar.
/// Where what it is written in is a block, a sequence and a mapping are
/// blocks, a line for each item and each key, and inside brackets or braces
/// they are written in some of their own. One that holds nothing is `[]` or
/// `{}` either way.
///
/// ```
/// use lunarlight_yaml::{Options, Scalar, Tree, Yaml};
///
/// let mut yaml = Yaml::read("disks:\n  - name: a # the first\n", &Options::new())?;
/// yaml.push(&["disks"], Tree::Mapping(vec![
///     ("name", Scalar::Text("b").into()),
///     ("parts", Tree::Sequence(vec![Scalar::Integer(1).into(), Scalar::Integer(2).into()])),
/// ]))?;
/// assert_eq!(
///     yaml.text(),
///     "disks:\n  - name: a # the first\n  - name: b\n    parts:\n      - 1\n      - 2\n"
/// );
/// # Ok::<(), lunarlight_yaml::Error>(())
/// ```
#[derive(Clone, PartialEq, Eq)]
pub enum Tree<'v> {
    /// One scalar.
    Scalar(Scalar<'v>),
    /// A sequence of its items, in their order.
    Sequence(Vec<Self>),
    /// A mapping of its keys to their values, in their order. One with a
    /// key twice is refused once it is read back, as any text with one is.
    Mapping(Vec<(&'v str, Self)>),
}

impl Tree<'_> {
    /// How deep a value is built by a host that builds one a level at a time,
    /// each over a copy of those within it: more than a file kept by hand
    /// nests, and few enough that building one costs little and does not use
    /// up the stack. An edit holds what it writes to its own
    /// [`Limits`](crate::Limits) as well.
    pub const MOST_DEPTH: usize = 256;

    /// How many sequences and mappings it nests: none for a scalar, and one
    /// for a collection that holds no other.
    #[must_use]
    pub fn depth(&self) -> usize {
        let within = match self {
            Self::Scalar(_) => return 0,
            Self::Sequence(items) => items.iter().map(Self::depth).max(),
            Self::Mapping(entries) => entries.iter().map(|(_, value)| value.depth()).max(),
        };
        within.unwrap_or_default().saturating_add(1)
    }

    /// The kind's name: that of its [`Scalar`], `sequence` or `mapping`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Scalar(value) => value.kind(),
            Self::Sequence(_) => "sequence",
            Self::Mapping(_) => "mapping",
        }
    }
}

impl<'v> From<Scalar<'v>> for Tree<'v> {
    fn from(value: Scalar<'v>) -> Self {
        Self::Scalar(value)
    }
}

impl std::fmt::Debug for Tree<'_> {
    /// The kind alone, and not what the value says: it may hold a credential
    /// on its way into a file.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.kind())
    }
}

/// What one event of a value that is written says.
#[derive(Clone, Copy)]
pub(super) enum Piece<'v> {
    /// A mapping or a sequence opens, which holds nothing where it is
    /// `empty`.
    Open { mapping: bool, empty: bool },
    /// The innermost of them closes.
    Close { mapping: bool },
    /// A mapping's key.
    Key(&'v str),
    /// A scalar.
    Scalar(Scalar<'v>),
}

/// The collections a value has open, each with what is left of it.
enum Left<'t, 'v> {
    Items(std::slice::Iter<'t, Tree<'v>>),
    Members(std::slice::Iter<'t, (&'v str, Tree<'v>)>),
}

/// The pieces of `value` under the keys of `path`, each key the only one of
/// a mapping within the one before. Nothing recurses, so a value as deep as
/// its caller could build is taken apart.
pub(super) fn pieces<'v>(path: &[&'v str], value: &Tree<'v>) -> Vec<Piece<'v>> {
    let mut found = Vec::new();
    for name in path {
        found.push(Piece::Open {
            mapping: true,
            empty: false,
        });
        found.push(Piece::Key(name));
    }
    let mut open = Vec::new();
    let mut next = Some(value);
    loop {
        match next.take() {
            Some(Tree::Scalar(value)) => found.push(Piece::Scalar(*value)),
            Some(Tree::Sequence(items)) => {
                found.push(Piece::Open {
                    mapping: false,
                    empty: items.is_empty(),
                });
                open.push(Left::Items(items.iter()));
            }
            Some(Tree::Mapping(members)) => {
                found.push(Piece::Open {
                    mapping: true,
                    empty: members.is_empty(),
                });
                open.push(Left::Members(members.iter()));
            }
            None => {}
        }
        let mapping = match open.last_mut() {
            None => break,
            Some(Left::Items(left)) => {
                next = left.next();
                false
            }
            Some(Left::Members(left)) => {
                next = left.next().map(|(name, value)| {
                    found.push(Piece::Key(name));
                    value
                });
                true
            }
        };
        if next.is_none() {
            found.push(Piece::Close { mapping });
            open.pop();
        }
    }
    found.extend(path.iter().map(|_| Piece::Close { mapping: true }));
    found
}

/// Refuses `pieces` where one of them is written as what no reader takes,
/// which would be refused as a fault of the caller's text once it is read
/// back: a key that is written, in a collection in brackets where `flow`
/// says so, in more than [`MOST_KEY_CHARS`] characters, as [`Kind::LongKey`],
/// and as [`Kind::Tag`] a tag that is none, or any where `options` take no
/// tags.
pub(super) fn sound(pieces: &[Piece<'_>], flow: bool, options: &Options) -> Result<(), Kind> {
    let long = |name: &str| {
        let written = spell::key(name, flow, options.quoting);
        written.chars().count() > MOST_KEY_CHARS
    };
    for piece in pieces {
        match piece {
            Piece::Key(name) if long(name) => return Err(Kind::LongKey),
            Piece::Scalar(Scalar::Tagged { tag, .. }) if !(options.tags && spell::is_tag(tag)) => {
                return Err(Kind::Tag);
            }
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
