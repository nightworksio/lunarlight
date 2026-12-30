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
//! A case of `mail-date/` is one, the text read as an RFC 5322 date. A
//! case of `date-write/` has `seconds`, and `expect` is the HTTP date of
//! that second, `null` where none is written.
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
//! A case of `refusal/` has `status` and `headers` in its `input`, and
//! `expect` is `{ "ok": <kind> }`, the name of the refusal the response is
//! by its status and headers alone, or `{ "ok": null }` where it succeeded.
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
//! A case of `percent/text/` has `text` in its `input`. `expect` is
//! `{ "ok": <text> }`, what the text decodes to read strictly, or
//! `{ "ok": { "kind", "at" } }` where it is refused: `escape` at a `%` that
//! starts no escape, or `text` where the bytes it decodes to are no UTF-8,
//! `at` the byte of the text. What a text is encoded to, and decoded to
//! read leniently, is `vectors/encoding/`'s.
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
//! A case of `multipart/` is a form posted as `multipart/form-data`.
//!
//! - `multipart/read/…`: `input` has `boundary` and `body`, the body's
//!   text, and may have `most_bytes`, `most_parts`, `most_header_bytes`,
//!   `most_part_bytes` and `most_name_bytes`, the limits it is read
//!   within, the reader's own where one is absent. `expect` is `{ "ok":
//!   { "parts", "repeated" } }`: each part in order as `{ "name",
//!   "file_name", "safe_name", "content_type", "headers", "content", "at"
//!   }`, its file's name as sent and where it is safe as one, each `null`
//!   where there is none, its one `Content-Type` or `null`, each header as
//!   its name in lower case and its value, its content as text and the
//!   byte of the body it starts at; and the first name given more than
//!   once, or `null`. Where it is refused, `expect` is `{ "error", "at",
//!   "part" }`: `too_long`, `unopened`, `delimiter`, `after_close`,
//!   `too_many`, `header_too_long`, `header`, `disposition`,
//!   `name_too_long`, `part_too_long` or `unclosed`, the byte of the body
//!   the fault is at, and the part it is in, counted from 0 and left out
//!   where it is in none.
//! - `multipart/get/…`: `input` adds `name`, and `expect` is `{ "ok":
//!   <content> }`, the content of the part of that name, `null` where
//!   there is none, or `repeated` at the second part that has it.
//! - `multipart/boundary/…`: `input` has `content_type`, and `expect` is
//!   `{ "ok": <boundary> }`, the boundary it names as the type of a form
//!   in parts, or `null` where it names none.
//! - `multipart/name/…`: `input` has `text`, and `expect` is `{ "ok":
//!   <bool> }`, whether the text is safe as a file's name: one segment of
//!   a path.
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
//! A case of `coding/` is an answer's content coding.
//!
//! - `coding/choose/…`: `input` has `offered`, the codings a server has the
//!   answer in, the one it likes best first, and `field`, the request's
//!   `Accept-Encoding`, left out where it has none. `expect` is `{ "ok":
//!   <the one chosen> }`, as `offered` writes it, or `{ "ok": null }`.
//! - `coding/vary/…`: `input` has `name`, the header a choice was made by,
//!   and `field`, the answer's `Vary` where it has one. `expect` is `{
//!   "ok": <the Vary> }`.
//! - `coding/weakened/…`: `input` has `text`, the `ETag` of other bytes.
//!   `expect` is `{ "ok": <the ETag> }`, or `{ "ok": null }` where the text
//!   is none.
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
//!   absent), and refusing a `Domain` that has one label or that the rules
//!   make a public suffix: those of the Public Suffix List the `psl` feature
//!   carries where `public_suffix_list` is `true`, and `public_suffixes`,
//!   each a line of the list as its file writes it. `steps` are done in
//!   turn, each at `at`, in seconds since 1970, for `url`: where it has
//!   `set`, a list of `Set-Cookie` values each of which reads as a cookie,
//!   each is kept as the answer to a request to the URL set it; where it
//!   has none, a request to the URL is sent. `expect` is `{ "ok": [ … ] }`, one item for each step: for a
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
//!   body's text, or `null` where it was longer than was read, and then
//!   `most_bytes`, the most bytes of it that were read, which the client
//!   that read it names on the response, left out where it was read
//!   within no limit; and may say `reading`, how its
//!   `Content-Type` is read, as a case of `media/read/` does.
//!   `expect` is `{ "ok": { "body" } }`, the body handed to the caller's
//!   JSON reader, or `{ "ok": { "kind", "status", "said", "most_bytes" } }`
//!   where it is refused: `status` where the status is no success,
//!   `too_long` or `not_json`, what a refusal's body said, withheld and at
//!   most 300 characters, or `null`, and for `too_long` the most bytes that
//!   were read, the limit that held, or `null` for another kind or where
//!   no limit held.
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
//! - `call/unsendable/…`: `input` has `url`, the request's URL, and
//!   `headers`, plain, given in order; then the header `name`, whose value
//!   is the plain `text` followed by the secret `value`, named `named`, or
//!   with no name where that is left out. `expect` is `{ "ok": null }`
//!   where the request is sent, and otherwise `{ "ok": { "kind", "at",
//!   "secret", "says", "reason" } }` for the first header given that cannot
//!   be written: its kind and byte as `call/request/` has them, the name of
//!   the secret the fault is in, or `null` where it is in plain text, in a
//!   secret with no name, or in a name, what the refusal says, and the
//!   reason of the `unsendable` error the request goes unanswered with.
//!   Neither names the value.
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
//! where the two cannot be written as one. One of `credential/header/`,
//! `credential/lines/`, `credential/drawn/` or `credential/names/` is of a
//! header's name, and has what `vectors/bound.rs` says of it.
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
//! A case of `bound/` has `url`, `value` and `carried` in its `input`: a
//! request to that URL carrying secrets of that value, each a `{ "name",
//! "hosts", "plain", "in" }`: its name or `null`, the hosts it is bound to
//! or `null` for none, whether the binding takes plain `http`, and where
//! the request holds it, `bearer`, `header`, `basic`, `query` or `body`.
//! `expect` is `{ "ok": { "refused", "unsendable", "printed" } }`.
//! `refused` is what `Request::misdirected` answers, `null` or `{ "kind",
//! "secret", "host" }`: `hostless`, `unlisted` or `plain`, the secret's
//! name and the host as it is matched, each `null` where there is none.
//! `unsendable` is the kind `Request::unsendable` refuses the request by,
//! or `null`, and `printed` whether `value` stands in any rendering of the
//! request or of either refusal, which it never does.
//!
//! - `bound/request/…`: the request is held to its own URL.
//! - `bound/redirect/…`: `input` adds `to`, the URL a redirect leads to,
//!   and `refused` is what `Request::misdirected_to` answers for it.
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
//! "seen" }`, each validator `null` where there is none, the mark an RFC 3339
//! timestamp or `null`, and the ids seen, newest first. It has `most_pages`,
//! the most pages the poll reads, `remembered`, the most ids the cursor keeps,
//! `whole`, where it is `true`, that the read is whole: it reads on whatever a
//! page holds, a first poll's too, and asks for the first page with no
//! validators, or with the cursor's where `conditional` is `true` beside it;
//! and `pages`, each page the listing answers in turn: `{ "status", "headers",
//! "items", "after" }`, its items each an id and the time it was made or last
//! changed as the page writes it, `null` where it writes none, and `after`, the
//! page after it: `page`, the next in the list, `unfollowed`, one the caller
//! does not follow, or `end`. The first page is weighed, and where it is a
//! success each item it lists is asked whether it is fresh to the poll; while
//! one says to read on, the page after it is named, and the read goes on to the
//! page asked for, if any. `expect` is `{ "ok": { "asked", "pages", "changed",
//! "cut", "newest", "found", "cursor" } }`: the headers the first page is asked
//! with, in order, how many pages were weighed, whether the listing changed,
//! whether the read was cut, the newest time an item read says, the ids of the
//! items fresh to the poll, in the order the pages listed them, and the cursor
//! the next poll reads with, as `cursor` writes one; a time in `expect` is its
//! nanoseconds since 1970 in decimal, or `null`.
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
//! it is refused. A case of `local/host/` asks for its `Host` alone, and
//! one of `local/origin/` for its `Origin` alone. One of `local/url/` asks
//! whether a request to `url` stays on this machine.
//!
//! A case of `session/signed/` is flows sent one after another through one
//! session: `input` has `session`, `{ "opening", "sign_in", "header",
//! "refused_with", "hosts"? }`, how it is opened, `sign_in` where a `POST`
//! to the URL `sign_in` signs in and `handed` where the answer that refuses
//! a request hands it in the header `header`, the header it rides in, or
//! `null` where it rides in cookies, the status that refuses it, or `null`
//! for `401` where it is signed in to and `409` where it is handed, and,
//! where it has them, the hosts its token goes to and is taken from, over
//! `https` alone, in place of the sign-in's or the first that handed it;
//! `runs`, the URLs each flow asks for in turn with `GET`; and `answers`,
//! `{ "status", "headers" }`, which answer the requests sent in the order
//! they are sent, each of them. `expect` is `{ "ok": { "sent", "runs" }
//! }`: each request sent, `{ "request", "cookie", "header", "misdirected"
//! }`, its method and URL, its `Cookie` and the header the session rides
//! in, each `null` where it carries none, and the kind of refusal of a
//! token it carries where no client sends it, `unlisted` or `plain`, or
//! `null`, and what each flow came to, `{ "found" }`, the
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
//! A case of `security/write/` has `security` in its `input`, the security
//! headers of an answer: the strict set, changed by what the case names.
//! `csp` is a policy's directives in order, each its name and its sources;
//! a source is a word, `self`, `https`, `data`, `blob`, `nonce`,
//! `strict-dynamic`, `wasm-unsafe-eval`, `unsafe-inline` or `unsafe-eval`,
//! or an object of a `host`, with a `port` or none, of a name every host
//! `under` it is let in by, or of a digest, `sha256`, `sha384` or
//! `sha512`, in hexadecimal. A directive may instead be
//! `upgrade-insecure-requests` or `require-trusted-types-for`, of no
//! sources, `trusted-types`, of the names of the policies a page may make,
//! or `report-to`, of the one group it reports to. `hsts` is `{ "max_age",
//! "subdomains" }`, in seconds; `referrer` a policy; `framing` who may
//! frame a page, nobody where it is empty, `self`, or hosts; `opener` and
//! `resource` a policy each; `permissions` each feature and who may use
//! it, `*` for anyone or a list, empty for nobody and otherwise `self` and
//! the hosts besides; `reporting` each group and the URL of its endpoint;
//! and `without` the names of the parts left out, last. `nonce` is the 16
//! bytes of the answer's nonce in hexadecimal, and `encrypted` whether the
//! client's connection is over TLS. `expect` is `{ "ok": [[name, value],
//! …] }`, each header in order, or `{ "error": "name" }` where a name it
//! gives is held to a grammar it breaks.
//!
//! A case of `quota/policy/` or `quota/standing/` has `limits` in its
//! `input`, each `{ "name", "count", "window" }`: its name, what it allows
//! or what is left of it, and its window in milliseconds, left out where it
//! has none. `expect` is `{ "ok": <field> }`, the value of
//! `RateLimit-Policy` or of `RateLimit`, `null` where none is written.
//!
//! A case of `retirement/write/` has `retirement` in its `input`, `{
//! "since", "sunset", "successor", "documentation" }`, all but the first of
//! which may be left out. `expect` is `{ "ok": [[name, value], …] }`, each
//! header in order, or its kind where it is refused: `moment`, `order` or
//! `target`.
//!
//! A case of `cache-control/` is what an answer says of being kept.
//!
//! - `cache-control/write/…`: `input` has `directives`, each its name, or
//!   its name and its seconds. `expect` is `{ "ok": <value> }`, or its kind
//!   where they are refused: `empty`, `repeated` or `contradiction`.
//! - `cache-control/read/…`: `input` has `value`, the header's. `expect` is
//!   `{ "ok": <value> }`, the same written anew, or `null` where it is not
//!   read.
//! - `cache-control/unshared/…`: `input` has `value`. `expect` is `{ "ok":
//!   <value> }`, what is said in its place of an answer that is one
//!   client's alone.
//!
//! A case of `entity-tag/read/` has `text`, and `expect` is `{ "ok": {
//! "weak", "written" } }`, `null` where it is no tag. One of
//! `entity-tag/sha256/` has `hex`, a body's digest, and `expect` is the tag.
//!
//! A case of `conditions/` weighs a request against the version a server
//! holds, `revision`, `{ "tag", "modified" }`, its `ETag` and the second it
//! was last changed at, each left out where it is not known, and `null`
//! where there is no version.
//!
//! - `conditions/weigh/…`: `input` has `method` and `headers` too.
//!   `expect` is `{ "ok": <name> }`: `holds`, `not_modified` or `failed`.
//! - `conditions/part/…`: the same input. `expect` is `{ "ok": <bool> }`,
//!   whether a part may be answered as the `If-Range` has it.
//! - `conditions/written/…`: `expect` is `{ "ok": [[name, value], …] }`,
//!   the headers that say the version.
//! - `conditions/kept/…`: `input` has `names`, the headers of a `200`, and
//!   `tagged`. `expect` is `{ "ok": [name, …] }`, those its `304` carries.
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
#[path = "vectors/security.rs"]
mod security;

#[cfg(test)]
#[path = "vectors/kept.rs"]
mod kept;

#[cfg(test)]
#[path = "vectors/cookie.rs"]
mod cookie;

#[cfg(test)]
#[path = "vectors/coding.rs"]
mod coding;

#[cfg(test)]
#[path = "vectors/local.rs"]
mod local;

#[cfg(test)]
#[path = "vectors/proxy.rs"]
mod proxy;

#[cfg(test)]
#[path = "vectors/multipart.rs"]
mod multipart;

#[cfg(test)]
#[path = "vectors/range.rs"]
mod range;

#[cfg(test)]
#[path = "vectors/session.rs"]
mod session;

#[cfg(test)]
#[path = "vectors/link.rs"]
mod link;

#[cfg(test)]
#[path = "vectors/structured.rs"]
mod structured;

#[cfg(test)]
#[path = "vectors/call.rs"]
mod call;

#[cfg(test)]
#[path = "vectors/bound.rs"]
mod bound;

#[cfg(test)]
#[path = "vectors/input.rs"]
mod input;

#[cfg(test)]
mod runner {
    use lunarlight_http::base::{
        graphql_endpoint, has_login, host_and_port, origin_of, without_login,
    };
    use lunarlight_http::reference::resolve;
    use lunarlight_http::{Authorization, HttpError, Target, UnansweredKind};
    use lunarlight_http::{
        Base, Headers, HostName, MediaReading, MediaType, PathTemplate, Plain, Response, http_date,
        mail_date, write_http_date,
    };
    use lunarlight_http::{Credential, IdempotencyKey, Refusal};
    use lunarlight_http::{Form, form, host, percent};
    use lunarlight_secret::{Secret, SecretText};
    use lunarlight_testkit::vectors::Vector;
    use serde_json::{Map, Value as Json, json};

    pub(crate) use crate::input::Input;

    /// The answer to a vector of `case`, as a vector holds it.
    fn answer(case: &str, input: &Input) -> Json {
        if case.starts_with("host/") {
            return host(case, input);
        }
        if case.starts_with("date/") {
            let text = input.text.as_deref().expect("the vector names a text");
            return json!({ "ok": http_date(text).map(jiff::Timestamp::as_second) });
        }
        if case.starts_with("date-write/") {
            let seconds = input.seconds.expect("the vector names a second");
            let at = jiff::Timestamp::from_second(seconds).ok();
            return json!({ "ok": at.and_then(write_http_date) });
        }
        if case.starts_with("mail-date/") {
            let text = input.text.as_deref().expect("the vector names a text");
            return json!({ "ok": mail_date(text).map(jiff::Timestamp::as_second) });
        }
        if case.starts_with("structured/dictionary/") {
            return crate::structured::dictionary(input);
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
        if case.starts_with("refusal/") {
            let headers = input.headers.clone().expect("the vector names headers");
            let status = input.status.expect("the vector names a status");
            let response = Response::new(status, Headers::received(headers), "");
            return json!({ "ok": response.refusal().map(Refusal::name) });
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
            let version = input
                .version
                .as_deref()
                .expect("the vector names a version");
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
            "link" => crate::link::answer(input),
            "next" => crate::link::next_page(input),
            "unanswered" => unanswered(case, input),
            "call" => crate::call::answer(case, input),
            "authorization" if case.starts_with("authorization/write/") => basic(input),
            "authorization" => authorization(input),
            "credential" => crate::bound::header(case, input).unwrap_or_else(|| credential(input)),
            "bound" => crate::bound::answer(case, input),
            "target" => target(input),
            "idempotency" => idempotency(case, input),
            "cookie" if case.starts_with("cookie/jar/") => crate::cookie::jar(input),
            "cookie" if case.starts_with("cookie/set/") => crate::cookie::set(input),
            "cookie" => crate::cookie::answer(case, input),
            "media" => media(input),
            "percent" => percent(case, input),
            "form" => form(case, input),
            "multipart" => crate::multipart::answer(case, input),
            "poll" => crate::poll::answer(input),
            "local" => crate::local::answer(case, input),
            "coding" => crate::coding::answer(case, input),
            "proxy" => crate::proxy::answer(case, input),
            "quota" | "retirement" | "security" => crate::security::answer(case, input),
            "cache-control" | "entity-tag" | "conditions" => crate::kept::answer(case, input),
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
        let held = Secret::named_if(input.named.as_deref(), text);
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
        let password = Secret::named_if(input.named.as_deref(), password);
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
    pub(crate) fn reading(input: &Input) -> MediaReading {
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

    /// The answer to a vector of `case` below `percent/text/`.
    fn percent(case: &str, input: &Input) -> Json {
        let text = input.text.as_deref().expect("the vector names a text");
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
