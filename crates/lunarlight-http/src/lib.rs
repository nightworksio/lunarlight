//! Layer 1, values: an HTTP request and response as plain values, and the
//! port one is sent through.
//!
//! This is not a client. It is the shape a request has before any client sees
//! it, so that the egress policy, a recorder and a fake can all stand between
//! a component and the network without knowing which client sends. A URL and
//! a header value are `SecretText`, because both carry tokens, so printing a
//! request cannot print one. A status code is an answer, never an error: the
//! error type means that nothing answered.
//!
//! What is here:
//!
//! - [`Request`] and [`Response`], with [`Method`] and the names of the
//!   statuses in [`status`] and of the media types in [`media`], where any
//!   other [`MediaType`] is read: what it is beneath its parameters, and
//!   whether it is JSON or XML by its `+json` or `+xml` suffix.
//! - [`HostName`], a DNS host name as RFC 1123 writes it: checked, kept as
//!   written and compared without regard to case, with each refusal
//!   named by its kind and the byte it is at; and whether a name is a
//!   special-use one that leads nowhere on the internet, by IANA's
//!   registry and `internal` ([`host::special_use`]), or a customary name
//!   of a local network, `lan` or `localdomain` ([`host::customary`]).
//! - [`Headers`], which a request and a response both carry, and which a
//!   webhook verifier takes on its own. A header given to them is held
//!   only where it can be written as one header, a name that is a token
//!   and a value that is a field-value of RFC 9110 in ASCII, as
//!   [`Headers::unwritable`] says, and a client sends no request that
//!   [`Request::unsendable`] names an [`HttpError`] for. A refusal names
//!   the secret its fault is in, where that has a name
//!   ([`HeaderError::secret`]), and never a value. What shows them
//!   withholds the credential of a header such as `Authorization`, by
//!   [`withheld`], given as plain text or not. The value of a header
//!   received is shown only where its name is one of [`ShownHeaders`],
//!   a set an application makes its own, and never where the value reads
//!   as a credential. A header received
//!   is held to RFC 9110 alone where it is read back, as
//!   [`Headers::malformed`] says, and one a client received as bytes is
//!   read a character for each byte, as Fetch reads one
//!   ([`Headers::received_bytes`]), so every client reads it alike;
//!   [`isomorphic`] reads any bytes so, for a host that hands them to a
//!   runtime that holds text, and [`isomorphic_bytes`] reads them back.
//! - An [`IdempotencyKey`], the name of one attempt at a change, which
//!   [`Request::idempotent`] carries so that a service carries out a
//!   request it receives twice once, and which a service reads; and
//!   whether a route is [`Keyed`], asking each request for one or letting
//!   it name one.
//! - What a response says of itself beside its body: when it was sent, how
//!   long to wait, whether it refuses for a rate limit, how many requests
//!   the limit has left and when it resets, when what it answers for is deprecated or ends, and the
//!   [`Link`]s it points onward with, read strictly, with each link that
//!   cannot be read passed over, or as written with each target unchecked
//!   for a caller that judges it, and the next page of a listing its
//!   `next` link names, resolved against the page and held to its origin,
//!   or, read as written, a [`NextPage`] that hands a target it cannot
//!   take back to the caller to refuse in its own words.
//!   [`http_date`] reads the dates and [`write_http_date`] writes one, and
//!   [`mail_date`] reads a date as RFC 5322 writes it, as mail and RSS do,
//!   for every component that reads one.
//! - The [`Refusal`] a response that is no success is, by its status and
//!   headers alone: what a client of a service falls back on where the
//!   service's own words name no kind it knows.
//! - The [`Challenge`]s a response asks for a credential with, in its
//!   `WWW-Authenticate`.
//! - The [`Authorization`] a request carries, read as a service reads it:
//!   its scheme matched without regard to case, and its bearer token or
//!   basic user and password, each held as a secret.
//! - A [`Credential`], a token or a key that a header carries as it is
//!   written, checked when it is given: printable ASCII and spaces, with
//!   no space at an end, so no line end it was read with cuts its header
//!   short and every client sends it the same way. [`Request::bearer`]
//!   takes only one of these.
//! - A secret bound to hosts, held to them: [`Request::misdirected`]
//!   names the first secret a request carries, in its URL, in a header or
//!   in a body [sealed from](Request::sealed_from) a text, that may not go
//!   to the host of its URL, and no client sends such a request
//!   ([`Request::unsendable`]). [`Request::misdirected_to`] holds the URL
//!   a redirect leads to by the same rule before it is followed, and
//!   [`HttpError::misdirected`] keeps the refusal, which names the secret
//!   and the host and never the value.
//! - [`cookie`]s (RFC 6265): a [`SetCookie`] a service answered with, read
//!   as a user agent reads one and written as a server writes one, and the
//!   [`cookies`] of a request's `Cookie` header, written by
//!   [`cookie_header`]; each value held as a secret.
//! - A cookie [`Jar`], which keeps the cookies responses set, within bounds and
//!   until they expire by a `Clock`, and offers them back to the requests they
//!   belong to: by origin unless asked to keep them by host as RFC 6265 does.
//!   It refuses a `Domain` the Public Suffix List names, read with its own
//!   rules: `*.` wildcards, `!` exceptions and names in Unicode.
//! - [`structured`] field values (RFC 9651), the grammar newer fields are
//!   written in, read and written: lists, dictionaries and items, with
//!   their parameters.
//! - [`reference`](mod@reference): a reference [`resolve`](reference::resolve)d against a
//!   base exactly as RFC 3986 §5.2 resolves it, with nothing normalised,
//!   and any text [`split`](reference::split) into the five parts of a URI
//!   reference as its Appendix B splits one, and each part held to its
//!   grammar: whether a text is a URI, an IRI, a reference to either or a
//!   URI Template ([`is_uri`](reference::is_uri) and its kin).
//! - [`trace_context`](mod@trace_context): where a span stands in its trace,
//!   a [`SpanContext`] read from a request's `traceparent` and `tracestate`
//!   and written onto the requests it sends on, as W3C Trace Context has
//!   it, for a tracer and for a message that carries a trace without
//!   making one.
//! - [`PathTemplate`], a path such as `/notes/{id}`: checked, matched
//!   against a path with its parameters named, and filled with values that
//!   [`encode_segment`] writes as text, below a base it cannot climb out of.
//!   One that ends in `{+path}` takes the rest of a path.
//! - [`percent`]-encoding read strictly, for a value that has to mean one
//!   thing, beside `lunarlight-encoding`'s encoder, the set of bytes it
//!   keeps and its lenient decoder, which a caller names from that crate.
//! - A [`Form`]'s fields, the body a form posts or a query written as one,
//!   read as the URL standard reads `application/x-www-form-urlencoded`
//!   within bounds ([`form`]), each value a secret, and one value refused
//!   where its name is given twice.
//! - A form posted in parts, `multipart/form-data` ([`multipart`]): each
//!   part a field's value or a file, read from a body within bounds as
//!   RFC 7578 and RFC 2046 write one, a body they do not write refused by
//!   its kind and its place, and a file's name held as a stranger's text.
//! - A [`call`] to a JSON API: [`Request::json`] sends JSON and asks for
//!   it, and [`Response::json_body`] hands the caller's JSON reader the
//!   body of a success, or a [`CallError`] that quotes what a refusal said,
//!   withheld.
//! - A [`ServiceAnswer`], what a service answered as the error of every
//!   client of one holds it and answers it: the status, the service's
//!   code, the wait it asked for as `retry_after()`, what it `said()`,
//!   withheld, and why nothing answered.
//!   [`answers!`] writes a client's error
//!   those methods, `fmt_after` and `around` the opening of its message,
//!   and `quoted_after` its end. What every client explains alike, such as
//!   that nothing answered, is its `explained_unanswered()`.
//! - A request's [`Target`] held to the one normal form every reader of it
//!   agrees on, so a gate that checks a path and the service that serves
//!   it read the same one, its query held to that form too or, by a
//!   [`QueryReading`], left as its client wrote it.
//! - [`Capped`], a body read a piece at a time and refused once it is
//!   longer than a request reads, for the client that reads a stream, and
//!   not read at all where the length a response announces
//!   ([`Response::announced_length`]) is longer. A response without its
//!   body names the most bytes that were read ([`Response::most`]), the
//!   limit that held, which a body too long is told by ([`TooLong`]).
//! - A [`Base`], the URL a credential may be sent below: `https`, or
//!   plain `http` only where the caller allows it, with no login, and what
//!   is below it told by its origin, which [`origin_of`](base::origin_of)
//!   writes one way for every URL, and a URL's host and port, which
//!   [`host_and_port`](base::host_and_port) reads one way for every
//!   component that dials or matches a host. Whether a URL carries a
//!   login, as any reader of it finds one, [`has_login`](base::has_login)
//!   says, and [`without_login`](base::without_login) leaves it out. The
//!   GraphQL endpoint beside a REST API is where the API's version would
//!   be, as [`graphql_endpoint`](base::graphql_endpoint) writes it.
//! - A listing read back by a [`poll`], a page at a time, to where the
//!   poll before stopped: a [`Cursor`] keeps the [`Validators`] the
//!   server last answered with, when the newest item it listed was made
//!   or last changed and the ids it has seen, and a [`ReadBack`] weighs
//!   each page by the [`Stamped`] items it lists, stops at the most pages
//!   a poll reads, or reads a listing not ordered by time whole, says
//!   whether it was cut short there, and makes what the poll found
//!   [`Polled`].
//! - Byte [`range`]s (RFC 9110 §14): the [`ByteRanges`] a request's
//!   `Range` asks for, read and written, the [`ContentRange`] a `206`
//!   answers with, read and written, how a server answers a range of a
//!   whole of known length, and whether what came back is the part that
//!   was asked for, so a reader that seeks is never handed the wrong bytes
//!   at the right place.
//! - The content [`coding`] an answer is sent in, chosen of those a server
//!   has by the request's `Accept-Encoding` and its weights (RFC 9110
//!   §12.5.3), with the `Vary` that says so and the `ETag` made weak where
//!   the bytes are changed.
//! - The client a request came from, as the [`proxy`]s a server trusts name it
//!   in `Forwarded` or `X-Forwarded-For`, read from the right and believed no
//!   further than they are trusted, and a message's headers without those of
//!   one connection, which a proxy drops, but never those the server behind it
//!   decides by.
//! - A guard for an API that listens on this machine: a request's `Host` and
//!   `Origin`, or with no `Origin` its `Sec-Fetch-Site`, held to the names it
//!   answers to at its port, so a page that rebinds a name to it, or links to
//!   it from another site, is refused ([`local`]); and whether a URL is this
//!   machine's own, which no network carries a request to.
//! - The security headers of an answer, [`SecurityHeaders`]: a
//!   Content-Security-Policy written from typed parts ([`csp`]), with a
//!   [`Nonce`] for one answer, `Strict-Transport-Security` over TLS alone,
//!   `nosniff`, a [`Referrer`] policy and who may frame a page, each on until
//!   it is left out by its name; and, where the caller says them, an
//!   `OpenerPolicy`, a `ResourcePolicy`, `Permissions-Policy` and
//!   `Reporting-Endpoints`.
//! - A policy may also ask a page's `http://` addresses over TLS, require
//!   Trusted Types, name the policies a page may make and report to a group,
//!   and a source may be a SHA-256, SHA-384 or SHA-512 digest.
//! - What a limit allows and what a client has left of one, written in the
//!   fields of the IETF draft that [`quota::DRAFT`] names ([`quota`]).
//! - A [`Retirement`]: a route's `Deprecation`, its `Sunset`, and the links
//!   to what follows it and to where the change is explained.
//! - A [`CacheControl`] of typed directives, none contradicting another,
//!   with what an answer that is one client's alone says ([`caching`]).
//! - The [`Conditions`] of a request weighed against the [`Revision`] a
//!   server holds, its [`EntityTag`] given or made from a body's digest and
//!   when it last changed: carried out, a `304` or a `412`
//!   ([`conditional`]).
//! - A [`Flow`], a conversation with a service of several requests held as
//!   values, which [`run`] sends through any client and a caller may
//!   drive by hand.
//! - A [`Session`] with a service, kept and carried on each request of a flow
//!   it [`signed`](Session::signed): the cookies a sign-in sets, a token it
//!   answers with, or a session id the service hands in a header of a `409`,
//!   opened again where a request is refused for it and the request sent once
//!   more ([`session`]). A session signed in to again is a new one: the cookies
//!   the sign-in before it set are let go first, so the refused id is never
//!   carried again. Its token goes to the host it was read from, or those
//!   `Session::for_hosts` names, and no client sends it elsewhere.
//! - [`Http`], the port a request is sent through, with [`DynHttp`] for the
//!   caller that needs it as a trait object, and [`HttpError`] for why
//!   nothing answered, with an [`UnconnectedKind`] where no connection was
//!   made.
//! - [`StreamedHttp`], the port beside it for a response whose body is read
//!   as it arrives: a [`Streamed`] hands its body over a piece at a time,
//!   and refuses the piece that passes the most bytes its request reads.
//!
//! With the `http` feature, which is off by default, a server built on the
//! `http` crate hands its requests and answers through as this crate's.
//! Nothing of a runtime comes with it.
//!
//! A request it received is read as a [`Request`], its URL put together from
//! its target, its `Host` and the connection's scheme as RFC 9110 puts a
//! target URI together. A request or a response is handed back as that
//! crate's, each header value going across as the bytes it was read as, and
//! a secret one marked sensitive.
//!
//! With the `problem` feature, which is off by default, every error of this
//! crate, an [`HttpError`] among them, explains itself as a
//! `lunarlight_problem::Problem`.
//!
//! With the `psl` feature, which is off by default, the crate carries the
//! Public Suffix List (`jar::public_suffix_list`), and a jar takes it with
//! `Jar::public_suffix_list`. A jar that keeps cookies by host needs a list:
//! without one, a `Domain` of `co.uk` goes to every site under `co.uk`.
//!
//! The list is `data/public-suffix-list.txt`, under the MPL 2.0. Its first line
//! records the day of the list's `VERSION`, and a comment beside it the commit
//! it was made at. The weekly pins run (`.github/scripts/pins.py`) names it
//! once the list's repository has changed it since. `python3 -I
//! crates/lunarlight-http/data/regenerate.py` takes a newer one, as it takes
//! IANA's special-use names; `data/README.md` says the rest.
//!
//! Nothing here opens a connection or resolves a name, and only the jar
//! reads a clock, the one it is handed. What a request may reach, and for
//! how long, is decided by the policy in front of the client.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

pub mod authorization;
pub mod base;
pub mod caching;
pub mod call;
mod capped;
pub mod challenge;
pub mod coding;
pub mod conditional;
#[cfg(feature = "http")]
mod converted;
pub mod cookie;
mod credential;
pub mod csp;
mod date;
mod error;
mod field;
mod flow;
pub mod form;
mod headers;
pub mod host;
pub mod idempotency;
pub mod jar;
pub mod link;
pub mod local;
pub mod media;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod method;
pub mod multipart;
pub mod percent;
pub mod poll;
mod port;
#[cfg(feature = "problem")]
mod problem;
pub mod proxy;
pub mod quota;
pub mod range;
mod ratelimit;
pub mod reference;
mod refusal;
mod repeated;
mod request;
mod response;
mod retirement;
pub mod security;
mod service_answer;
pub mod session;
mod shared;
mod shown;
pub mod status;
mod streamed;
pub mod structured;
pub mod target;
pub mod template;
pub mod trace_context;
pub mod withheld;

#[cfg(test)]
mod tables;
#[cfg(test)]
mod testing;

pub use authorization::Authorization;
pub use base::{Base, BaseError, Plain};
pub use caching::{CacheControl, CacheControlError, CacheDirective};
pub use call::{CallError, CallKind};
pub use capped::{Capped, TooLong};
pub use challenge::{Challenge, ChallengeError};
pub use conditional::{Conditions, EntityTag, Revision, Weighed};
#[cfg(feature = "http")]
pub use converted::ConversionError;
pub use cookie::{CookieError, CookieKind, SameSite, SetCookie, cookie_header, cookies};
pub use credential::{Credential, CredentialError, CredentialKind};
pub use csp::{Csp, Nonce};
pub use date::{http_date, mail_date, write_http_date};
pub use error::{HttpError, UnansweredKind, UnconnectedKind};
pub use field::is_token;
pub use flow::{Flow, Step, run};
pub use form::{Form, FormError, FormKind};
pub use headers::{HeaderError, HeaderKind, Headers, isomorphic, isomorphic_bytes};
pub use host::{HostName, HostNameError};
pub use idempotency::{IdempotencyKey, IdempotencyKeyError, IdempotencyKeyKind, Keyed};
pub use jar::{Jar, JarError, JarKind, Scope};
pub use link::{Link, LinkError, NextPage, NextPageError, Untaken, WrittenLink};
pub use local::{Listening, NotHere, NotHereKind};
pub use media::{MediaReading, MediaType};
pub use method::Method;
pub use multipart::{Multipart, MultipartError, MultipartKind};
pub use percent::{PercentError, PercentKind};
pub use poll::{After, Cursor, Polled, ReadBack, Stamped, Validators};
pub use port::{DynHttp, Http};
pub use range::{ByteRange, ByteRangeError, ByteRanges, ContentRange, PartError};
pub use refusal::Refusal;
pub use request::{Request, WithBody};
pub use response::Response;
pub use retirement::{Retirement, RetirementError};
pub use security::{OpenerPolicy, Referrer, ResourcePolicy, SecurityHeaders, SecurityPart};
pub use service_answer::ServiceAnswer;
pub use session::{Session, SessionError, SessionKind, Signed};
pub use shown::{ShownHeaders, ShownHeadersError};
pub use streamed::{
    BodyPieces, DynBodyPieces, DynStreamedHttp, PieceError, Streamed, StreamedHttp,
};
pub use target::{QueryReading, Target, TargetError, TargetKind};
pub use template::{FillError, PathTemplate, TemplateError, encode_segment, is_segment_value};
pub use trace_context::{
    SpanContext, SpanId, TRACEPARENT, TRACESTATE, TraceId, TraceState, TraceStateError,
    TraceparentError, read_traceparent,
};

// What this crate's own signatures name of the crates below it, handed on
// so that a caller names it without a dependency of its own.
/// What a service said, every credential in it withheld, as
/// [`ServiceAnswer::said`] answers it.
pub use lunarlight_withheld::Quoted;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// why a form was refused into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
