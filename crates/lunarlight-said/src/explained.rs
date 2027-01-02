//! What a problem says to whoever called, in English, where several crates
//! say it alike.

use crate::{Sentence, messages};

/// What went wrong where no random bytes could be drawn.
#[must_use]
pub const fn unrandom() -> Sentence<'static> {
    messages::explained_unrandom()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Says as _;

    #[test]
    fn what_went_wrong_is_said_in_these_words() {
        let sentence = unrandom();
        assert_eq!(sentence.said().id(), "said.explained.unrandom");
        assert_eq!(sentence.to_string(), "No random bytes could be drawn.");
    }
}
