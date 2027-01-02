//! What the readers of every language share.

use crate::{Declaration, DeclarationKind, Facts, Literal, Location, Piece, Position, Text};

/// How many steps an error is followed in. Each one reads what is in it again,
/// and an error deeper than this says no more than where it is.
#[cfg(any(feature = "rust", feature = "script"))]
pub(crate) const MOST_FOLLOWED: usize = 8;

/// What an expression is there for, handed down while a tree is read.
#[derive(Clone, Copy)]
pub(crate) struct Place {
    position: Position,
    /// Whether the expression is one part of what is there.
    partial: bool,
}

/// The place of an expression that is there for nothing a fact names.
pub(crate) const ANYWHERE: Place = Place::of(Position::Other);

impl Place {
    /// The place of an expression that is all there is at `position`.
    pub(crate) const fn of(position: Position) -> Self {
        Self {
            position,
            partial: false,
        }
    }

    /// The place of a part of what is in this one.
    pub(crate) const fn part(self) -> Self {
        Self {
            partial: true,
            ..self
        }
    }

    /// `text`, as the literal that is in this place.
    pub(crate) const fn literal(self, text: Text, at: Location, within: Option<usize>) -> Literal {
        Literal {
            text,
            position: self.position,
            partial: self.partial,
            at,
            within,
        }
    }
}

impl Facts {
    /// Keeps a declaration and answers its place.
    pub(crate) fn declare(
        &mut self,
        kind: DeclarationKind,
        name: Option<String>,
        at: Location,
        within: Option<usize>,
    ) -> usize {
        self.declarations.push(Declaration {
            kind,
            name,
            parents: Vec::new(),
            parameters: Vec::new(),
            at,
            within,
        });
        self.declarations.len().saturating_sub(1)
    }
}

impl Piece {
    /// The pieces of a literal that holds `bytes` and nothing else.
    pub(crate) fn some(bytes: &[u8]) -> Vec<Self> {
        let piece = (!bytes.is_empty()).then(|| Self::of(bytes));
        piece.into_iter().collect()
    }

    /// The piece that holds `bytes`.
    fn of(bytes: &[u8]) -> Self {
        std::str::from_utf8(bytes).map_or_else(
            |_| Self::Bytes(bytes.to_vec()),
            |text| Self::Text(text.to_owned()),
        )
    }
}
