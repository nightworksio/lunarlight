//! What a service answered.

use std::fmt;
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_secret::SecretText;

use crate::base::{LED, has_login, led, origin_of};
use crate::capped::TooLong;
use crate::challenge::{self, Challenge, ChallengeError};
use crate::cookie::SetCookie;
use crate::date::{http_date, structured_date};
use crate::headers::Headers;
use crate::link::{
    Link, LinkError, MOST_BYTES, MOST_LINKS, NextPage, NextPageError, Untaken, WrittenLink,
    is_reference,
};
use crate::media::{MediaReading, MediaType};
use crate::ratelimit::{self, Reset};
use crate::reference::resolve;
use crate::refusal::Refusal;
use crate::status;

/// One response, as a value.
///
/// A refusal is still an answer: a status code of any kind is a response,
/// and the caller decides what it means. Its `Debug` shows its body by its
/// length alone, because a service that issues a credential issues it there.
///
/// Two responses are equal where they say the same: the same status,
/// headers and body, and, where neither has its body, the same limit it was
/// longer than. A body read whole is the same body whatever limit it was
/// read within.
#[derive(Clone)]
pub struct Response {
    /// The status code, whatever it was.
    pub status: u16,
    /// The headers it answered with, in the order they arrived.
    ///
    /// A request may ask for a representation, and only these say which one
    /// came back. A caller that asked for a document and was handed a web
    /// page would otherwise read the page as the document.
    pub headers: Headers,
    /// The body, or nothing where it was longer than [`most`](Self::most).
    ///
    /// Absent rather than cut short: half a document reads as a broken one,
    /// and an empty body is an answer of its own.
    pub body: Option<Vec<u8>>,
    /// The most bytes of the body that were read, which a response without
    /// its body was longer than: what the request
    /// [`reads`](crate::Request::reads) as the client that sent it read it.
    ///
    /// It is the response's own rather than the request's, because what
    /// sends a request on may read less of the answer than the request asked
    /// for, as an egress policy that reads at most its own bound does, and
    /// only the client that read the body knows the limit that held. So a
    /// caller that says a body was too long names this, not the limit it
    /// asked for. A response made whole was held to none, which is
    /// [`usize::MAX`].
    pub most: usize,
}

impl Response {
    /// The response `status`, with its headers and its whole body, held to
    /// no limit.
    #[must_use]
    pub fn new(status: u16, headers: Headers, body: impl Into<Vec<u8>>) -> Self {
        Self {
            status,
            headers,
            body: Some(body.into()),
            most: usize::MAX,
        }
    }

    /// The response read within `most` bytes of its body: without its body
    /// where that is longer, and with [`most`](Self::most) the lesser of the
    /// two limits it was read within.
    ///
    /// For an adapter, which reads a body within its request's
    /// [`reads`](crate::Request::reads), and for a fake. One whose host hands
    /// it whole bodies drops one that is too long this way; one that reads
    /// a stream stops reading instead, as [`Capped`](crate::Capped) has it
    /// do, and sets the body it read in this one's place.
    #[must_use]
    pub fn within(mut self, most: usize) -> Self {
        self.body = self.body.filter(|body| body.len() <= most);
        self.most = self.most.min(most);
        self
    }

    /// Why the response has no body, naming the most bytes of it that were
    /// read, or nothing where it has its body.
    ///
    /// ```
    /// use lunarlight_http::{Headers, Response};
    ///
    /// let answer = Response::new(200, Headers::new(), "[1,2]").within(4);
    /// let refused = answer.too_long().unwrap();
    /// assert_eq!(refused.most(), Some(4));
    /// assert_eq!(refused.to_string(), "the body is longer than is read, which is 4 bytes");
    /// assert_eq!(Response::new(200, Headers::new(), "[]").too_long(), None);
    /// ```
    #[must_use]
    pub const fn too_long(&self) -> Option<TooLong> {
        match self.body {
            Some(_) => None,
            None => Some(TooLong::new(self.most)),
        }
    }

    /// The length its body is announced as, by its `Content-Length`, for a
    /// client to hand [`Capped::announced`](crate::Capped::announced) before
    /// it reads the body: a body announced as longer than the request reads
    /// is not read at all, so the answer is a response with no body even
    /// where the body then breaks off or stalls.
    ///
    /// Nothing is announced by a status that carries no content (`1xx`,
    /// `204` and `304`, whose length is that of a body not sent), nor where
    /// a `Content-Encoding` is named, as a client that decodes the body,
    /// as `fetch` does, reads another length than the one announced, nor
    /// where a `Transfer-Encoding` is named, which RFC 9112 §6.3 puts
    /// above any length. The fields may repeat the one length, in one list
    /// or several (RFC 9110 §8.6); a value that is not decimal digits, a
    /// length past what 64 bits hold, or two lengths that differ announce
    /// nothing. Whatever is announced is the sender's word alone, so the
    /// body is measured as it is read all the same.
    ///
    /// The answer to a `HEAD` names the length of a body it does not send,
    /// which [`Method::answered_with_body`](crate::Method::answered_with_body)
    /// tells a client before this is asked.
    #[must_use]
    pub fn announced_length(&self) -> Option<u64> {
        let content = !matches!(
            self.status,
            100..=199 | status::NO_CONTENT | status::NOT_MODIFIED
        );
        let coded = ["content-encoding", "transfer-encoding"]
            .into_iter()
            .any(|name| self.headers.get(name).is_some());
        if !content || coded {
            return None;
        }
        let mut announced = None;
        for field in self.headers.all("content-length") {
            for length in field.expose().split(',') {
                let length = ratelimit::count(length)?;
                if announced.is_some_and(|announced| announced != length) {
                    return None;
                }
                announced = Some(length);
            }
        }
        announced
    }

    /// Whether the status is a success, `2xx`.
    #[must_use]
    pub const fn succeeded(&self) -> bool {
        status::succeeded(self.status)
    }

    /// The cookies it sets, one for each `Set-Cookie` that reads as one, in
    /// the order they were sent, as [`SetCookie::parse`] reads them.
    #[must_use]
    pub fn cookies(&self) -> Vec<SetCookie> {
        self.headers
            .all("set-cookie")
            .filter_map(|value| SetCookie::parse(&value.expose()))
            .collect()
    }

    /// What its body is, as its `Content-Type` read as `reading` says it
    /// is: nothing where it says nothing, or nothing that can be read as a
    /// media type.
    #[must_use]
    pub fn media_type(&self, reading: MediaReading) -> Option<MediaType> {
        MediaType::read(&self.headers.get("content-type")?.expose(), reading)
    }

    /// When the response was sent, as its `Date` names it.
    #[must_use]
    pub fn date(&self) -> Option<Timestamp> {
        http_date(&self.headers.get("date")?.expose())
    }

    /// How long its `Retry-After` asks to wait: the seconds it names, or the
    /// time from the response's `Date` to the date it names.
    ///
    /// The seconds are decimal digits, with a fraction where a service
    /// writes one: `120`, `1.5`. No sign, exponent or word is read as a
    /// number, and the number is read exactly as it is written, not
    /// through a double, a part of a nanosecond taken as a whole one, so
    /// every language that reads the field reads the same wait.
    ///
    /// The wait is the service's own word and has no ceiling. Whoever waits
    /// decides how long is too long.
    #[must_use]
    pub fn retry_after(&self) -> Option<Duration> {
        let after = self.headers.get("retry-after")?.expose();
        let after = after.trim();
        match ratelimit::decimal(after) {
            Some(_) => ratelimit::seconds(after),
            None => self.until(http_date(after)?),
        }
    }

    /// How long until the service's rate limit lets another request through,
    /// as its rate-limit fields say.
    ///
    /// The first of these that can be read: `RateLimit-Reset`,
    /// `X-RateLimit-Reset-After`, which names the seconds to wait, and
    /// `X-RateLimit-Reset`. Services write a reset field three ways under the
    /// one name: the seconds to wait, as the IETF draft writes
    /// `RateLimit-Reset`, or the moment the limit resets, as seconds since
    /// 1970, as GitLab writes `RateLimit-Reset`, or as an RFC 3339
    /// timestamp. The moment is measured from the response's `Date`, as
    /// [`until`](Self::until) measures one. A count of seconds of a billion
    /// or more is a moment, and a smaller one a wait: no service asks for a
    /// wait of 31 years, and no reset is due before 2001.
    ///
    /// A service sends these on every answer, not only on a refusal, so this
    /// is when the limit resets and not a request to wait: that is the
    /// status's to say. Nothing where none is sent or none can be read, and
    /// nothing for a moment where the response has no `Date` or the moment
    /// is before it.
    #[must_use]
    pub fn rate_limit_reset(&self) -> Option<Duration> {
        let reset = |name| match ratelimit::reset(&self.headers.get(name)?.expose())? {
            Reset::After(wait) => Some(wait),
            Reset::At(at) => self.until(at),
        };
        let after = |name| ratelimit::seconds(&self.headers.get(name)?.expose());
        reset("ratelimit-reset")
            .or_else(|| after("x-ratelimit-reset-after"))
            .or_else(|| reset("x-ratelimit-reset"))
    }

    /// How many more requests the service's rate limit lets through before
    /// it resets, as `RateLimit-Remaining` or else `X-RateLimit-Remaining`
    /// says.
    ///
    /// None left on a refusal is what tells a refusal for the rate limit from
    /// one for the credential, where a service answers both with `403`.
    /// Nothing where neither is sent or neither is a count.
    #[must_use]
    pub fn rate_limit_remaining(&self) -> Option<u64> {
        ["ratelimit-remaining", "x-ratelimit-remaining"]
            .into_iter()
            .find_map(|name| ratelimit::count(&self.headers.get(name)?.expose()))
    }

    /// Whether it refuses the request for the service's rate limit: a `429`,
    /// or a `403` that asks to be retried after a while or says that no
    /// request is left.
    ///
    /// Several services answer a rate limit reached with `403`, the status
    /// they also refuse a credential with, and the two call for opposite
    /// things: a wait cures the one and never the other. A `403` that says
    /// nothing of a wait or of the requests left refuses the credential.
    /// A service that says it in its body as well, as GitHub's message does,
    /// is read by the caller, who knows the service.
    #[must_use]
    pub fn rate_limited(&self) -> bool {
        match self.status {
            status::TOO_MANY_REQUESTS => true,
            status::FORBIDDEN => {
                self.retry_after().is_some() || self.rate_limit_remaining() == Some(0)
            }
            _ => false,
        }
    }

    /// How long to wait before asking again, where a rate limit refuses
    /// the request: its [`Retry-After`](Self::retry_after), or else how long
    /// until the limit [resets](Self::rate_limit_reset). Nothing where it
    /// says neither.
    ///
    /// The wait is asked for whatever the status: a caller reads it where
    /// [`rate_limited`](Self::rate_limited) says the answer is a refusal for
    /// the limit, or where it knows another way that it is.
    #[must_use]
    pub fn rate_limit_wait(&self) -> Option<Duration> {
        self.retry_after().or_else(|| self.rate_limit_reset())
    }

    /// The kind of refusal it is, by its status and headers alone, or
    /// nothing where it succeeded: what a client of a service falls back on
    /// where the service's own words name no kind it knows, as
    /// [`Refusal`] says.
    #[must_use]
    pub fn refusal(&self) -> Option<Refusal> {
        Refusal::of(self)
    }

    /// When what was asked for is to stop answering, as its `Sunset` names it
    /// (RFC 8594): an HTTP date, read as [`http_date`](crate::http_date)
    /// reads one.
    ///
    /// The moment may have passed: a service that still answers after it is
    /// within its rights to stop at any time. Nothing where there is no
    /// `Sunset` or it names no date.
    #[must_use]
    pub fn sunset(&self) -> Option<Timestamp> {
        http_date(&self.headers.get("sunset")?.expose())
    }

    /// When what was asked for was or will be deprecated, as its
    /// `Deprecation` names it (RFC 9745): `@` and the seconds since 1970
    /// began, such as `@1688169599`.
    ///
    /// A moment still to come announces a deprecation, and one that has
    /// passed says it is in force. Nothing where there is no `Deprecation`,
    /// where it is no such date, or where it was sent more than once: a
    /// structured field sent twice is one list of both, and a list is not a
    /// date.
    #[must_use]
    pub fn deprecation(&self) -> Option<Timestamp> {
        let mut sent = self.headers.all("deprecation");
        let date = sent.next()?;
        match sent.next() {
            Some(_) => None,
            None => structured_date(&date.expose()),
        }
    }

    /// Every link the response points onward with, in its `Link` fields
    /// (RFC 8288), in the order they were written: the next page of a
    /// listing, the notice of a deprecation or a sunset, and any other.
    ///
    /// None where there is no `Link`. [`Link::is`] picks one out by its
    /// relation.
    ///
    /// # Errors
    ///
    /// Where the fields together are longer or hold more links than are
    /// read, or are not written as RFC 8288 says, as [`LinkError`] says.
    /// Nothing is read of a field that is not whole: a list missing links
    /// reads as a shorter list.
    pub fn links(&self) -> Result<Vec<Link>, LinkError> {
        self.links_read(Link::parse)
    }

    /// Every link of the response's `Link` fields that can be read, in the
    /// order they were written, each link that cannot passed over as
    /// [`Link::parse_lenient`] passes it over: for a service that writes
    /// one link no reader takes beside those a caller wants.
    ///
    /// # Errors
    ///
    /// Where the fields together are longer or hold more links that can be
    /// read than are read, as [`LinkError`] says: the bounds are the same as
    /// for [`links`](Self::links).
    pub fn links_lenient(&self) -> Result<Vec<Link>, LinkError> {
        self.links_read(Link::parse_lenient)
    }

    /// Every link of the response's `Link` fields as it is written, its
    /// target unchecked, in the order they were written, as
    /// [`Link::parse_as_written`] reads them: for a caller that judges each
    /// target itself, so that one no strict reading takes reaches it.
    ///
    /// # Errors
    ///
    /// Where the fields together are longer or hold more links that can be
    /// read than are read, as [`LinkError`] says: the bounds are the same as
    /// for [`links`](Self::links).
    pub fn links_as_written(&self) -> Result<Vec<WrittenLink>, LinkError> {
        self.links_read(Link::parse_as_written)
    }

    /// The next page of the listing this response is a page of: the target
    /// of the link its `Link` fields name `next`, resolved against `page`,
    /// the URL that was asked for, and held to `page`'s origin. Nothing
    /// where no link is `next`, which ends the listing.
    ///
    /// The links are read strictly, as [`links`](Self::links) reads them:
    /// a field that cannot be read is refused, where passing a link over
    /// could pass over the `next` one and end a listing early, unsaid. The
    /// target is resolved as RFC 3986 §5.2 resolves a reference, with
    /// nothing normalised, as [`resolve`](crate::reference::resolve) does,
    /// so every language follows the same URL; a client that sends it reads
    /// a `%2e%2e` in its path as `..`, so a caller that holds its pages
    /// below a path holds the path it sends, as [`Base::holds`](crate::Base::holds)
    /// does. The origin is the page's whatever the path. A next page with
    /// a login in its authority is at no origin: a client sends the login
    /// on as a credential of its own, beside the one the listing carries,
    /// and one client refuses such a URL where another sends it. The URL is given
    /// as [`led`](crate::base::led) gives one, its origin shown and the
    /// rest held as a secret, since a service signs the links it pages
    /// with.
    ///
    /// # Errors
    ///
    /// [`NextPageError::Links`] where the `Link` fields cannot be read, as
    /// [`links`](Self::links) refuses them, and
    /// [`NextPageError::Elsewhere`] where the next page is at another
    /// origin than `page`, or at none, or `page` is no URL that a reference
    /// is resolved against.
    pub fn next_page(&self, page: &str) -> Result<Option<SecretText>, NextPageError> {
        let links = self.links().map_err(NextPageError::Links)?;
        let Some(next) = links.iter().find(|link| link.is("next")) else {
            return Ok(None);
        };
        followed(page, &next.target().expose())
            .map(Some)
            .map_err(NextPageError::Elsewhere)
    }

    /// The next page of the listing this response is a page of, its links
    /// read as written, as [`links_as_written`](Self::links_as_written)
    /// reads them: for a caller that judges a target itself, where a
    /// service writes a link no strict reading takes beside the one it
    /// wants. Nothing where no link is `next`, which ends the listing.
    ///
    /// A part of a field that is no link is passed over, rather than the
    /// field refused, and the first link that is `next` is the one
    /// followed, as [`next_page`](Self::next_page) follows it: resolved
    /// against `page` and held to its origin, a login at none, the URL
    /// given as that gives one. A target it cannot take is handed back
    /// as a [`NextPage::Untaken`], with the link as written and why, for
    /// the caller to refuse in its own words: one that is no URI
    /// reference, holding white space, a control character or a `<`,
    /// which no client sends as it is, and one at another origin than
    /// `page`, or at none.
    ///
    /// # Errors
    ///
    /// Where the fields together are longer or hold more links that can be
    /// read than are read, as [`LinkError`] says: the bounds are the same as
    /// for [`links`](Self::links).
    pub fn next_page_as_written(&self, page: &str) -> Result<Option<NextPage>, LinkError> {
        let links = self.links_as_written()?;
        let Some(link) = links.into_iter().find(|link| link.is("next")) else {
            return Ok(None);
        };
        let target = link.target_unchecked().expose();
        let why = if is_reference(&target) {
            match followed(page, &target) {
                Ok(url) => return Ok(Some(NextPage::At(url))),
                Err(origin) => Untaken::Elsewhere(origin),
            }
        } else {
            Untaken::Unreadable
        };
        Ok(Some(NextPage::Untaken { link, why }))
    }

    /// Every link of the `Link` fields, each field read by `read` and the
    /// bounds held across all of them: the fields are one list.
    fn links_read<T>(
        &self,
        read: fn(&str) -> Result<Vec<T>, LinkError>,
    ) -> Result<Vec<T>, LinkError> {
        let mut links = Vec::new();
        let mut length = 0_usize;
        for field in self.headers.all("link") {
            let text = field.expose();
            length = length.saturating_add(text.len());
            if length > MOST_BYTES {
                return Err(LinkError::TooLong);
            }
            links.extend(read(&text)?);
            if links.len() > MOST_LINKS {
                return Err(LinkError::TooMany);
            }
        }
        Ok(links)
    }

    /// Every challenge the response asks for a credential with, in its
    /// `WWW-Authenticate` fields (RFC 9110, section 11.6.1), in the order
    /// they were written: the scheme it takes, such as `Bearer`, and where
    /// and for what to get one.
    ///
    /// None where there is no `WWW-Authenticate`. A service sends one with a
    /// `401`, and [`Challenge::is`] picks one out by its scheme.
    ///
    /// # Errors
    ///
    /// Where the fields together are longer or hold more challenges than
    /// are read, or are not written as RFC 9110 says, as [`ChallengeError`]
    /// says. Nothing is read of a field that is not whole.
    pub fn challenges(&self) -> Result<Vec<Challenge>, ChallengeError> {
        let mut challenges = Vec::new();
        let mut length = 0_usize;
        for field in self.headers.all("www-authenticate") {
            let text = field.expose();
            length = length.saturating_add(text.len());
            if length > challenge::MOST_BYTES {
                return Err(ChallengeError::TooLong);
            }
            challenges.extend(Challenge::parse(&text)?);
            if challenges.len() > challenge::MOST_CHALLENGES {
                return Err(ChallengeError::TooMany);
            }
        }
        Ok(challenges)
    }

    /// The time from the response's `Date` to `at`, where `at` is not before
    /// it: a wait measured by the server's own clock, so a difference between
    /// its clock and this host's is not waited for.
    #[must_use]
    pub fn until(&self, at: Timestamp) -> Option<Duration> {
        Duration::try_from(at.duration_since(self.date()?)).ok()
    }
}

impl PartialEq for Response {
    fn eq(&self, other: &Self) -> bool {
        let limits = self.body.is_some() || self.most == other.most;
        self.status == other.status
            && self.headers == other.headers
            && self.body == other.body
            && limits
    }
}

impl Eq for Response {}

impl fmt::Debug for Response {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Response")
            .field("status", &self.status)
            .field("headers", &self.headers)
            .field(
                "body",
                &format_args!("{}", shown(self.body.as_deref(), self.most)),
            )
            .finish()
    }
}

/// `target` resolved against `page`, as a next page is followed: given as
/// [`led`] gives a URL, where it is at `page`'s origin, and otherwise the
/// origin it is at, where it is at one. A URL with a login in it is at
/// none.
fn followed(page: &str, target: &str) -> Result<SecretText, Option<String>> {
    let next = resolve(page, target);
    let origin = next
        .as_deref()
        .filter(|next| !has_login(next))
        .and_then(origin_of);
    match next {
        Some(url) if origin.is_some() && origin == origin_of(page) => Ok(led(&url, LED)),
        _ => Err(origin),
    }
}

/// A body as a `Debug` shows it: by its length alone, because a service that
/// issues a credential issues it there, or by the `most` bytes of it that
/// were read where it was longer.
pub(crate) fn shown(body: Option<&[u8]>, most: usize) -> String {
    body.map_or_else(
        || format!("longer than {most} {}", bytes(most)),
        |body| format!("{} {}", body.len(), bytes(body.len())),
    )
}

/// The word a length in bytes is shown with, which agrees with it: `1 byte`,
/// `2 bytes`.
pub(crate) const fn bytes(count: usize) -> &'static str {
    if count == 1 { "byte" } else { "bytes" }
}

#[cfg(test)]
mod tests;
