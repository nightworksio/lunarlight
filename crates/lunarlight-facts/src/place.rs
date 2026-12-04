//! What an expression is there for, handed down while a tree is read.

use crate::{Literal, Location, Position, Text};

/// What an expression is there for.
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
