//! A response's body that arrives in the pieces a test says.

use std::collections::VecDeque;

use lunarlight_http::{BodyPieces, HttpError};

/// The [`BodyPieces`] a test gives, each once and in order, and then the
/// body's end, or a break where it is [`breaking`](Self::breaking).
///
/// ```
/// use lunarlight_http::{Headers, Response, Streamed};
/// use lunarlight_testkit::{FakePieces, answered};
///
/// let head = Response::new(200, Headers::new(), "");
/// let mut streamed = Streamed::new(head, FakePieces::of(["one ", "two"]));
/// assert_eq!(answered(streamed.piece())?, Ok(Some(b"one ".to_vec())));
/// assert_eq!(answered(streamed.piece())?, Ok(Some(b"two".to_vec())));
/// assert_eq!(answered(streamed.piece())?, Ok(None));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug)]
pub struct FakePieces {
    left: VecDeque<Vec<u8>>,
    broken: Option<HttpError>,
}

impl FakePieces {
    /// A body that arrives in `pieces` and then ends.
    #[must_use]
    pub fn of(pieces: impl IntoIterator<Item = impl Into<Vec<u8>>>) -> Self {
        Self {
            left: pieces.into_iter().map(Into::into).collect(),
            broken: None,
        }
    }

    /// The same, which breaks off with `error` where it would end.
    #[must_use]
    pub fn breaking(mut self, error: HttpError) -> Self {
        self.broken = Some(error);
        self
    }
}

impl BodyPieces for FakePieces {
    fn piece(&mut self) -> impl Future<Output = Result<Option<Vec<u8>>, HttpError>> + Send {
        std::future::ready(match (self.left.pop_front(), &self.broken) {
            (None, Some(error)) => Err(error.clone()),
            (piece, _) => Ok(piece),
        })
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_http::UnansweredKind;
    use lunarlight_secret::SecretText;

    use super::*;
    use crate::testing::finished;

    #[test]
    fn a_body_ends_or_breaks_off_after_its_pieces() {
        let url = SecretText::plain("https://api.example/film");
        let broken = HttpError::new(UnansweredKind::Broken, &url, "reset");
        let body = || FakePieces::of(["a", ""]);
        for (mut body, end) in [
            (body(), Ok(None)),
            (body().breaking(broken.clone()), Err(broken)),
        ] {
            assert_eq!(finished(body.piece()), Ok(Some(b"a".to_vec())));
            assert_eq!(finished(body.piece()), Ok(Some(Vec::new())));
            assert_eq!(finished(body.piece()), end);
            assert_eq!(finished(body.piece()), end);
        }
    }
}
