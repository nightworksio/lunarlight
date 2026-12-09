//! A value a caller writes into a document.

use std::fmt;

use crate::scan;

/// A value to write into a document, in the document's own style.
///
/// A number is given as it is to be spelled, so that `1.50` is written as
/// `1.50`, and is refused unless JSON spells numbers so. An array or object
/// is laid out as the document lays out its own.
#[derive(Clone, PartialEq, Eq)]
pub enum New<'v> {
    /// `null`.
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// A number, as it is to be written: `-0`, `12`, `1.50`, `6.02e23`.
    Number(&'v str),
    /// A string, as it reads: it is escaped as the document escapes.
    String(&'v str),
    /// An array of these.
    Array(Vec<New<'v>>),
    /// An object of these, its members in this order. A key given twice is
    /// written twice.
    Object(Vec<(&'v str, New<'v>)>),
}

impl New<'_> {
    /// The kind's name, as its `Debug` writes it.
    const fn kind(&self) -> &'static str {
        match self {
            Self::Null => "null",
            Self::Bool(_) => "bool",
            Self::Number(_) => "number",
            Self::String(_) => "string",
            Self::Array(_) => "array",
            Self::Object(_) => "object",
        }
    }
}

impl fmt::Debug for New<'_> {
    /// The kind alone, and not what the value says: it may be a credential
    /// on its way into a file.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.kind())
    }
}

impl<'v> From<&'v str> for New<'v> {
    fn from(text: &'v str) -> Self {
        Self::String(text)
    }
}

impl From<bool> for New<'_> {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

/// How deep a value nests, and whether each of its numbers is spelled as
/// JSON spells one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Measure {
    /// How many arrays and objects are within each other in it.
    pub(crate) depth: usize,
    /// Whether every number in it is spelled as JSON spells one.
    pub(crate) spelled: bool,
}

impl New<'_> {
    /// How deep it nests, and whether its numbers are spelled well.
    ///
    /// The value is the caller's, and may nest as deep as it likes, so it
    /// is walked with a list of what is left rather than a call for each
    /// level.
    pub(crate) fn measure(&self) -> Measure {
        let mut measure = Measure {
            depth: 0,
            spelled: true,
        };
        let mut pending = vec![(self, 0_usize)];
        while let Some((value, depth)) = pending.pop() {
            match value {
                Self::Number(number) => measure.spelled &= scan::is_number(number),
                Self::Array(items) => {
                    measure.depth = measure.depth.max(depth.saturating_add(1));
                    pending.extend(items.iter().map(|item| (item, depth.saturating_add(1))));
                }
                Self::Object(members) => {
                    measure.depth = measure.depth.max(depth.saturating_add(1));
                    pending.extend(
                        members
                            .iter()
                            .map(|(_, value)| (value, depth.saturating_add(1))),
                    );
                }
                Self::Null | Self::Bool(_) | Self::String(_) => {}
            }
        }
        measure
    }
}

#[cfg(test)]
mod tests;
