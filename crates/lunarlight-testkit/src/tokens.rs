//! The tokens a forge's API is lent, as a test says.

use std::collections::VecDeque;
use std::sync::Arc;

use lunarlight_forge::{Error, Lent, Tokens};

use crate::awaited::awaited;
use crate::held::Held;

/// A [`Tokens`] source that answers each ask with the next answer it was
/// given, and with the last one again once each was: a token that ends,
/// say, then the one it is renewed with, then a refusal. It counts how
/// often it was asked. Its clones are one source.
///
/// Its `Debug` shows how often it was asked, and no token.
#[derive(Debug, Clone)]
pub struct FakeTokens(Arc<Held<Lending>>);

/// What a source answers, and how often it was asked.
struct Lending {
    /// The answers not yet given, in order.
    next: VecDeque<Result<Lent, Error>>,
    /// The answer given last, or the first where none was.
    last: Result<Lent, Error>,
    asked: usize,
}

impl FakeTokens {
    /// A source whose first answer is `answer`.
    #[must_use]
    pub fn new(answer: Result<Lent, Error>) -> Self {
        let lending = Lending {
            next: VecDeque::from([answer.clone()]),
            last: answer,
            asked: 0,
        };
        Self(Arc::new(Held::from(lending)))
    }

    /// A source that lends `lent` first.
    #[must_use]
    pub fn lending(lent: Lent) -> Self {
        Self::new(Ok(lent))
    }

    /// The same source, answering `answer` once those before it were.
    #[must_use]
    pub fn then(self, answer: Result<Lent, Error>) -> Self {
        self.0.lock().next.push_back(answer);
        self
    }

    /// How often it was asked for a token.
    #[must_use]
    pub fn asked(&self) -> usize {
        self.0.lock().asked
    }

    fn token_now(&self) -> Result<Lent, Error> {
        let mut lending = self.0.lock();
        // No test asks `usize::MAX` times.
        lending.asked = lending.asked.saturating_add(1);
        if let Some(next) = lending.next.pop_front() {
            lending.last = next;
        }
        lending.last.clone()
    }
}

impl Tokens for FakeTokens {
    async fn token(&self) -> Result<Lent, Error> {
        awaited(|| self.token_now()).await
    }
}

#[cfg(test)]
mod tests {
    use jiff::Timestamp;
    use lunarlight_forge::Token;
    use lunarlight_secret::Secret;

    use super::*;
    use crate::testing::finished;

    /// Whether `lent` carries the access token `token`, and ends at `ends`.
    fn told(lent: &Lent, token: &str, ends: Option<Timestamp>) -> bool {
        let carried = matches!(lent.token(), Token::Access(access) if access.expose() == token);
        carried && lent.ends() == ends
    }

    #[test]
    fn a_source_lends_each_answer_in_turn_and_the_last_for_ever_after() {
        let ends = Timestamp::from_second(3600).unwrap();
        let first = Lent::until(Token::Access(Secret::new("t1".to_owned())), ends);
        let second = Lent::lasting(Token::Access(Secret::new("t2".to_owned())));
        let tokens = FakeTokens::lending(first).then(Ok(second));
        let shared = tokens.clone();
        let mut lent = Vec::new();
        for _ in 0..3 {
            lent.push(finished(shared.token()).unwrap());
        }
        assert!(told(&lent[0], "t1", Some(ends)));
        assert!(told(&lent[1], "t2", None));
        assert!(told(&lent[2], "t2", None));
        assert!(!told(&lent[2], "t1", None));
        assert_eq!(tokens.asked(), 3);
        assert_eq!(format!("{tokens:?}"), "FakeTokens(..)");
    }
}
