//! Why a shortcut, or a list of them, is refused.

use std::fmt;

/// What is wrong with a shortcut.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// It has no keys.
    Empty,
    /// Its sequence has more strokes than are waited for.
    Long,
    /// It names a modifier there is not, or one twice.
    Modifier,
    /// It names a key that is none, or that no shortcut is matched by.
    Key,
    /// It asks for Shift beside a symbol, which says already whether Shift
    /// writes it.
    Shifted,
    /// The list has more shortcuts than are taken.
    Many,
    /// It names a scope that is not listed, or a scope is listed twice.
    Scope,
    /// What it does is listed already.
    Twice,
    /// Its keys are another's of its scope, or the start of them.
    Clash,
    /// The system keeps its keys, or the browser never hands them over.
    System,
    /// A screen reader keeps its keys.
    Assistive,
    /// A browser uses its keys, and it does not say that it takes them over.
    Browser,
    /// It is made of characters alone, and does not say how a person is
    /// spared it.
    Character,
}

impl Kind {
    /// The kind's name, in `snake_case`: the word a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::Long => "long",
            Self::Modifier => "modifier",
            Self::Key => "key",
            Self::Shifted => "shifted",
            Self::Many => "many",
            Self::Scope => "scope",
            Self::Twice => "twice",
            Self::Clash => "clash",
            Self::System => "system",
            Self::Assistive => "assistive",
            Self::Browser => "browser",
            Self::Character => "character",
        }
    }
}

/// What is wrong, without which shortcut it is about.
impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Empty => "it has no keys",
            Self::Long => "its sequence is longer than is waited for",
            Self::Modifier => "it names a modifier there is not, or one twice",
            Self::Key => "it names a key no shortcut is matched by",
            Self::Shifted => "it asks for Shift beside a symbol, which says that itself",
            Self::Many => "the list is longer than is taken",
            Self::Scope => "its scope is not listed once",
            Self::Twice => "what it does is listed already",
            Self::Clash => "its keys clash with another's in its scope",
            Self::System => "the system or the browser keeps its keys for itself",
            Self::Assistive => "a screen reader keeps its keys",
            Self::Browser => "a browser uses its keys, and it does not say it takes them over",
            Self::Character => {
                "it is made of characters alone, and does not say how a person is spared it"
            }
        })
    }
}

/// A shortcut that is refused: why, and which of the list it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Error {
    kind: Kind,
    at: Option<usize>,
    with: Option<usize>,
}

impl Error {
    /// The refusal of keys, or of a list as a whole.
    pub(crate) const fn new(kind: Kind) -> Self {
        Self {
            kind,
            at: None,
            with: None,
        }
    }

    /// The refusal of the shortcut listed at `at`.
    pub(crate) const fn of(kind: Kind, at: usize, with: Option<usize>) -> Self {
        Self {
            kind,
            at: Some(at),
            with,
        }
    }

    /// What is wrong.
    #[must_use]
    pub const fn reason(&self) -> Kind {
        self.kind
    }

    /// What is wrong, in `snake_case`: the [`name`](Kind::name) of the
    /// [`reason`](Self::reason), the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// The place in the list of the shortcut it is about, counted from
    /// nought, where it is about one.
    #[must_use]
    pub const fn at(&self) -> Option<usize> {
        self.at
    }

    /// The place in the list of the shortcut it clashes with, or that does
    /// the same.
    #[must_use]
    pub const fn with(&self) -> Option<usize> {
        self.with
    }
}

/// `shortcut 2: its keys clash with another's in its scope, at 0`.
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(at) = self.at {
            write!(f, "shortcut {at}: ")?;
        }
        write!(f, "{}", self.kind)?;
        match self.with {
            Some(with) => write!(f, ", at {with}"),
            None => Ok(()),
        }
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_says_which_shortcut_and_which_other() {
        assert_eq!(Error::new(Kind::Empty).to_string(), "it has no keys");
        let alone = Error::of(Kind::System, 1, None);
        assert_eq!(
            alone.to_string(),
            "shortcut 1: the system or the browser keeps its keys for itself"
        );
        let clash = Error::of(Kind::Clash, 2, Some(0));
        assert_eq!(
            clash.to_string(),
            "shortcut 2: its keys clash with another's in its scope, at 0"
        );
        assert_eq!((clash.reason(), clash.kind()), (Kind::Clash, "clash"));
        assert_eq!((clash.at(), clash.with()), (Some(2), Some(0)));
    }

    #[test]
    fn each_kind_says_something_of_its_own() {
        let kinds = [
            Kind::Empty,
            Kind::Long,
            Kind::Modifier,
            Kind::Key,
            Kind::Shifted,
            Kind::Many,
            Kind::Scope,
            Kind::Twice,
            Kind::Clash,
            Kind::System,
            Kind::Assistive,
            Kind::Browser,
            Kind::Character,
        ];
        let mut said: Vec<String> = kinds.iter().map(ToString::to_string).collect();
        said.sort_unstable();
        said.dedup();
        assert_eq!(said.len(), kinds.len());
        assert!(said.iter().all(|one| one.contains(' ')), "{said:?}");
    }
}
