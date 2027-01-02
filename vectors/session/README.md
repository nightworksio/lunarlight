# session

A cookie session's core: the opaque id a browser holds and the key the
store keeps it under, where a session stands against its idle and
absolute limits, and the check that a request which changes something
was sent by the application's own pages. An implementation in any
language that answers every case here keeps, ends and guards sessions as
the crate does.

Every id and key a case expects was worked out by Python's `base64` and
`hashlib` from the drawn bytes, and every standing and every decision of
the cross-site check is written by hand from the rules below, so no case
expects what an implementation under test made itself. No value here is
a credential.

## The id and its key

An id is 32 random bytes in base64url, RFC 4648's alphabet of section 5
without padding: 43 characters. Its key is `sha256:` and the 64 lowercase
hex digits of the SHA-256 of the id's UTF-8.

The key of whatever a cookie presents is worked out the same way, so a
presented value the store does not hold is looked up and found missing. A
kept key is read back only as it is written: capitals, another prefix, or
another number of digits are `bad_key`.

## Its limits

`created`, `seen` and `now` are instants in RFC 3339, each read to its
whole second. A session is kept 7 200 seconds unused and 86 400 seconds at
all unless the case names `idle` or `absolute`. At `now`, a session signed in to at `created` and last
written as used at `seen` is:

1. `expired` where `now` is `created` and its absolute lifetime or later,
   which is asked first;
2. `idle` where `now` is `seen` and its idle time or later;
3. `touch` where `now` is `seen` and the touch time or later: 60 seconds,
   or half the idle time where that is less, rounded down; its last use
   is written again;
4. `live` otherwise.

`left` is the seconds from `now` to `created` and the absolute lifetime,
and 0 once that is past: what the cookie's `Max-Age` says. Past 2⁵³ − 1
it is written `{ "$integer": "<decimal>" }`, which no double tells apart
from its neighbour.

## The cross-site check

`origins` are the application's, each read as a browser's `Origin` names
one: the scheme, `https` or `http`, the host in lowercase, and the port
where it is not the scheme's own. One that is no such URL is
`bad_origin`.

A header a request carries is written `null` where it is absent, a
string where it is sent once, and a list where it is sent more often; a
value of anything but visible ASCII and tabs is none a browser sent. Of
a request of `method`:

1. `GET`, `HEAD`, `OPTIONS` and `TRACE`, compared as written, change
   nothing and are `own`;
2. a `Sec-Fetch-Site` (`site`) of `same-origin` or `none` is `own`;
3. an `Origin` sent once as text is `own` where it is one of the
   application's origins, read as they are; any other `Origin`, `null`,
   one sent twice and one that is not text among them, is refused as
   `cross_origin`;
4. a `Sec-Fetch-Site` with no `Origin` is `cross_origin`;
5. a request that says neither is `unsaid`: let through where it carries
   no session, so the case names no `form`, and where `form.presented` is
   `form.expected`, compared byte for byte; refused as `form_token`
   where it is anything else or `null`, and wherever `form.expected` is
   empty, which is no token.

## The cases

| Directory | `input` | `expect.ok` |
|-----------|---------|-------------|
| `id/` | `drawn`: the random bytes, in hex | `id` and `key`; `unrandom` where fewer than 32 bytes were drawn |
| `key/` | `presented`, what a cookie carried, or `written`, a kept key | `key` |
| `standing/` | `created`, `seen`, `now`, and `idle` and `absolute` in seconds where named | `standing`: `live`, `touch`, `idle` or `expired`; and `left` |
| `site/` | `origins`, `method`, `site`, `origin`, and `form`: `expected` and `presented`, where the request carries a session | `sent`: `own` or `unsaid` |

`expect.error` is the `snake_case` kind of the refusal: `cross_origin`,
`form_token`, `bad_key`, `bad_origin` or `unrandom`.
