//! `Lunarlight\Http\Response`: what a service answered, as a value, and
//! what a client reads of it.
//!
//! A service that issues a credential issues it in a body or a header, so
//! the headers are behind a method, each value a `SecretText`, and the body
//! is a `Secret`; a dump shows the status, the names of the headers and the
//! body's length. A wait is in whole milliseconds, the most PHP's integer
//! holds past it, and a length the decimal digits of up to 64 bits, as a
//! byte range's.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_http::range;

use super::refusal::Refusal as _;
use super::{
    ByteRange, CallError, ContentRange, Headers, Link, LinkError, MediaReading, MediaType,
    NextPage, NextPageError, PartError, ServiceRefusal, SetCookie, body_of, headers_of, held,
    secret_text, status_of,
};
use crate::secret::{Secret, SecretText};
use crate::{number, time};

/// One response: its status, whatever it was, its headers in the order
/// they arrived, and its body, or none where it was longer than was read.
/// A refusal is still an answer, and the caller decides what it means.
#[php_class]
#[php(name = "Lunarlight\\Http\\Response")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Default)]
pub struct Response(pub(crate) Option<lunarlight_http::Response>);

#[php_impl]
impl Response {
    /// The response `status`, with `headers` and `body`, a text or a
    /// `Secret`, empty where it is left out, read within `most` bytes of it
    /// where that is given. A body that is `null` was longer than was read,
    /// and `most` names the limit that held: what an adapter whose client
    /// stopped reading hands over.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `status` is no status of three digits or
    /// `most` is below zero, and a `TypeError` where `body` is neither.
    #[php(sensitive(body))]
    pub fn __construct(
        status: i64,
        headers: Option<&Headers>,
        body: Option<&Zval>,
        most: Option<i64>,
    ) -> Result<Self, PhpException> {
        let status = status_of(status)?;
        let headers = headers.map(|headers| headers.0.clone()).unwrap_or_default();
        let most = most.map(number::limit).transpose()?;
        let body = match body {
            None => Some(Vec::new()),
            Some(body) if body.is_null() => None,
            Some(body) => Some(body_of(body)?.0),
        };
        let read = match body {
            Some(body) => lunarlight_http::Response::new(status, headers, body),
            None => lunarlight_http::Response {
                status,
                headers,
                body: None,
                most: usize::MAX,
            },
        };
        Ok(Self(Some(match most {
            Some(most) => read.within(most),
            None => read,
        })))
    }

    /// The status code.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_status(&self) -> Result<i64, PhpException> {
        Ok(i64::from(held(self.0.as_ref())?.status))
    }

    /// The most bytes of its body that were read, or `null` where it was
    /// read within no limit.
    ///
    /// # Errors
    ///
    /// As `status`.
    #[php(getter)]
    pub fn get_most(&self) -> Result<Option<i64>, PhpException> {
        let most = held(self.0.as_ref())?.most;
        Ok((most != usize::MAX).then(|| number::whole(most)))
    }

    /// Its headers, in the order they arrived.
    ///
    /// # Errors
    ///
    /// As `status`.
    pub fn headers(&self) -> Result<Headers, PhpException> {
        headers_of(self.0.as_ref(), |response| &response.headers)
    }

    /// Its body, as a `Secret`, or `null` where it was longer than was
    /// read.
    ///
    /// # Errors
    ///
    /// As `status`.
    pub fn body(&self) -> Result<Option<Secret>, PhpException> {
        let body = held(self.0.as_ref())?.body.as_deref();
        Ok(body.map(|body| Secret::made(body, None)))
    }

    /// The same response read within `most` bytes of its body: without its
    /// body where that is longer.
    ///
    /// # Errors
    ///
    /// As `status`, and a `ValueError` where `most` is below zero.
    pub fn within(&self, most: i64) -> Result<Self, PhpException> {
        let most = number::limit(most)?;
        Ok(Self(Some(held(self.0.as_ref())?.clone().within(most))))
    }

    /// Whether the status is a success, `2xx`.
    ///
    /// # Errors
    ///
    /// As `status`.
    pub fn succeeded(&self) -> Result<bool, PhpException> {
        Ok(held(self.0.as_ref())?.succeeded())
    }

    /// The length its body is announced as by its `Content-Length`, as its
    /// decimal digits, or `null` where none is: a status with no content, a
    /// coded body, or a length that cannot be read.
    ///
    /// # Errors
    ///
    /// As `status`.
    pub fn announced_length(&self) -> Result<Option<String>, PhpException> {
        let length = held(self.0.as_ref())?.announced_length();
        Ok(length.map(|length| length.to_string()))
    }

    /// The cookies it sets, one for each `Set-Cookie` that reads as one.
    ///
    /// # Errors
    ///
    /// As `status`.
    pub fn cookies(&self) -> Result<Vec<SetCookie>, PhpException> {
        let cookies = held(self.0.as_ref())?.cookies().into_iter();
        Ok(cookies.map(|cookie| SetCookie(Some(cookie))).collect())
    }

    /// What its body is, as its `Content-Type` read as `reading` says, or
    /// `null` where it says nothing that can be read as a media type.
    ///
    /// # Errors
    ///
    /// As `status`.
    #[php(defaults(reading = MediaReading::Strict))]
    pub fn media_type(&self, reading: MediaReading) -> Result<Option<MediaType>, PhpException> {
        let media = held(self.0.as_ref())?.media_type(reading.read());
        Ok(media.map(|media| MediaType(Some(media))))
    }

    /// When it was sent, as its `Date` names it, or `null`.
    ///
    /// # Errors
    ///
    /// As `status`, and what PHP throws for the date.
    pub fn date(&self) -> Result<Option<Zval>, PhpException> {
        held(self.0.as_ref())?.date().map(time::date).transpose()
    }

    /// When what was asked for is to stop answering, as its `Sunset` names
    /// it, or `null`.
    ///
    /// # Errors
    ///
    /// As `date()`.
    pub fn sunset(&self) -> Result<Option<Zval>, PhpException> {
        held(self.0.as_ref())?.sunset().map(time::date).transpose()
    }

    /// When what was asked for was or will be deprecated, as its
    /// `Deprecation` names it, or `null`.
    ///
    /// # Errors
    ///
    /// As `date()`.
    pub fn deprecation(&self) -> Result<Option<Zval>, PhpException> {
        held(self.0.as_ref())?
            .deprecation()
            .map(time::date)
            .transpose()
    }

    /// How long its `Retry-After` asks to wait, in milliseconds, or `null`
    /// where it asks for none that can be read.
    ///
    /// # Errors
    ///
    /// As `status`.
    pub fn retry_after(&self) -> Result<Option<i64>, PhpException> {
        Ok(held(self.0.as_ref())?.retry_after().map(milliseconds))
    }

    /// How long until the service's rate limit lets another request
    /// through, in milliseconds, as its rate-limit fields say, or `null`.
    ///
    /// # Errors
    ///
    /// As `status`.
    pub fn rate_limit_reset(&self) -> Result<Option<i64>, PhpException> {
        Ok(held(self.0.as_ref())?.rate_limit_reset().map(milliseconds))
    }

    /// How many more requests the rate limit lets through before it
    /// resets, or `null` where no count is sent.
    ///
    /// # Errors
    ///
    /// As `status`.
    pub fn rate_limit_remaining(&self) -> Result<Option<i64>, PhpException> {
        Ok(held(self.0.as_ref())?
            .rate_limit_remaining()
            .map(number::whole))
    }

    /// Whether it refuses the request for the service's rate limit: a
    /// `429`, or a `403` that asks for a wait or says none is left.
    ///
    /// # Errors
    ///
    /// As `status`.
    pub fn rate_limited(&self) -> Result<bool, PhpException> {
        Ok(held(self.0.as_ref())?.rate_limited())
    }

    /// The kind of refusal it is, by its status and headers alone, or
    /// `null` where it succeeded: what a client of a service falls back on
    /// where the service's own words name no kind it knows.
    ///
    /// # Errors
    ///
    /// As `status`.
    pub fn refusal(&self) -> Result<Option<ServiceRefusal>, PhpException> {
        let refusal = held(self.0.as_ref())?.refusal();
        Ok(refusal.and_then(ServiceRefusal::of_crate))
    }

    /// How long to wait before asking again for a rate limit, in
    /// milliseconds: its `Retry-After`, or else until the limit resets, or
    /// `null` where it says neither.
    ///
    /// # Errors
    ///
    /// As `status`.
    pub fn rate_limit_wait(&self) -> Result<Option<i64>, PhpException> {
        Ok(held(self.0.as_ref())?.rate_limit_wait().map(milliseconds))
    }

    /// The milliseconds from its `Date` to `at`, a `DateTimeInterface`,
    /// where `at` is not before it: a wait by the server's own clock.
    ///
    /// # Errors
    ///
    /// As `status`, and a `TypeError` where `at` is no date.
    pub fn until(&self, at: &Zval) -> Result<Option<i64>, PhpException> {
        let at = time::given(at)?;
        Ok(held(self.0.as_ref())?.until(at).map(milliseconds))
    }

    /// Each link of its `Link` fields, read strictly, in order.
    ///
    /// # Errors
    ///
    /// As `status`, and a `LinkError` where the fields are refused.
    pub fn links(&self) -> Result<Vec<Link>, PhpException> {
        let links = held(self.0.as_ref())?.links().map_err(LinkError::thrown)?;
        Ok(Link::all(links))
    }

    /// As `links()`, but each link that cannot be read is passed over.
    ///
    /// # Errors
    ///
    /// As `links()`, but never `malformed`.
    pub fn links_lenient(&self) -> Result<Vec<Link>, PhpException> {
        let links = held(self.0.as_ref())?
            .links_lenient()
            .map_err(LinkError::thrown)?;
        Ok(Link::all(links))
    }

    /// Each link of its `Link` fields read as written, its target
    /// unchecked.
    ///
    /// # Errors
    ///
    /// As `links()`.
    pub fn links_as_written(&self) -> Result<Vec<super::WrittenLink>, PhpException> {
        let links = held(self.0.as_ref())?
            .links_as_written()
            .map_err(LinkError::thrown)?;
        Ok(links
            .into_iter()
            .map(|link| super::WrittenLink(Some(link)))
            .collect())
    }

    /// The next page of the listing this response is a page of, as its
    /// first `next` link names it, resolved against `page`, the URL it was
    /// asked at, and held to its origin: its origin shown and the rest
    /// held as a secret. `null` where no link is `next`.
    ///
    /// # Errors
    ///
    /// As `status`, and a `NextPageError` where the links cannot be read
    /// or the next page is at another origin, or at none.
    #[php(sensitive(page))]
    pub fn next_page(&self, page: &str) -> Result<Option<SecretText>, PhpException> {
        let next = held(self.0.as_ref())?.next_page(page);
        Ok(next.map_err(NextPageError::thrown)?.map(secret_text))
    }

    /// The next page, its links read as written, for a caller that judges
    /// a target itself: a part of a field that is no link is passed over,
    /// and a `next` link not taken is handed back with why. `null` where
    /// no link is `next`.
    ///
    /// # Errors
    ///
    /// As `status`, and a `LinkError` where the fields are longer or hold
    /// more links than are read.
    #[php(sensitive(page))]
    pub fn next_page_as_written(&self, page: &str) -> Result<Option<NextPage>, PhpException> {
        let next = held(self.0.as_ref())?.next_page_as_written(page);
        Ok(next
            .map_err(LinkError::thrown)?
            .map(|next| NextPage(Some(next))))
    }

    /// The body of an answer to a JSON call, as a `Secret`, for the
    /// caller's own JSON reader. An answer that names no type is read as
    /// JSON: many services leave it out.
    ///
    /// # Errors
    ///
    /// As `status`, and a `CallError` of `status` where the status is no
    /// success, of `too_long` where the body was not read, and of
    /// `not_json` where its `Content-Type`, read as `reading` says, is not
    /// JSON.
    #[php(defaults(reading = MediaReading::Strict))]
    pub fn json_body(&self, reading: MediaReading) -> Result<Secret, PhpException> {
        let response = held(self.0.as_ref())?;
        let body = response
            .json_body(reading.read())
            .map_err(CallError::thrown)?;
        Ok(Secret::made(body, None))
    }

    /// The part that came back, as its `ContentRange`, held to `asked`, the
    /// one range the request asked for, or `null` where the whole came
    /// back as the whole was asked for, with `asked` left out.
    ///
    /// # Errors
    ///
    /// As `status`, and a `PartError` where what came back is not what was
    /// asked for.
    pub fn received(
        &self,
        asked: Option<&ByteRange>,
    ) -> Result<Option<ContentRange>, PhpException> {
        let asked = asked
            .map(|asked| held(asked.0.as_ref()).copied())
            .transpose()?;
        let received = range::received(asked, held(self.0.as_ref())?);
        match received.map_err(PartError::thrown)? {
            range::Received::Whole => Ok(None),
            range::Received::Part(part) => Ok(Some(ContentRange(Some(part)))),
        }
    }

    /// What a dump shows of it: its status, the names of its headers and
    /// its body's length, `null` where it was not read.
    ///
    /// # Errors
    ///
    /// As `status`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let response = held(self.0.as_ref())?;
        let mut shown = ZendHashTable::new();
        shown.insert("status", i64::from(response.status))?;
        let names = response.headers.iter().map(|(name, _)| name.clone());
        shown.insert("headers", names.collect::<Vec<_>>())?;
        let length = response.body.as_ref().map(|body| number::whole(body.len()));
        shown.insert("body", length)?;
        Ok(shown)
    }
}

/// `wait` in whole milliseconds, the most PHP's integer holds past it.
fn milliseconds(wait: std::time::Duration) -> i64 {
    number::whole(wait.as_millis())
}
