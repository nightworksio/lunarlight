//! A source of unpredictable bytes.
//!
//! Behind a port so the code that turns bytes into a secret is tested against
//! a fixed, known sequence, since a generated secret is otherwise impossible
//! to assert, while the one place that reaches the host's randomness stays a
//! single implementation. Synchronous, because randomness is: there is
//! nothing to await.

use std::fmt;

use lunarlight_said::Message;
use lunarlight_withheld::Quoted;

use crate::messages;

lunarlight_port::port! {
    /// A source of cryptographically unpredictable bytes.
    ///
    /// An implementation answers bytes fit to make a secret from, or an error.
    /// It never answers bytes from a weaker source because the strong one was
    /// not there.
    ///
    /// What is drawn here often becomes a credential. This crate is beside
    /// `lunarlight-secret` and not above it, so it hands back plain bytes, and
    /// the caller that makes a secret of them wraps them at once.
    ///
    /// The trait asks for `Sync` and not for `Send`, as every port does: a
    /// component holds its source by reference, and a reference to a `Sync`
    /// value crosses threads. A caller that moves an owned trait object to
    /// another thread writes `Box<dyn Random + Send>`.
    ///
    /// A reference to a source, a `Box` of one and an `Arc` of one are each a
    /// source, so a component generic over `Random` takes `&dyn Random` as
    /// readily as a source it owns.
    pub trait Random: Sync {
        /// Fills `bytes` with unpredictable bytes, every one of them.
        ///
        /// # Errors
        ///
        /// When the host could not provide them. That is not something to paper
        /// over with a weaker source, so the caller reports it rather than
        /// making a guessable secret. What `bytes` then holds is not random and
        /// is not to be used.
        fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomError>;

        /// `count` unpredictable bytes, for the caller with no buffer of its
        /// own.
        ///
        /// # Errors
        ///
        /// When the host could not provide them, as [`fill`](Random::fill).
        fn bytes(&self, count: usize) -> Result<Vec<u8>, RandomError> {
            let mut bytes = vec![0; count];
            self.fill(&mut bytes)?;
            Ok(bytes)
        }
    }
}

/// Why no random bytes were drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum RandomError {
    /// The host had no random bytes to give: it has no source, or the
    /// source failed.
    Unavailable {
        /// What the host said, for the person reading the log, with every
        /// credential in it withheld, as every error that quotes another
        /// system holds its words. It names the failure and never a byte
        /// that was drawn.
        detail: Quoted,
    },
    /// The source holds fewer bytes than it was asked for, as one that was
    /// handed a count of them does, or one that holds none.
    ///
    /// It quotes nobody, so a program whose every source is of this kind
    /// carries none of the rules by which another system's words are
    /// withheld: they are most of a small WebAssembly module.
    TooFew,
}

impl RandomError {
    /// The host had no random bytes to give, for the reason `said`, held
    /// as a [`Quoted`], with every credential in it withheld.
    #[must_use]
    pub fn unavailable(said: impl fmt::Display) -> Self {
        Self::Unavailable {
            detail: Quoted::new(said),
        }
    }

    /// The error's kind, in `snake_case`: what a caller matches on, whatever
    /// the message is worded as.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Unavailable { .. } => "unavailable",
            Self::TooFew => "too_few",
        }
    }
}

impl RandomError {
    fn message(&self) -> Message<'_> {
        match self {
            Self::Unavailable { detail } => messages::unavailable(detail.as_str()),
            Self::TooFew => messages::too_few(),
        }
    }
}

lunarlight_said::says!(RandomError);

impl std::error::Error for RandomError {}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    /// A source that answers one byte over and over, as a test's does.
    struct Fixed(u8);

    impl Random for Fixed {
        fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomError> {
            bytes.fill(self.0);
            Ok(())
        }
    }

    /// A host with nothing to give.
    struct Empty;

    fn nothing() -> RandomError {
        RandomError::unavailable("no source")
    }

    impl Random for Empty {
        fn fill(&self, _: &mut [u8]) -> Result<(), RandomError> {
            Err(nothing())
        }
    }

    /// A source with a way of its own to answer a count of bytes.
    struct Counting;

    impl Random for Counting {
        fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomError> {
            bytes.fill(1);
            Ok(())
        }

        fn bytes(&self, count: usize) -> Result<Vec<u8>, RandomError> {
            Ok(vec![2; count])
        }
    }

    /// A component as one is written: generic over the port.
    fn filled(random: impl Random) -> Result<[u8; 4], RandomError> {
        let mut bytes = [0; 4];
        random.fill(&mut bytes)?;
        Ok(bytes)
    }

    fn drawn(random: impl Random, count: usize) -> Result<Vec<u8>, RandomError> {
        random.bytes(count)
    }

    #[test]
    fn a_count_of_bytes_is_that_many_from_the_source() {
        assert_eq!(Fixed(7).bytes(3), Ok(vec![7, 7, 7]));
        assert_eq!(Fixed(7).bytes(0), Ok(Vec::new()));
        assert_eq!(Fixed(0).bytes(2), Ok(vec![0, 0]));
    }

    #[test]
    fn a_source_with_nothing_to_give_gives_no_bytes() {
        // Not a buffer of zeroes the caller could mistake for a draw.
        assert_eq!(Empty.bytes(24), Err(nothing()));
        assert_eq!(filled(Empty), Err(nothing()));
    }

    #[test]
    fn a_borrowed_source_answers_as_the_source_it_borrows() {
        let erased: &dyn Random = &Fixed(9);
        assert_eq!(filled(erased), Ok([9; 4]));
        assert_eq!(drawn(erased, 2), Ok(vec![9, 9]));
        let (fixed, counting, empty): (&Fixed, &Counting, &Empty) = (&Fixed(5), &Counting, &Empty);
        assert_eq!(filled(fixed), Ok([5; 4]));
        assert_eq!(drawn(counting, 2), Ok(vec![2, 2]));
        assert_eq!(filled(counting), Ok([1; 4]));
        assert_eq!(drawn(empty, 2), Err(nothing()));
    }

    #[test]
    fn an_owned_source_answers_as_the_source_it_owns() {
        let boxed: Box<dyn Random> = Box::new(Fixed(3));
        assert_eq!(filled(boxed), Ok([3; 4]));
        let boxed: Box<dyn Random + Send> = Box::new(Counting);
        assert_eq!(drawn(boxed, 3), Ok(vec![2, 2, 2]));
        let shared: Arc<dyn Random + Send> = Arc::new(Fixed(4));
        assert_eq!(filled(Arc::clone(&shared)), Ok([4; 4]));
        let shared: Arc<dyn Random + Send> = Arc::new(Counting);
        assert_eq!(filled(Arc::clone(&shared)), Ok([1; 4]));
        assert_eq!(drawn(shared, 1), Ok(vec![2]));
    }

    #[test]
    fn an_owned_source_can_be_handed_to_another_thread() {
        fn sendable(random: impl Random + Send + 'static) -> Result<[u8; 4], RandomError> {
            filled(random)
        }
        let boxed: Box<dyn Random + Send> = Box::new(Fixed(6));
        assert_eq!(sendable(boxed), Ok([6; 4]));
        let shared: Arc<dyn Random + Send> = Arc::new(Fixed(8));
        assert_eq!(sendable(shared), Ok([8; 4]));
    }

    #[test]
    fn the_error_says_what_the_host_said() {
        assert_eq!(
            nothing().to_string(),
            "the host gave no random bytes: no source"
        );
        assert_eq!(nothing().kind(), "unavailable");
        // What the host said is for whoever runs it, and in no JSON.
        assert_eq!(
            lunarlight_said::Says::said(&nothing()).json(),
            r#"{"id":"rand.unavailable","arguments":{"reason":null}}"#
        );
        let error: Box<dyn std::error::Error> = Box::new(nothing());
        assert!(error.source().is_none());
    }

    #[test]
    fn a_source_that_holds_too_few_says_so_and_quotes_nobody() {
        let refused = RandomError::TooFew;
        assert_eq!(refused.kind(), "too_few");
        assert_eq!(
            refused.to_string(),
            "the source gave fewer random bytes than were asked for"
        );
        assert_eq!(
            lunarlight_said::Says::said(&refused).json(),
            r#"{"id":"rand.too_few","arguments":{}}"#
        );
    }

    #[test]
    fn a_credential_the_host_repeats_is_withheld_before_it_is_kept() {
        let refused = RandomError::unavailable("vault said password=hunter2");
        assert_eq!(
            refused,
            RandomError::Unavailable {
                detail: Quoted::new("vault said password=hunter2"),
            }
        );
        assert!(!refused.to_string().contains("hunter2"), "{refused}");
        assert!(!format!("{refused:?}").contains("hunter2"), "{refused:?}");
    }
}
