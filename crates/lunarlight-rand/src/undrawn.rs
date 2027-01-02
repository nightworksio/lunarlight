//! The source of a component made with nothing to draw from.

use crate::random::{Random, RandomError};

/// A source that draws nothing: for a component generic over [`Random`]
/// that is made in a way that needs no bytes, such as a store whose
/// versionstamps are given to it rather than drawn.
///
/// Such a component asks it for nothing. Were it asked, it would refuse
/// with [`RandomError::TooFew`], so a component that draws after all
/// fails where it draws rather than drawing bytes that are not random.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Undrawn;

impl Random for Undrawn {
    fn fill(&self, _: &mut [u8]) -> Result<(), RandomError> {
        Err(RandomError::TooFew)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_refuses_every_draw_and_none_is_made() {
        let mut bytes = [7_u8; 4];
        let refused = Undrawn.fill(&mut bytes).unwrap_err();
        assert_eq!(refused, RandomError::TooFew);
        assert_eq!(bytes, [7; 4]);
        assert_eq!(Undrawn.bytes(0), Err(RandomError::TooFew));
    }
}
