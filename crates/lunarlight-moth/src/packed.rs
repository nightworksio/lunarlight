//! Answers packed with gzip on their way out: which are, and which are left
//! as they are because their length would tell a secret.

use std::fmt;

use http::header::{
    ACCEPT_ENCODING, ACCEPT_RANGES, AUTHORIZATION, CACHE_CONTROL, CONTENT_ENCODING, CONTENT_LENGTH,
    CONTENT_TYPE, COOKIE, ETAG,
};
use http::{HeaderMap, HeaderValue};
use lunarlight_http::MediaType;
use lunarlight_http::coding::{self, GZIP, IDENTITY};

use crate::answer::{Answer, Answered, Outcome, Response, vary_by};
use crate::carried::cache_control;

/// The headers of an answer whose bytes are said to be the ones it has: it is
/// packed already, it is a part of a whole, or it carries a digest of them.
const AS_IT_IS: [&str; 6] = [
    "content-encoding",
    "content-range",
    "content-digest",
    "repr-digest",
    // The two that came before those, which a signature may still cover.
    "content-md5",
    "digest",
];

/// The media types that gain by it and are neither text, JSON nor XML by
/// their name.
const GAINS: [&str; 3] = [
    "application/javascript",
    "application/wasm",
    "application/x-ndjson",
];

/// Which answers an application packs with gzip, for a client whose
/// `Accept-Encoding` takes it (RFC 9110, section 12.5.3).
///
/// The part [`Stage::Compression`](crate::Stage::Compression) of the pipeline
/// packs, on as each is, on a host with nothing before it that does: a host
/// whose platform packs says so as it starts the application, with
/// [`Runs::packs`](crate::Runs::packs), and the part is then out.
///
/// An answer is packed where it gains by it and tells nothing by it:
///
/// - its body is at least [`least`](Self::least) bytes, and text, JSON, XML,
///   JavaScript or WebAssembly by its `Content-Type`. An image, a font or an
///   archive is packed already;
/// - it has no `Content-Encoding` of its own, is no part of a whole, and
///   carries no digest of its bytes;
/// - it holds no secret beside what a client sent, as the next part says.
///
/// Every answer that would be packed for another client says
/// `Vary: Accept-Encoding`. A packed one has its entity tag weak, as its
/// bytes are not the ones the tag was made of, and offers no ranges. So a
/// `304` says the weak tag as well, and a part of a file is always one of its
/// plain bytes.
///
/// # What is never packed
///
/// What is packed as one tells by its length how alike its parts are. Where
/// a page holds a secret and repeats what its address says, whoever can make
/// a browser ask for it and see how long the answer is guesses the secret a
/// character at a time: the attack named BREACH. TLS hides none of it.
///
/// The core cannot know what an answer holds, so it packs one that is sure to
/// hold no client's secret, and leaves any other as it is:
///
/// - one to a request that carried a `Cookie` or an `Authorization`, or that
///   an admission let in;
/// - one whose `Cache-Control` says `private` or `no-store`, or cannot be
///   read. An answer that sets a cookie, and one with a `Nonce`, say so
///   whatever their handler wrote.
///
/// A handler that knows better says so. One whose answer is `Cache-Control:
/// public` said that a cache may give it to anyone, so it holds nobody's
/// secret, and is packed whoever asked. Any other wraps its answer in
/// [`Packed`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Compression {
    least: usize,
}

impl Compression {
    /// Answers of at least 1024 bytes: a shorter one fits in the packets it
    /// takes either way.
    #[must_use]
    pub const fn new() -> Self {
        Self { least: 1024 }
    }

    /// Answers of at least `bytes`, and never one of none.
    #[must_use]
    pub const fn least(mut self, bytes: usize) -> Self {
        self.least = bytes;
        self
    }

    /// Packs `response`, to the request that said `asked`, where it gains by
    /// it and tells nothing by it.
    pub(crate) fn pack(self, response: &mut Response, asked: &Asked) {
        let word = response.extensions_mut().remove::<Word>();
        let whole = response.extensions_mut().remove::<Whole>();
        let headers = response.headers();
        let gains = match &whole {
            Some(whole) => self.gains(whole.length, whole.media.as_ref()),
            None => self.gains(response.body().len(), headers.get(CONTENT_TYPE)),
        };
        let as_it_is = AS_IT_IS.iter().any(|name| headers.contains_key(*name));
        if !gains || as_it_is || !is_open(word, headers, asked.known) {
            return;
        }
        vary_by(response.headers_mut(), coding::ACCEPT_ENCODING);
        if coding::choose(asked.takes.as_deref(), &[GZIP, IDENTITY]) != Some(GZIP) {
            return;
        }
        weaken(response.headers_mut());
        if whole.is_some() {
            return;
        }
        let packed = lunarlight_gzip::write(response.body());
        let headers = response.headers_mut();
        headers.insert(CONTENT_ENCODING, HeaderValue::from_static(GZIP));
        headers.remove(ACCEPT_RANGES);
        if headers.contains_key(CONTENT_LENGTH) {
            headers.insert(CONTENT_LENGTH, HeaderValue::from(packed.len()));
        }
        *response.body_mut() = packed;
    }

    /// Whether a body of `length` bytes, said to be `media`, is worth it.
    fn gains(self, length: usize, media: Option<&HeaderValue>) -> bool {
        let media = media.and_then(|media| media.to_str().ok());
        let media = media.and_then(MediaType::parse);
        // Nothing is no shorter packed; and an answer whose body its host is
        // still to send has none here.
        length > 0
            && length >= self.least
            && media.is_some_and(|media| {
                media.kind() == "text"
                    || media.is_json()
                    || media.is_xml()
                    || GAINS.contains(&media.essence())
            })
    }
}

impl Default for Compression {
    fn default() -> Self {
        Self::new()
    }
}

/// What of a request decides whether its answer is packed.
pub(crate) struct Asked {
    /// Its `Accept-Encoding`, its lines joined, where it has one.
    takes: Option<String>,
    /// Whether it says who sent it.
    pub(crate) known: bool,
}

impl Asked {
    /// What a request of `headers` says. A line that is no text names no
    /// coding.
    pub(crate) fn of(headers: &HeaderMap) -> Self {
        let lines = headers.get_all(ACCEPT_ENCODING).iter();
        let lines: Vec<&str> = lines
            .map(|line| line.to_str().unwrap_or_default())
            .collect();
        Self {
            takes: (!lines.is_empty()).then(|| lines.join(",")),
            known: headers.contains_key(COOKIE) || headers.contains_key(AUTHORIZATION),
        }
    }
}

/// Whether an answer of `headers` holds nobody's secret: as its handler said
/// with `word`, else as its `Cache-Control` says, else where nobody is
/// `known` to have asked.
fn is_open(word: Option<Word>, headers: &HeaderMap, known: bool) -> bool {
    if let Some(word) = word {
        return word == Word::Open;
    }
    if !headers.contains_key(CACHE_CONTROL) {
        return !known;
    }
    cache_control(headers).is_some_and(|kept| {
        let own = kept.holds("private") || kept.holds("no-store");
        !own && (kept.holds("public") || !known)
    })
}

/// Makes the entity tag of `headers` weak, or takes it out where it is none
/// that can be.
fn weaken(headers: &mut HeaderMap) {
    let Some(tag) = headers.remove(ETAG) else {
        return;
    };
    let weak = tag.to_str().ok().and_then(coding::weakened);
    if let Some(weak) = weak.and_then(|weak| HeaderValue::from_str(&weak).ok()) {
        headers.insert(ETAG, weak);
    }
}

/// What a handler said of its answer, kept beside the response until it is
/// sent.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Word {
    /// It holds no secret beside what a client sent.
    Open,
    /// It is left as it is.
    Plain,
}

/// The body a `304` stands for, kept beside it: its tag is the one the whole
/// answer has, which is weak where that is packed.
#[derive(Clone)]
struct Whole {
    length: usize,
    media: Option<HeaderValue>,
}

/// `unchanged`, a `304`, told of as `response` is, the answer it stands for.
#[cfg(feature = "caching")]
pub(crate) fn stands_for(unchanged: &mut Response, response: &Response) {
    if let Some(word) = response.extensions().get::<Word>() {
        unchanged.extensions_mut().insert(*word);
    }
    stands_for_body(
        unchanged,
        response.body().len(),
        response.headers().get(CONTENT_TYPE).cloned(),
    );
}

/// `unchanged`, a `304`, standing for a body of `length` bytes said to be
/// `media`.
pub(crate) fn stands_for_body(unchanged: &mut Response, length: usize, media: Option<HeaderValue>) {
    unchanged.extensions_mut().insert(Whole { length, media });
}

/// `response`, left as it is: an answer given again, whose handler said what
/// is no longer beside it.
#[cfg(feature = "idempotency")]
pub(crate) fn left_plain(response: &mut Response) {
    response.extensions_mut().insert(Word::Plain);
}

/// An answer whose handler says whether it may be packed, where
/// [`Compression`] would decide otherwise.
///
/// ```
/// use std::task::Poll;
///
/// use lunarlight_moth::{App, Packed};
///
/// /// The same table for everyone, asked for with a session's cookie.
/// async fn rates() -> Packed<String> {
///     Packed::holding_no_secret("1 EUR is 1.08 USD\n".repeat(100))
/// }
///
/// let app = App::new(()).get("/rates", rates)?;
/// let request = http::Request::get("/rates")
///     .header("cookie", "session=7")
///     .header("accept-encoding", "gzip")
///     .body(Vec::<u8>::new())?;
/// let Poll::Ready(answer) = lunarlight_port::poll_once(app.answer(request)) else {
///     return Err("the handler answers at once".into());
/// };
/// assert_eq!(answer.headers()["content-encoding"], "gzip");
/// assert_eq!(answer.headers()["vary"], "Accept-Encoding");
/// assert!(answer.body().len() < 100);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone)]
pub struct Packed<A> {
    answer: A,
    word: Word,
}

impl<A> Packed<A> {
    /// `answer`, which holds no secret beside what a client sent, whoever
    /// asked: packed where it gains by it. A page that holds a token of a
    /// form, an address or a name is none.
    #[must_use]
    pub const fn holding_no_secret(answer: A) -> Self {
        Self {
            answer,
            word: Word::Open,
        }
    }

    /// `answer`, never packed: one that holds a secret though nobody signed
    /// in, or whose strong entity tag a client is to send back in an
    /// `If-Match`, which takes no weak one.
    #[must_use]
    pub const fn never(answer: A) -> Self {
        Self {
            answer,
            word: Word::Plain,
        }
    }
}

/// Whether it may be packed alone: what it answers is the application's.
impl<A> fmt::Debug for Packed<A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Packed")
            .field("open", &(self.word == Word::Open))
            .finish_non_exhaustive()
    }
}

impl<A: Answer> Answer for Packed<A> {
    fn answer(self) -> Answered {
        let mut answered = self.answer.answer();
        if let Outcome::Response(response) = &mut answered.0 {
            response.extensions_mut().insert(self.word);
        }
        answered
    }
}

#[cfg(test)]
mod tests;
