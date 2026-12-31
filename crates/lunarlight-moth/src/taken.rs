//! How much of a request's body a host reads before it hands the request
//! over.

use std::fmt;
use std::future::{Ready, ready};

use http::HeaderMap;
use http::header::CONTENT_LENGTH;

use crate::Unread;

/// A request's body, read as far as the application reads one.
///
/// A host reads a body whole before it hands the request over, and what
/// the application refuses is not read whole: a body is read no further
/// than one byte past the application's limit, which is enough for it to
/// refuse the request `413`, and not at all where its `Content-Length`
/// announces more, which the application refuses by the length announced.
/// A host that read more would hold what it was told not to, and one that
/// read less could not tell a body at the limit from one past it. Where the
/// application takes its body limit out, the body is read whole.
///
/// The announcement is read here as the application reads it, so a host
/// and the application never disagree about whether a body is too long.
/// A host reads into it in parts of its own size, as [`Taken::wanted`]
/// allows, and hands the application [`Taken::into_body`].
///
/// ```
/// use lunarlight_moth::Taken;
///
/// let mut taken = Taken::new(Some(4), &http::HeaderMap::new());
/// assert_eq!(taken.wanted(), Some(5));
/// taken.took(b"abc");
/// taken.took(b"defgh");
/// assert_eq!(taken.wanted(), None);
/// assert_eq!(taken.into_body(), b"abcde");
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct Taken {
    /// The most bytes the application reads, where it has a body limit.
    most: Option<usize>,
    /// What was read.
    body: Vec<u8>,
    /// Whether the request announced a body longer than the limit.
    announced_over: bool,
}

impl Taken {
    /// Nothing read yet of the body of a request with `headers`, of which
    /// the application reads `most` bytes, where it has a body limit, as
    /// [`App::most_body`](crate::App::most_body) says.
    #[must_use]
    pub fn new(most: Option<usize>, headers: &HeaderMap) -> Self {
        let announced_over = most.is_some_and(|most| over(most, 0, announced(headers)));
        Self {
            most,
            body: Vec::new(),
            announced_over,
        }
    }

    /// Whether the request's `Content-Length` announces more than the
    /// limit, so that none of its body is read: the application refuses
    /// it by that header alone.
    #[must_use]
    pub const fn announced_over(&self) -> bool {
        self.announced_over
    }

    /// How many bytes more are read at most, or `None` where reading is
    /// done: the body was announced longer than the limit, or is read to
    /// the byte past it. Without a limit, as many as the body has.
    #[must_use]
    pub fn wanted(&self) -> Option<usize> {
        if self.announced_over {
            return None;
        }
        let Some(most) = self.most else {
            return Some(usize::MAX);
        };
        let room = most.saturating_add(1).saturating_sub(self.body.len());
        (room > 0).then_some(room)
    }

    /// Takes `part`, what the host read next, keeping no more than one
    /// byte past the limit; any after it are let go of.
    pub fn took(&mut self, part: &[u8]) {
        let room = self.wanted().unwrap_or(0);
        self.body
            .extend_from_slice(part.get(..room).unwrap_or(part));
    }

    /// `body`, which the host holds whole, read as the application reads
    /// one: no more than one byte past the limit, and there at once. What a
    /// host whose runtime hands it the body whole answers its `whole` with.
    pub fn of_whole(mut self, body: &[u8]) -> Ready<Result<Vec<u8>, Unread>> {
        self.took(body);
        ready(Ok(self.body))
    }

    /// The body as it was read, which the host hands the application.
    #[must_use]
    pub fn into_body(self) -> Vec<u8> {
        self.body
    }
}

/// How much was read, and of what limit: never the bytes, which may carry
/// a credential.
impl fmt::Debug for Taken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Taken")
            .field("most", &self.most)
            .field("read", &self.body.len())
            .field("announced_over", &self.announced_over)
            .finish()
    }
}

/// The length the `Content-Length` of `headers` announces: its first
/// field, read as a decimal number of bytes. A field that is no such
/// number announces nothing, and the body is measured as it is read.
pub(crate) fn announced(headers: &HeaderMap) -> Option<u64> {
    headers
        .get(CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|text| text.parse::<u64>().ok())
}

/// Whether a body of `length` bytes, or the length `announced`, is longer
/// than `most`. A limit that does not fit in a `u64` is one no
/// announcement passes.
pub(crate) fn over(most: usize, length: usize, announced: Option<u64>) -> bool {
    let bound = u64::try_from(most).unwrap_or(u64::MAX);
    length > most || announced.is_some_and(|announced| announced > bound)
}

#[cfg(test)]
pub(crate) mod tests {
    use http::HeaderValue;

    use super::*;

    /// Headers whose `Content-Length` is `length`, as it is written.
    pub(crate) fn announcing(length: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_LENGTH, HeaderValue::from_str(length).unwrap());
        headers
    }

    #[test]
    fn a_body_announced_longer_than_the_limit_is_not_read() {
        for (most, length) in [(4, "5"), (0, "1"), (4, "18446744073709551615")] {
            let taken = Taken::new(Some(most), &announcing(length));
            assert!(taken.announced_over(), "{most} {length}");
            assert_eq!(taken.wanted(), None);
        }
        let mut taken = Taken::new(Some(4), &announcing("5"));
        taken.took(b"abc");
        assert_eq!(taken.into_body(), b"");
    }

    #[test]
    fn a_body_held_whole_is_read_as_far_as_the_limit_and_a_byte() {
        let taken = Taken::new(Some(2), &HeaderMap::new());
        assert_eq!(taken.of_whole(b"abcd").into_inner(), Ok(b"abc".to_vec()));
        let taken = Taken::new(None, &HeaderMap::new());
        assert_eq!(taken.of_whole(b"abcd").into_inner(), Ok(b"abcd".to_vec()));
    }

    #[test]
    fn an_announcement_within_the_limit_or_unread_is_no_reason_to_read_less() {
        for length in [
            "4",
            "0",
            "five",
            "-1",
            "4 ",
            "0x9",
            "",
            "99999999999999999999999",
        ] {
            let taken = Taken::new(Some(4), &announcing(length));
            assert!(!taken.announced_over(), "{length:?}");
            assert_eq!(taken.wanted(), Some(5), "{length:?}");
        }
        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_LENGTH, HeaderValue::from_bytes(b"\xff9").unwrap());
        assert!(!Taken::new(Some(4), &headers).announced_over());
        assert!(!Taken::new(None, &announcing("99999999")).announced_over());
    }

    #[test]
    fn the_first_content_length_is_the_one_read_as_the_application_reads_it() {
        let mut headers = HeaderMap::new();
        headers.append(CONTENT_LENGTH, HeaderValue::from_static("x"));
        headers.append(CONTENT_LENGTH, HeaderValue::from_static("99999999"));
        assert_eq!(announced(&headers), None);
        assert!(!Taken::new(Some(4), &headers).announced_over());
        let mut headers = HeaderMap::new();
        headers.append(CONTENT_LENGTH, HeaderValue::from_static("99999999"));
        headers.append(CONTENT_LENGTH, HeaderValue::from_static("1"));
        assert!(Taken::new(Some(4), &headers).announced_over());
    }

    #[test]
    fn a_body_is_read_to_one_byte_past_the_limit_and_no_further() {
        let mut taken = Taken::new(Some(4), &HeaderMap::new());
        assert_eq!(taken.wanted(), Some(5));
        taken.took(b"abc");
        assert_eq!(taken.wanted(), Some(2));
        taken.took(b"defgh");
        assert_eq!(taken.wanted(), None);
        taken.took(b"ij");
        assert_eq!(taken.into_body(), b"abcde");
        let mut nothing = Taken::new(Some(0), &HeaderMap::new());
        nothing.took(b"abc");
        assert_eq!(nothing.into_body(), b"a");
    }

    #[test]
    fn a_body_within_the_limit_is_read_whole() {
        let mut taken = Taken::new(Some(4), &announcing("4"));
        taken.took(b"ab");
        taken.took(b"cd");
        assert_eq!(taken.wanted(), Some(1));
        assert_eq!(taken.into_body(), b"abcd");
    }

    #[test]
    fn without_a_limit_every_byte_is_read() {
        let mut taken = Taken::new(None, &announcing("1"));
        assert_eq!(taken.wanted(), Some(usize::MAX));
        taken.took(&[7; 64]);
        taken.took(b"end");
        assert_eq!(taken.wanted(), Some(usize::MAX));
        assert_eq!(taken.into_body().len(), 67);
    }

    #[test]
    fn a_limit_past_every_body_reads_it_whole() {
        let most = usize::MAX.to_string();
        let taken = Taken::new(Some(usize::MAX), &announcing(&most));
        assert!(!taken.announced_over());
        assert_eq!(taken.wanted(), Some(usize::MAX));
    }

    #[test]
    fn what_was_read_is_shown_by_its_length_alone() {
        let mut taken = Taken::new(Some(4), &HeaderMap::new());
        taken.took(b"hunter2");
        assert_eq!(
            format!("{taken:?}"),
            "Taken { most: Some(4), read: 5, announced_over: false }"
        );
    }
}
