//! The shared vectors of `vectors/http/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A case of `template/` has `template` in its `input`, a path template.
//! Where it is refused, `expect` is its kind, whatever the case asks.
//!
//! - `template/check/…`: `expect` is `{ "ok": { "parameters" } }`, the
//!   names of the template's parameters in the order they appear.
//! - `template/match/…`: `input` adds `paths`. `expect` is `{ "ok": [ … ] }`,
//!   one item for each path: `null` where it is none of the template's, and
//!   otherwise an object of each parameter's value, as the path writes it,
//!   by its name.
//! - `template/fill/…`: `input` adds `values`, an object of a value by a
//!   parameter's name, and may add `base`, the URL the path is put below.
//!   `expect` is `{ "ok": <path or URL> }`.
//!
//! A case of `host/` has `name` in its `input`, a text read as a host name.
//!
//! - `host/read/…`: `expect` is `{ "ok": { "folded", "rooted", "labels" } }`:
//!   the name in lower case without the root's dot, whether it was written
//!   with that dot, and its labels as written, the root left out. Where the
//!   text is refused, `expect` is its kind.
//! - `host/refused/…`: the text is refused, and `expect` is
//!   `{ "ok": { "kind", "at" } }`: the kind of its first fault from the
//!   left and the byte that fault is at, counted from 0 in the text's UTF-8.
//! - `host/same/…`: `input` adds `other`, a second host name, and `expect`
//!   is `{ "ok": <bool> }`, whether the two name the same host.
//! - `host/special/…`: `name` is any text a host is written as, and
//!   `expect` is `{ "ok": { "special_use", "customary" } }`: the name of
//!   IANA's registry or `internal` it is or is under, and the customary
//!   name, `lan` or `localdomain`, each in lower case or `null`.
//!
//! A case of `resolve/` has `base` and `reference` in its `input`, and
//! `expect` is `{ "ok": <the reference resolved against the base> }`, or
//! `{ "ok": null }` where the base has no scheme and so is no base. The
//! cases of `resolve/rfc3986/` are the examples of RFC 3986 §5.4, the
//! normal ones and the abnormal ones read strictly.
//!
//! A case of `date/` has `text` in its `input`, and `expect` is
//! `{ "ok": <seconds> }`, the whole seconds since 1970 began of the moment
//! the text names as an HTTP date, or `{ "ok": null }` where it names none.
//! A case of `mail-date/` is one, the text read as an RFC 5322 date.
//!
//! A case of `retry-after/` has `headers` in its `input`, each name and
//! value of a response in the order they were received, and `expect` is
//! `{ "ok": <milliseconds> }`, the whole milliseconds its `Retry-After` asks
//! to wait, or `{ "ok": null }` where it asks for none that can be read.
//!
//! A case of `structured/dictionary/` has `field` in its `input`, a field
//! read as an RFC 9651 dictionary. `expect` is `{ "ok": { "members" } }`,
//! each key and its member in the order the keys were first written, or
//! `{ "ok": { "malformed": <at> } }`, the byte where reading stopped. A
//! member is `{ "item", "parameters" }` or `{ "inner", "parameters" }`,
//! `inner` its items; `parameters` is a list of each key and its bare
//! item. A bare item is an object of one field named by its kind:
//! `integer`, `decimal` in thousandths, `string`, `token`, `bytes` as a
//! list of numbers, `boolean`, `date` in seconds, or `display`.
//!
//! A case of `base/read/` has `text` and `plain` in its `input`, where plain
//! `http` may go, `refused`, `loopback` or `allowed`, and may have
//! `endpoint`, `true` where the text is read as an endpoint, which may have
//! a query. `expect` is `{ "ok": { "origin", "path", "query" } }`, or its
//! kind where it is refused: `character`, `scheme`, `plain`, `login`,
//! `host`, `query` or `fragment`. A case of `base/below/` has `base`, read
//! as a base with plain `http` allowed, and `url`, and `expect` is
//! `{ "ok": <bool> }`, whether the URL is below the base. A case of
//! `base/origin/` has `url`, and `expect` is `{ "ok": <origin> }`, or
//! `{ "ok": null }` where it has none. A case of `base/authority/` has
//! `authority`, a URL's host and port, and `expect` is
//! `{ "ok": { "host", "port" } }`, the host as written and the port as a
//! number or `null` where none is written, or its kind where it is
//! refused: `host` or `port`. A case of `base/login/` has `url`, and
//! `expect` is `{ "ok": { "login", "without" } }`: whether a reader finds
//! a login in it, and the URL with the login left out, as it is where it
//! has none, or `null` where the login cannot be left out. A case of
//! `base/graphql/` has `base`, a REST API's base, and `version`, the
//! segment its version is written as, and `expect` is `{ "ok": <URL> }`,
//! the GraphQL endpoint beside it.
//!
//! A case of `rate-limit/` has `status` and `headers` in its `input`, and
//! `expect` is `{ "ok": { "limited", "wait" } }`: whether the response
//! refuses for a rate limit, and the whole milliseconds it asks to wait for
//! one, or `null` where it names none.
//!
//! A case of `announced/` has `status` and `headers` in its `input`, and
//! `expect` is `{ "ok": <length> }`, the length the response's body is
//! announced as, or `{ "ok": null }` where none is: a status with no
//! content, a coded body, or a `Content-Length` that cannot be read.
//!
//! A case of `link/` has `headers` in its `input`, and `expect` is
//! `{ "ok": [ … ] }`, each link of the response's `Link` fields in the
//! order they were written, as `{ "target", "relations", "parameters" }`:
//! its target as written, its relations as the first `rel` names them, and
//! each parameter as its name in lower case and its value, empty where it
//! has none. Where the fields are refused, `expect` is its kind:
//! `too_long`, `too_many` or `malformed`. A case of `link/lenient/` says
//! `reading: lenient` in its `input`, and each link that cannot be read is
//! passed over. A case of `link/as-written/` says `reading: as_written`,
//! and each link is read as it is written, its target unchecked.
//!
//! A case of `next/` has `headers` and `page` in its `input`, the URL a
//! page of a listing was asked at, and `expect` is `{ "ok": <URL> }`, the
//! next page its `next` link names, resolved against the page, or
//! `{ "ok": null }` where none is named. Where it is refused, `expect` is
//! its kind: a kind of `link/`'s where the links cannot be read, or
//! `elsewhere` with `origin`, the origin the next page is at, which is left
//! out where the next page is at no origin. A case of `next/as-written/`
//! says `reading: as_written`, and a page not followed is `{ "ok": {
//! "untaken", "target", "origin" } }`: why, `unreadable` or `elsewhere`,
//! its target as written, and its origin, `null` where it has none.
//!
//! A case of `percent/` has `text` in its `input`.
//!
//! - `percent/encode/…`: `input` may add `kept`, ASCII characters kept as
//!   they are beside the unreserved ones, and `form: true`, which keeps
//!   what a form keeps in place of the unreserved ones: letters, digits and
//!   `*-._`. `expect` is `{ "ok": <text> }`, the text's UTF-8
//!   percent-encoded.
//! - `percent/form/…`: `expect` is `{ "ok": <text> }`, the text's UTF-8
//!   as a form writes a value: letters, digits and `*-._` as they are, a
//!   space as `+`, and every other byte escaped.
//! - `percent/decode/…`: `expect` is `{ "ok": [ … ] }`, the bytes the text
//!   decodes to, read leniently: a `%` that starts no escape is itself.
//! - `percent/text/…`: `expect` is `{ "ok": <text> }`, what the text
//!   decodes to read strictly, or `{ "ok": { "kind", "at" } }` where it is
//!   refused: `escape` at a `%` that starts no escape, or `text` where the
//!   bytes it decodes to are no UTF-8, `at` the byte of the text.
//!
//! A case of `form/` has `text` in its `input`, a form as it is written.
//!
//! - `form/read/…`: `input` may add `most_bytes` and `most_fields`, the
//!   limits it is read within, the reader's own where either is absent.
//!   `expect` is `{ "ok": { "fields", "repeated" } }`: each field's name
//!   and value in order, and the first name given more than once, or
//!   `null`. Where it is refused, `expect` is its kind: `too_long` or
//!   `too_many`.
//! - `form/get/…`: `input` adds `name`, and `expect` is `{ "ok": <value> }`,
//!   the value of the field of that name, `null` where there is none, or
//!   `repeated` where more than one field has it.
//!
//! A case of `token/check/` has `text` in its `input`, and `expect` is
//! `{ "ok": <bool> }`, whether the text is a token of RFC 9110, whole.
//!
//! A case of `segment/check/` has `text` in its `input`, and `expect` is
//! `{ "ok": <bool> }`, whether the text can be a whole segment of a path:
//! not empty, `.` or `..`.
//!
//! A case of `media/read/` has `text` in its `input`, a field read as a
//! media type, and may say `reading`: `strict`, as it is where it says
//! nothing, or `lenient`. `expect` is `{ "ok": null }` where it is none,
//! and otherwise `{ "ok": { "essence", "type", "subtype", "suffix",
//! "json", "xml", "parameters", "written" } }`: its type and subtype in
//! lower case, both and each, its structured syntax suffix or `null`,
//! whether it is JSON and whether it is XML, each parameter as its name in
//! lower case and its value as written, and the type as a `Content-Type`
//! writes it.
//!
//! A case of `cookie/` is a cookie read or written.
//!
//! - `cookie/set/…`: `input` has `text`, one `Set-Cookie` value. `expect`
//!   is `{ "ok": null }` where it is no cookie, and otherwise
//!   `{ "ok": { "name", "value", "expires", "max_age", "domain", "path",
//!   "secure", "http_only", "same_site" } }`, each attribute `null` where
//!   it has none: `expires` in seconds since 1970, `max_age` in seconds,
//!   `same_site` as `Strict`, `Lax` or `None`.
//! - `cookie/header/…`: `input` has `text`, a `Cookie` header, and
//!   `expect` is `{ "ok": [ … ] }`, each name and value in order.
//! - `cookie/write/…`: `input` has `name` and `value`, and may have
//!   `expires`, `max_age`, `domain`, `path`, `secure`, `http_only` and
//!   `same_site` as `cookie/set/` writes them. `expect` is
//!   `{ "ok": <the Set-Cookie value> }`, or the kind of the refusal:
//!   `name`, `value` or `attribute`.
//! - `cookie/pairs/…`: `input` has `pairs`, each a name and a value, and
//!   `expect` is `{ "ok": <the Cookie header> }`, or `name` or `value`.
//! - `cookie/jar/…`: a jar, keeping cookies by its `scope`, `origin` or
//!   `host` (`origin` where absent), holding at most `per_key` for one
//!   origin, or one domain by host, and `total` in all (50 and 3000 where
//!   absent), and refusing a `Domain` that is one of `public_suffixes` or
//!   has one label. `steps` are done in turn, each at `at`, in seconds
//!   since 1970, for `url`: where it has `set`, a list of `Set-Cookie`
//!   values each of which reads as a cookie, each is kept as the answer to
//!   a request to the URL set it; where it has none, a request to the URL
//!   is sent. `expect` is `{ "ok": [ … ] }`, one item for each step: for a
//!   `set`, a list of `kept` or the kind of the refusal for each cookie
//!   (`url`, `character`, `too_long`, `domain`, `public_suffix`, `secure`,
//!   `overwrite`, `same_site` or `prefix`); for a request, its `Cookie`
//!   header, or `null` where it carries none.
//!
//! A case of `idempotency/` is an `Idempotency-Key`.
//!
//! - `idempotency/new/…`: `input` has `key`. `expect` is `{ "ok": <key> }`
//!   where it is one, and `{ "ok": { "kind", "at" } }` where it is not:
//!   `empty`, `too_long` or `character`, at the byte of the fault.
//! - `idempotency/random/…`: `input` has `hex`, sixteen bytes in hex, and
//!   `expect` is `{ "ok": <the key they make> }`.
//! - `idempotency/read/…`: `input` has `headers`, and `expect` is
//!   `{ "ok": <the key a service reads> }`, or `null` where it reads none.
//!
//! A case of `unanswered/` is a way to go unanswered, by its `kind`:
//! `unsendable`, `refused`, `unconnected`, `broken` or `timed_out`.
//!
//! - `unanswered/kind/…`: `expect` is `{ "ok": { "unsent",
//!   "refused_before_sending", "connected" } }`, whether the request never
//!   left, was refused before it left, and made a connection.
//! - `unanswered/error/…`: `input` adds `url`, the URL as plain text,
//!   `reason`, the client's words, and `attempts`. `expect` is
//!   `{ "ok": { "kind", "url", "reason", "attempts", "connected" } }`: the
//!   URL and the reason with every credential withheld.
//!
//! A case of `call/` is a call to a JSON API.
//!
//! - `call/answer/…`: `input` has `status`, `headers` and `body`, the
//!   body's text, or `null` where it was longer than the request reads,
//!   and may say `reading`, how its `Content-Type` is read, as a case of
//!   `media/read/` does.
//!   `expect` is `{ "ok": { "body" } }`, the body handed to the caller's
//!   JSON reader, or `{ "ok": { "kind", "status", "said" } }` where it is
//!   refused: `status` where the status is no success, `too_long` or
//!   `not_json`, and what a refusal's body said, withheld and at most 300
//!   characters, or `null`.
//! - `call/request/…`: `input` has `headers`, those the request is given
//!   in order, and `body`, the JSON it sends. `expect` is `{ "ok": {
//!   "headers", "body" } }`, the headers it carries once it sends JSON, in
//!   order. Where a header given cannot be written as one header, `expect`
//!   is `{ "error", "at" }` for the first: `name`, a name that is no token
//!   of RFC 9110, at the byte of its name, or `value`, a value that is no
//!   field-value of it in ASCII (a control byte but a tab, a space or a tab
//!   at either end, or a byte past ASCII), at the byte of its value. The
//!   first refusal stays: the request is not sent, even where sending JSON
//!   sets its `Accept` in place of a refused one.
//!
//! A case of `authorization/read/` has `headers` in its `input`, and
//! `expect` is `{ "ok": null }` where a service reads no credentials from
//! them, and otherwise `{ "ok": { "scheme", "token68", "parameters",
//! "bearer", "basic" } }`: the scheme as written, the token68 or `null`,
//! each parameter as its name in lower case and its value, the bearer
//! token or `null`, and the basic user and password as a pair or `null`.
//! A case of `authorization/write/` has `user` and `password` in its
//! `input`, and may have `named`, the name the password is held under.
//! `expect` is `{ "ok": { "value", "shown" } }`, the `Authorization` value
//! of the `Basic` scheme in full and as it is shown, or `{ "ok": null }`
//! where the two cannot be written as one.
//!
//! A case of `credential/` has `credential` in its `input`, a token or a
//! key to be written into a header as it is, and may have `scheme`, the
//! word it is written under, `Bearer`, `Bot` or `token`, and `named`, the
//! name it is held under. `expect` is `{ "ok": { "value", "shown" } }`, the
//! header's value in full and as it is shown: the credential alone, or the
//! scheme, a space and the credential. Where it cannot be written,
//! `expect` is `{ "error", "at" }`: `empty`, or `character`, a byte that is
//! not printable ASCII or a space, or a space at an end, at the byte of
//! the fault.
//!
//! A case of `target/read/` has `target` in its `input`, a request's
//! target as its bytes arrived. `expect` is `{ "ok": { "path", "query",
//! "segments", "pairs" } }` where it is in the normal form: its path and
//! its query as they arrived, the query `null` where there is no `?`, each
//! segment of the path decoded once, and each query parameter as its name
//! and its value, `null` where it has no `=`. Where it is not,
//! `expect` is `{ "ok": { "kind", "at" } }`, the first rule it breaks, in
//! the order `TargetKind` lists them, and the byte that breaks it.
//!
//! A case of `poll/read/` is a listing read back by one poll. `input` has
//! `cursor`, what the poll before left: `{ "etag", "last_modified", "mark",
//! "seen" }`, each validator `null` where there is none, the mark an RFC
//! 3339 timestamp or `null`, and the ids seen, newest first. It has
//! `most_pages`, the most pages the poll reads, `remembered`, the most ids
//! the cursor keeps, `whole`, where it is `true`, that the read is whole:
//! it reads on whatever a page holds, a first poll's too, and asks for the
//! first page with no validators; and `pages`, each page the listing
//! answers in turn: `{ "status", "headers", "items", "after" }`, its items
//! each an id and the time it was made or last changed as the page writes
//! it, `null` where it writes none, and `after`, the page after it: `page`,
//! the next in the list, `unfollowed`, one the caller does not follow, or
//! `end`. The first page is weighed, and where it is a success each item it
//! lists is asked whether it is fresh to the poll; while one says to read
//! on, the page after it is named, and the read goes on to the page asked
//! for, if any. `expect` is `{ "ok": { "asked", "pages", "changed", "cut",
//! "newest", "found", "cursor" } }`: the headers the first page is asked
//! with, in order, how many pages were weighed, whether the listing
//! changed, whether the read was cut, the newest time an item read says,
//! the ids of the items fresh to the poll, in the order the pages listed
//! them, and the cursor the next poll reads with, as `cursor` writes one; a
//! time in `expect` is its nanoseconds since 1970 in decimal, or `null`.
//!
//! A case of `range/` is a byte range of RFC 9110 §14. Each byte's
//! position and each length is written as its decimal digits, in its input
//! and its answer alike, since one may be past 2⁵³.
//!
//! - `range/read/…`: `input` has `field`, a `Range`. `expect` is
//!   `{ "ok": { "ranges", "written" } }`: each range as `{ "first",
//!   "last", "suffix" }`, its first byte, its last and the length of a
//!   suffix, each `null` where it names none, and the field as it is
//!   written back. Where it is refused, `expect` is `{ "error", "at" }`:
//!   `unit`, `malformed`, `number`, `backwards` or `too_many`, at the byte
//!   of the field the fault is at.
//! - `range/content/…`: `input` has `field`, a `Content-Range`. `expect`
//!   is `{ "ok": { "first", "last", "complete", "written" } }`, the part's
//!   first and last byte, `null` in a `416`'s, the whole's length or
//!   `null` where it is not said, and the field as it is written back; or
//!   `{ "error", "at" }`, as `range/read/` has it, or `beyond` where the
//!   whole ends before the part.
//! - `range/answer/…`: `input` has `method`, `headers`, a request's, and
//!   `length`, the whole's. `expect` is `{ "ok": { "status",
//!   "content_range", "part" } }`: the status the whole answers with, its
//!   `Content-Range` or `null`, and the part sent as `{ "first", "last",
//!   "length" }`, or `null` where none is.
//! - `range/received/…`: `input` has `status` and `headers`, a response's,
//!   and may have `asked`, the one range the request asked for as a
//!   `Range` writes it after `bytes=`; it asked for the whole where it has
//!   none. `expect` is `{ "ok": "whole" }`, `{ "ok": { "first", "last",
//!   "complete", "written" } }`, the part that came back as
//!   `range/content/` holds it, or `{ "error" }`: `partial`, `whole`,
//!   `unsatisfiable`, `status`, `content_range` or `other_part`.
//!
//! A case of `local/admits/` is a request held to where a local API
//! listens: `input` has `listening`, `{ "port", "encrypted", "beyond",
//! "names" }`, its port, whether it is served over TLS, whether it is
//! offered past this machine and the names it answers to besides
//! loopback's, and `headers`, the request's. `expect` is `{ "ok": true }`
//! where it is let through, and `{ "error" }`, `host` or `origin`, where
//! it is refused.
//!
//! A case of `session/signed/` is flows sent one after another through one
//! session: `input` has `session`, `{ "opening", "sign_in", "header",
//! "refused_with" }`, how it is opened, `sign_in` where a `POST` to the URL
//! `sign_in` signs in and `handed` where the answer that refuses a request
//! hands it in the header `header`, the header it rides in, or `null`
//! where it rides in cookies, and the status that refuses it, or `null`
//! for `401` where it is signed in to and `409` where it is handed;
//! `runs`, the URLs each flow asks for in turn with `GET`; and `answers`,
//! `{ "status", "headers" }`, which answer the requests sent in the order
//! they are sent, each of them. `expect` is `{ "ok": { "sent", "runs" }
//! }`: each request sent, `{ "request", "cookie", "header" }`, its method
//! and URL, its `Cookie` and the header the session rides in, each `null`
//! where it carries none, and what each flow came to, `{ "found" }`, the
//! status each of its URLs was answered with, or `{ "error", "status" }`,
//! `refused` or `unopened` and the status of the answer that opened no
//! session.
//!
//! A case of `proxy/` is what a proxy in front of a server says.
//!
//! - `proxy/client/…`: `input` has `peer`, the address that connected,
//!   `headers`, the request's, `field`, the header its proxies name each
//!   client in, `Forwarded` or `X-Forwarded-For`, and `trusted`, the
//!   ranges of the proxies the caller trusts. `expect` is `{ "ok": {
//!   "address", "proto", "host" } }`: the client's address as it is
//!   written, and the scheme and the host a `Forwarded` element names
//!   with it, each `null` where none does.
//! - `proxy/end-to-end/…`: `input` has `headers`. `expect` is `{ "ok":
//!   [[name, value], …] }`, the headers a proxy passes on, in order.
//!
//! An error is its kind. A template is refused as `too_long`, `relative`,
//! `character`, `empty_segment`, `dot_segment`, `unclosed`, `unopened`,
//! `nested`, `name`, `repeated` or `adjacent`; it is not filled as
//! `missing`, `unknown`, `repeated`, `empty`, `dot` or `base`. A host name
//! is refused as `empty`, `too_long`, `empty_label`, `label_too_long`,
//! `character`, `hyphen` or `numeric`.

#[cfg(test)]
#[path = "vectors/poll.rs"]
mod poll;

#[cfg(test)]
#[path = "vectors/cookie.rs"]
mod cookie;

#[cfg(test)]
#[path = "vectors/local.rs"]
mod local;

#[cfg(test)]
#[path = "vectors/proxy.rs"]
mod proxy;

#[cfg(test)]
#[path = "vectors/range.rs"]
mod range;

#[cfg(test)]
#[path = "vectors/session.rs"]
mod session;

#[cfg(test)]
mod runner {
    use std::collections::BTreeMap;

    use lunarlight_http::base::{
        graphql_endpoint, has_login, host_and_port, origin_of, without_login,
    };
    use lunarlight_http::reference::resolve;
    use lunarlight_http::structured::{
        Bare, Item, Member, Parameters, StructuredError, parse_dictionary,
    };
    use lunarlight_http::{Authorization, HttpError, Method, Request, Target, UnansweredKind};
    use lunarlight_http::{
        Base, Headers, HostName, Link, MediaReading, MediaType, NextPage, NextPageError,
        PathTemplate, Plain, Response, Untaken, WrittenLink, http_date, mail_date,
    };
    use lunarlight_http::{Credential, IdempotencyKey};
    use lunarlight_http::{Form, form, host, percent};
    use lunarlight_secret::withheld::Quoted;
    use lunarlight_secret::{Secret, SecretText};
    use lunarlight_testkit::vectors::Vector;
    use serde::Deserialize;
    use serde_json::{Map, Value as Json, json};

    /// What a vector reads: the fields each kind of case uses.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct Input {
        pub(crate) template: Option<String>,
        pub(crate) name: Option<String>,
        pub(crate) other: Option<String>,
        pub(crate) paths: Option<Vec<String>>,
        pub(crate) values: Option<BTreeMap<String, String>>,
        pub(crate) base: Option<String>,
        pub(crate) reference: Option<String>,
        pub(crate) text: Option<String>,
        pub(crate) field: Option<String>,
        pub(crate) headers: Option<Vec<(String, String)>>,
        pub(crate) plain: Option<String>,
        pub(crate) endpoint: Option<bool>,
        pub(crate) url: Option<String>,
        pub(crate) status: Option<u16>,
        pub(crate) kept: Option<String>,
        pub(crate) form: Option<bool>,
        pub(crate) reading: Option<String>,
        pub(crate) value: Option<String>,
        pub(crate) expires: Option<i64>,
        pub(crate) max_age: Option<u32>,
        pub(crate) domain: Option<String>,
        pub(crate) path: Option<String>,
        pub(crate) secure: Option<bool>,
        pub(crate) http_only: Option<bool>,
        pub(crate) same_site: Option<String>,
        pub(crate) pairs: Option<Vec<(String, String)>>,
        pub(crate) key: Option<String>,
        pub(crate) hex: Option<String>,
        pub(crate) kind: Option<String>,
        pub(crate) reason: Option<String>,
        pub(crate) attempts: Option<u32>,
        pub(crate) body: Option<String>,
        pub(crate) target: Option<String>,
        pub(crate) scope: Option<String>,
        pub(crate) per_key: Option<std::num::NonZeroUsize>,
        pub(crate) total: Option<std::num::NonZeroUsize>,
        pub(crate) public_suffixes: Option<Vec<String>>,
        pub(crate) steps: Option<Vec<crate::cookie::JarStep>>,
        pub(crate) user: Option<String>,
        pub(crate) password: Option<String>,
        pub(crate) named: Option<String>,
        pub(crate) credential: Option<String>,
        pub(crate) scheme: Option<String>,
        pub(crate) authority: Option<String>,
        pub(crate) page: Option<String>,
        pub(crate) cursor: Option<lunarlight_testkit::vectors::PollCursor>,
        pub(crate) most_pages: Option<usize>,
        pub(crate) remembered: Option<usize>,
        pub(crate) whole: Option<bool>,
        pub(crate) pages: Option<Vec<crate::poll::Page>>,
        pub(crate) method: Option<String>,
        pub(crate) length: Option<String>,
        pub(crate) asked: Option<String>,
        pub(crate) peer: Option<String>,
        pub(crate) trusted: Option<Vec<String>>,
        pub(crate) listening: Option<crate::local::Place>,
        pub(crate) session: Option<crate::session::Setup>,
        pub(crate) runs: Option<Vec<Vec<String>>>,
        pub(crate) answers: Option<Vec<crate::session::Answered>>,
        pub(crate) version: Option<String>,
        pub(crate) most_bytes: Option<usize>,
        pub(crate) most_fields: Option<usize>,
    }

    /// The answer to a vector of `case`, as a vector holds it.
    fn answer(case: &str, input: &Input) -> Json {
        if case.starts_with("host/") {
            return host(case, input);
        }
        if case.starts_with("date/") {
            let text = input.text.as_deref().expect("the vector names a text");
            return json!({ "ok": http_date(text).map(jiff::Timestamp::as_second) });
        }
        if case.starts_with("mail-date/") {
            let text = input.text.as_deref().expect("the vector names a text");
            return json!({ "ok": mail_date(text).map(jiff::Timestamp::as_second) });
        }
        if case.starts_with("structured/dictionary/") {
            let field = input.field.as_deref().expect("the vector names a field");
            return match parse_dictionary(field) {
                Ok(members) => {
                    let members = members
                        .iter()
                        .map(|(key, member)| json!([key, member_of(member)]));
                    json!({ "ok": { "members": members.collect::<Vec<_>>() } })
                }
                Err(refused) => {
                    let StructuredError::Malformed { at } = refused else {
                        panic!("a dictionary is refused as malformed alone")
                    };
                    json!({ "ok": { "malformed": at } })
                }
            };
        }
        if case.starts_with("retry-after/") {
            let headers = input.headers.clone().expect("the vector names headers");
            let response = Response::new(429, Headers::received(headers), "");
            let wait = response.retry_after().map(|wait| wait.as_millis());
            let wait = wait.map(|wait| u64::try_from(wait).expect("a wait a vector holds"));
            return json!({ "ok": wait });
        }
        if case.starts_with("base/") {
            return base(case, input);
        }
        if case.starts_with("rate-limit/") {
            let headers = input.headers.clone().expect("the vector names headers");
            let status = input.status.expect("the vector names a status");
            let response = Response::new(status, Headers::received(headers), "");
            let wait = response.rate_limit_wait().map(|wait| wait.as_millis());
            let wait = wait.map(|wait| u64::try_from(wait).expect("a wait a vector holds"));
            return json!({ "ok": { "limited": response.rate_limited(), "wait": wait } });
        }
        if case.starts_with("announced/") {
            let headers = input.headers.clone().expect("the vector names headers");
            let status = input.status.expect("the vector names a status");
            let response = Response::new(status, Headers::received(headers), "");
            return json!({ "ok": response.announced_length() });
        }
        if let Some(answer) = value(case, input) {
            return answer;
        }
        if case.starts_with("resolve/") {
            let base = input.base.as_deref().expect("the vector names a base");
            let reference = input.reference.as_deref();
            let reference = reference.expect("the vector names a reference");
            return json!({ "ok": resolve(base, reference) });
        }
        let template = input
            .template
            .as_deref()
            .expect("the vector names a template");
        let template = match PathTemplate::new(template) {
            Ok(template) => template,
            Err(refused) => return json!({ "error": refused.kind() }),
        };
        let answered = if case.starts_with("template/check/") {
            Ok(json!({ "parameters": template.parameters().collect::<Vec<_>>() }))
        } else if case.starts_with("template/match/") {
            let paths = input.paths.as_ref().expect("the vector names paths");
            let matched = paths.iter().map(|path| {
                template.matches(path).map(|values| {
                    let values = values.into_iter();
                    let values = values.map(|(name, value)| (name.to_owned(), json!(value)));
                    Json::Object(values.collect::<Map<_, _>>())
                })
            });
            Ok(json!(matched.collect::<Vec<_>>()))
        } else if case.starts_with("template/fill/") {
            let values = input.values.as_ref().expect("the vector names values");
            let values = values.iter();
            match &input.base {
                Some(base) => template.under(base, values),
                None => template.fill(values),
            }
            .map(Json::from)
            .map_err(|refused| refused.kind())
        } else {
            panic!("{case} is no kind of case this runner knows");
        };
        match answered {
            Ok(answer) => json!({ "ok": answer }),
            Err(kind) => json!({ "error": kind }),
        }
    }

    /// The answer to a vector below `link/`.
    fn links(input: &Input) -> Json {
        let headers = input.headers.clone().expect("the vector names headers");
        let response = Response::new(200, Headers::received(headers), "");
        let shown = |links: Vec<Link>| links.iter().map(link_of).collect::<Vec<_>>();
        let read = match input.reading.as_deref() {
            None => response.links().map(shown),
            Some("lenient") => response.links_lenient().map(shown),
            Some("as_written") => response
                .links_as_written()
                .map(|links| links.iter().map(written_of).collect()),
            Some(other) => panic!("{other} is no reading of a link"),
        };
        match read {
            Ok(links) => json!({ "ok": links }),
            Err(refused) => json!({ "error": refused.kind() }),
        }
    }

    /// The answer to a vector below `next/`.
    fn next_page(input: &Input) -> Json {
        let headers = input.headers.clone().expect("the vector names headers");
        let page = input.page.as_deref().expect("the vector names a page");
        let response = Response::new(200, Headers::received(headers), "");
        if input.reading.as_deref() == Some("as_written") {
            return match response.next_page_as_written(page) {
                Ok(Some(NextPage::Untaken { link, why })) => json!({ "ok": {
                    "untaken": why.kind(),
                    "target": link.target_unchecked().expose().as_str(),
                    "origin": if let Untaken::Elsewhere(origin) = &why { origin.clone() } else { None },
                } }),
                Ok(Some(NextPage::At(url))) => json!({ "ok": url.expose().as_str() }),
                Ok(None) => json!({ "ok": null }),
                Err(refused) => json!({ "error": refused.kind() }),
            };
        }
        match response.next_page(page) {
            Ok(next) => json!({ "ok": next.map(|url| url.expose().to_string()) }),
            Err(NextPageError::Elsewhere(Some(origin))) => {
                json!({ "error": "elsewhere", "origin": origin })
            }
            Err(refused) => json!({ "error": refused.kind() }),
        }
    }

    /// A link, as a vector holds it.
    fn link_of(link: &Link) -> Json {
        shown_link(link.target(), link.relations(), link.parameters())
    }

    /// A link read as it is written, as a vector holds it.
    fn written_of(link: &WrittenLink) -> Json {
        shown_link(link.target_unchecked(), link.relations(), link.parameters())
    }

    /// A link's target, relations and parameters, as a vector holds them.
    fn shown_link<'l>(
        target: &SecretText,
        relations: impl Iterator<Item = &'l str>,
        parameters: impl Iterator<Item = &'l (String, SecretText)>,
    ) -> Json {
        let parameters = parameters.map(|(name, value)| json!([name, value.expose().as_str()]));
        json!({
            "target": target.expose().as_str(),
            "relations": relations.collect::<Vec<_>>(),
            "parameters": parameters.collect::<Vec<_>>(),
        })
    }

    fn member_of(member: &Member) -> Json {
        match member {
            Member::Item(item) => item_of(item),
            Member::InnerList(list) => json!({
                "inner": list.items.iter().map(item_of).collect::<Vec<_>>(),
                "parameters": parameters_of(&list.parameters),
            }),
        }
    }

    fn item_of(item: &Item) -> Json {
        json!({ "item": bare_of(&item.bare), "parameters": parameters_of(&item.parameters) })
    }

    fn parameters_of(parameters: &Parameters) -> Json {
        let each = parameters
            .iter()
            .map(|(key, bare)| json!([key, bare_of(bare)]));
        Json::Array(each.collect())
    }

    fn bare_of(bare: &Bare) -> Json {
        match bare {
            Bare::Integer(number) => json!({ "integer": number }),
            Bare::Decimal(decimal) => json!({ "decimal": decimal.thousandths() }),
            Bare::String(text) => json!({ "string": text }),
            Bare::Token(token) => json!({ "token": token }),
            Bare::Bytes(bytes) => json!({ "bytes": bytes }),
            Bare::Boolean(flag) => json!({ "boolean": flag }),
            Bare::Date(seconds) => json!({ "date": seconds }),
            Bare::DisplayString(text) => json!({ "display": text }),
        }
    }

    /// The answer to a vector of `base/`.
    fn base(case: &str, input: &Input) -> Json {
        if case.starts_with("base/authority/") {
            let authority = input
                .authority
                .as_deref()
                .expect("the vector names an authority");
            return match host_and_port(authority) {
                Ok((host, port)) => json!({ "ok": { "host": host, "port": port } }),
                Err(refused) => json!({ "error": refused.kind() }),
            };
        }
        if case.starts_with("base/origin/") {
            let url = input.url.as_deref().expect("the vector names a URL");
            return json!({ "ok": origin_of(url) });
        }
        if case.starts_with("base/login/") {
            let url = input.url.as_deref().expect("the vector names a URL");
            return json!({ "ok": { "login": has_login(url), "without": without_login(url) } });
        }
        if case.starts_with("base/graphql/") {
            let base = input.base.as_deref().expect("the vector names a base");
            let version = input.version.as_deref().expect("the vector names a version");
            return json!({ "ok": graphql_endpoint(base, version) });
        }
        if case.starts_with("base/below/") {
            let base = input.base.as_deref().expect("the vector names a base");
            let base = Base::new(base, Plain::Allowed).expect("the vector's base is one");
            let url = input.url.as_deref().expect("the vector names a URL");
            return json!({ "ok": base.holds(url) });
        }
        let text = input.text.as_deref().expect("the vector names a text");
        let plain = match input.plain.as_deref() {
            Some("refused") => Plain::Refused,
            Some("loopback") => Plain::Loopback,
            Some("allowed") => Plain::Allowed,
            other => panic!("no such plain: {other:?}"),
        };
        let read = if input.endpoint == Some(true) {
            Base::endpoint(text, plain)
        } else {
            Base::new(text, plain)
        };
        match read {
            Ok(base) => json!({ "ok": {
                "origin": base.origin(),
                "path": base.path(),
                "query": base.query(),
            } }),
            Err(refused) => json!({ "error": refused.kind() }),
        }
    }

    /// The answer to a vector of a value read or written alone, by the
    /// directory `case` is in; nothing for a case of another.
    fn value(case: &str, input: &Input) -> Option<Json> {
        let (kind, _) = case.split_once('/')?;
        Some(match kind {
            "link" => links(input),
            "next" => next_page(input),
            "unanswered" => unanswered(case, input),
            "call" => call(case, input),
            "authorization" if case.starts_with("authorization/write/") => basic(input),
            "authorization" => authorization(input),
            "credential" => credential(input),
            "target" => target(input),
            "idempotency" => idempotency(case, input),
            "cookie" if case.starts_with("cookie/jar/") => crate::cookie::jar(input),
            "cookie" if case.starts_with("cookie/set/") => crate::cookie::set(input),
            "cookie" => crate::cookie::answer(case, input),
            "media" => media(input),
            "percent" => percent(case, input),
            "form" => form(case, input),
            "poll" => crate::poll::answer(input),
            "local" => crate::local::answer(input),
            "proxy" => crate::proxy::answer(case, input),
            "range" => crate::range::answer(case, input),
            "session" => crate::session::answer(input),
            "token" => {
                let text = input.text.as_deref().expect("the vector names a text");
                json!({ "ok": lunarlight_http::is_token(text) })
            }
            "segment" => {
                let text = input.text.as_deref().expect("the vector names a text");
                json!({ "ok": lunarlight_http::is_segment_value(text) })
            }
            _ => return None,
        })
    }

    /// The answer to a vector below `target/`.
    fn target(input: &Input) -> Json {
        let raw = input.target.as_deref().expect("the vector names a target");
        match Target::read(raw) {
            Ok(target) => json!({ "ok": {
                "path": target.path(),
                "query": target.query(),
                "segments": target.segments(),
                "pairs": target.pairs(),
            } }),
            Err(refused) => json!({ "ok": { "kind": refused.kind(), "at": refused.at() } }),
        }
    }

    /// The answer to a vector below `credential/`.
    fn credential(input: &Input) -> Json {
        let text = input
            .credential
            .clone()
            .expect("the vector names a credential");
        let held = match &input.named {
            Some(name) => Secret::named(name.clone(), text),
            None => Secret::new(text),
        };
        let credential = match Credential::new(held) {
            Ok(credential) => credential,
            Err(refused) => return json!({ "error": refused.kind(), "at": refused.at() }),
        };
        // A scheme is a word of the caller's code, so the vectors name the
        // ones the crates write.
        let value = match input.scheme.as_deref() {
            None => credential.value(),
            Some("Bearer") => credential.under("Bearer"),
            Some("Bot") => credential.under("Bot"),
            Some("token") => credential.under("token"),
            Some(other) => panic!("{other} is no scheme the vectors write"),
        };
        json!({ "ok": { "value": value.expose().as_str(), "shown": value.redacted() } })
    }

    /// The answer to a vector below `authorization/write/`.
    fn basic(input: &Input) -> Json {
        let password = input.password.clone().expect("the vector names a password");
        let password = match &input.named {
            Some(name) => Secret::named(name.clone(), password),
            None => Secret::new(password),
        };
        let user = input.user.as_deref().expect("the vector names a user");
        let written = Authorization::basic_header(user, &password)
            .map(|value| json!({ "value": value.expose().as_str(), "shown": value.redacted() }));
        json!({ "ok": written })
    }

    /// The answer to a vector below `authorization/read/`.
    fn authorization(input: &Input) -> Json {
        let headers = input.headers.clone().expect("the vector names headers");
        let read = Authorization::read(&Headers::received(headers)).map(|credentials| {
            let parameters = credentials
                .parameters()
                .map(|(name, value)| json!([name, value.expose()]));
            json!({
                "scheme": credentials.scheme(),
                "token68": credentials.token68().map(Secret::expose),
                "parameters": parameters.collect::<Vec<_>>(),
                "bearer": credentials.bearer().map(Secret::expose),
                "basic": credentials
                    .basic()
                    .map(|(user, password)| json!([user.expose(), password.expose()])),
            })
        });
        json!({ "ok": read })
    }

    /// The answer to a vector of `case` below `call/`.
    fn call(case: &str, input: &Input) -> Json {
        let headers = input.headers.clone().expect("the vector names headers");
        let body = input.body.clone();
        if case.starts_with("call/request/") {
            let mut request = Request::new(Method::Post, SecretText::plain("https://api.example/"));
            for (name, value) in headers {
                request = request.header(name, SecretText::plain(value));
            }
            let request = request.json(body.expect("a request's body"));
            if let Some(refused) = request.headers.unsendable() {
                return json!({ "error": refused.kind(), "at": refused.at() });
            }
            let headers = request
                .headers
                .iter()
                .map(|(name, value)| json!([name, value.expose().as_str()]));
            return json!({ "ok": {
                "headers": headers.collect::<Vec<_>>(),
                "body": String::from_utf8(request.body).expect("UTF-8"),
            } });
        }
        assert!(
            case.starts_with("call/answer/"),
            "{case} is no kind of case this runner knows"
        );
        let status = input.status.expect("the vector names a status");
        let response = Response {
            status,
            headers: Headers::received(headers),
            body: body.map(String::into_bytes),
        };
        match response.json_body(reading(input)) {
            Ok(body) => json!({ "ok": { "body": String::from_utf8_lossy(body) } }),
            Err(refused) => json!({ "ok": {
                "kind": refused.kind(),
                "status": refused.status(),
                "said": refused.said().map(Quoted::as_str),
            } }),
        }
    }

    /// The answer to a vector of `case` below `unanswered/`.
    fn unanswered(case: &str, input: &Input) -> Json {
        let named = input.kind.as_deref().and_then(UnansweredKind::named);
        let kind = named.unwrap_or_else(|| panic!("no way to go unanswered: {:?}", input.kind));
        if case.starts_with("unanswered/kind/") {
            return json!({ "ok": {
                "unsent": kind.unsent(),
                "refused_before_sending": kind.refused_before_sending(),
                "connected": kind.connected(),
            } });
        }
        assert!(
            case.starts_with("unanswered/error/"),
            "{case} is no kind of case this runner knows"
        );
        let url = SecretText::plain(input.url.clone().expect("the vector names a URL"));
        let reason = input.reason.as_deref().expect("the vector names a reason");
        let attempts = input.attempts.expect("the vector names the attempts");
        let error = HttpError::new(kind, &url, reason).after(attempts);
        json!({ "ok": {
            "kind": error.kind(),
            "url": error.url(),
            "reason": error.reason(),
            "attempts": error.attempts(),
            "connected": error.connected(),
        } })
    }

    /// The answer to a vector of `case` below `idempotency/`.
    fn idempotency(case: &str, input: &Input) -> Json {
        if case.starts_with("idempotency/random/") {
            let hex = input.hex.as_deref().expect("the vector names bytes");
            let bytes = lunarlight_testkit::vectors::unhex(hex).expect("hex");
            let bytes: [u8; 16] = bytes.try_into().expect("sixteen bytes");
            return json!({ "ok": IdempotencyKey::from_random(bytes).as_str() });
        }
        if case.starts_with("idempotency/read/") {
            let headers = input.headers.clone().expect("the vector names headers");
            let read = IdempotencyKey::read(&Headers::received(headers));
            return json!({ "ok": read.as_ref().map(IdempotencyKey::as_str) });
        }
        assert!(
            case.starts_with("idempotency/new/"),
            "{case} is no kind of case this runner knows"
        );
        let key = input.key.as_deref().expect("the vector names a key");
        match IdempotencyKey::new(key) {
            Ok(key) => json!({ "ok": key.as_str() }),
            Err(refused) => json!({ "ok": { "kind": refused.kind(), "at": refused.at() } }),
        }
    }

    /// How the vector says a media type is read: strictly where it says
    /// nothing.
    fn reading(input: &Input) -> MediaReading {
        match input.reading.as_deref() {
            None | Some("strict") => MediaReading::Strict,
            Some("lenient") => MediaReading::Lenient,
            Some(other) => panic!("{other} is no reading"),
        }
    }

    /// The answer to a vector below `media/`.
    fn media(input: &Input) -> Json {
        let text = input.text.as_deref().expect("the vector names a text");
        let read = MediaType::read(text, reading(input)).map(|media| {
            json!({
                "essence": media.essence(),
                "type": media.kind(),
                "subtype": media.subtype(),
                "suffix": media.suffix(),
                "json": media.is_json(),
                "xml": media.is_xml(),
                "parameters": media.parameters().collect::<Vec<_>>(),
                "written": media.to_string(),
            })
        });
        json!({ "ok": read })
    }

    /// The answer to a vector of `case` below `percent/`.
    fn percent(case: &str, input: &Input) -> Json {
        let text = input.text.as_deref().expect("the vector names a text");
        if case.starts_with("percent/encode/") {
            let kept = input.kept.as_deref().unwrap_or_default();
            let base = if input.form == Some(true) {
                percent::Kept::FORM
            } else {
                percent::Kept::UNRESERVED
            };
            let kept = base.with(kept.as_bytes());
            return json!({ "ok": percent::encode(text.as_bytes(), kept) });
        }
        if case.starts_with("percent/form/") {
            return json!({ "ok": percent::form(text.as_bytes()) });
        }
        if case.starts_with("percent/decode/") {
            return json!({ "ok": percent::decode(text) });
        }
        assert!(
            case.starts_with("percent/text/"),
            "{case} is no kind of case this runner knows"
        );
        match percent::decode_text(text) {
            Ok(text) => json!({ "ok": text }),
            Err(refused) => json!({ "ok": { "kind": refused.kind(), "at": refused.at() } }),
        }
    }

    /// The answer to a vector of `case` below `form/`.
    fn form(case: &str, input: &Input) -> Json {
        let text = input.text.as_deref().expect("the vector names a text");
        let mut limits = form::Limits::new();
        if let Some(bytes) = input.most_bytes {
            limits = limits.bytes(bytes);
        }
        if let Some(fields) = input.most_fields {
            limits = limits.fields(fields);
        }
        let read = match Form::read(text.as_bytes(), limits) {
            Ok(read) => read,
            Err(refused) => return json!({ "error": refused.kind() }),
        };
        if case.starts_with("form/get/") {
            let name = input.name.as_deref().expect("the vector names a field");
            return match read.get(name) {
                Ok(value) => json!({ "ok": value.map(|value| value.expose().clone()) }),
                Err(refused) => json!({ "error": refused.kind() }),
            };
        }
        assert!(
            case.starts_with("form/read/"),
            "{case} is no kind of case this runner knows"
        );
        let fields: Vec<Json> = read
            .fields()
            .map(|(name, value)| json!([name, value.expose()]))
            .collect();
        json!({ "ok": { "fields": fields, "repeated": read.repeated() } })
    }

    /// The answer to a vector of `case` below `host/`.
    fn host(case: &str, input: &Input) -> Json {
        let text = input.name.as_deref().expect("the vector names a host name");
        if case.starts_with("host/special/") {
            return json!({ "ok": {
                "special_use": host::special_use(text),
                "customary": host::customary(text),
            } });
        }
        let read = HostName::new(text);
        if case.starts_with("host/read/") {
            match read {
                Ok(name) => json!({ "ok": {
                    "folded": name.folded(),
                    "rooted": name.is_rooted(),
                    "labels": name.labels().collect::<Vec<_>>(),
                } }),
                Err(refused) => json!({ "error": refused.kind() }),
            }
        } else if case.starts_with("host/refused/") {
            let refused = read.expect_err("the vector names a text that is refused");
            json!({ "ok": { "kind": refused.kind(), "at": refused.at() } })
        } else if case.starts_with("host/same/") {
            let other = input.other.as_deref().expect("the vector names another");
            let other = HostName::new(other).expect("the other is a host name");
            json!({ "ok": read.expect("the name is a host name") == other })
        } else {
            panic!("{case} is no kind of case this runner knows");
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/http"),
            "http",
            |vector: Vector<Input>| {
                let answer = answer(&vector.case, &vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
