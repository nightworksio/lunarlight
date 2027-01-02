# lunarlight-secret

A secret's value, which nothing prints, and the rules that keep a
credential out of what an operator is shown: Lunarlight's `secret` for
Python.

```python
from lunarlight.secret import Secret, SecretText

key = Secret.named("STRIPE", "sk_live_…")
print(key)  # [REDACTED:STRIPE]
header = SecretText.of("Bearer ").and_secret(key)
print(f"sending {header}")  # sending Bearer [REDACTED:STRIPE]
send(header.expose())  # the value, where it is sent
```

A `Secret` and a `SecretText` show their redaction wherever Python would
show a value: their `repr`, their `str`, `format` and an f-string, and so a
log line, a traceback's locals and `pprint`. They refuse to be pickled and
are not JSON.

The value leaves only through a method whose name starts with `expose`, so
every place it does is found by that name. `same_as` compares two secrets
in constant time, and `matches(presented)` whether what a request
presented, such as a token, is the value, in time that tells neither where
the two differ nor how long the value is.

`Secret.named(name, value)` makes a named secret and `with_name(name)`
the same secret under another name, keeping when it expires and where it
may go, as `with_expires(at)` keeps its name: each language names them so,
the JVM as `Secret.named`, `withName` and `withExpires`.

A value is a text or bytes. A raw key that is no text, such as a signing
key a vendor hands as bytes, is held as it is: `Secret(raw)` takes the
`bytes`, `expose_bytes()` answers them, and `expose()` refuses with a
`ValueError` that says nothing of them. A text is held as its UTF-8, so
`Secret(b"abc")` and `Secret("abc")` are the same secret.

A class of your own that is made from a secret, such as a key read from one,
extends `HoldsSecret`: it is shown as the secret's redaction, is not
pickled, and lets the secret out only through a method of its own that
reads it with `_expose_secret()`. Every Lunarlight package that takes a key
takes it as a `Secret`.

`without_secrets(text, secrets, stand_in)` takes the values of secrets out
of a text that was never held in pieces; values that overlap go as one run,
named by the longest. `redaction(name)` is what a secret of that name shows,
and `REDACTED_PREFIX`, `[REDACTED`, what every redaction opens with, for a
redactor of your own that writes or finds one.

A secret issued for a time, such as a token minted for an hour, carries when
it stops being good, which is no secret:

```python
from datetime import UTC, datetime

token = Secret.named("INSTALLATION_TOKEN", minted).with_expires(expires_at)
token.expires  # expires_at
token.expired_at(datetime.now(UTC))  # True from expires_at on: renew it
```

`expired_at(now)` is true at the instant it expires and after, and never for
a secret issued for no time; a moment without a time zone is refused.
`same_as` compares the expiry too.

`Secret.stand_in(name)` holds the place of a secret in a request that is
written and never sent, a dry run's: its value, `STAND_IN`, is one every
header takes and no credential, and it is shown by the name as the real
secret would be.

## Bound to hosts

A key read under a name is sent to a URL the same configuration gives, and
a change that keeps the name and writes another URL sends the real key to
whoever answers there. So the code that reads a secret says where it may
go, and the secret carries that with it:

```python
key = Secret.named("API_KEY", read).only_to(["api.example"])
key.misdirected("api.example", secure=True)  # None: it may be sent
refused = key.misdirected("api.evil.example", secure=True)
refused.kind, refused.secret, refused.host  # 'unlisted', 'API_KEY', 'api.evil.example'
```

A host is matched exactly, without wildcards: a host name, a name in
another script in its A-labels, or an address. Case does not count, one dot
of the root is left out, and a port is no part of a host. Plain `http` is
refused unless the binding says `Bound(hosts).over_plain()`.

`only_to` and `Bound` refuse an entry that is no host on its own with a
`BoundError`: its `place` in the list, its `reason`, a `HostFault`, and the
byte it is `at`, and never the entry, which may be a URL with a credential.
A secret bound twice is narrowed to what both take, `derived(value)` keeps
the name and the hosts, and `same_as` compares the hosts too.

`SecretText.bound()` is where a whole text may go, and `carried()` the name
and hosts of each bound secret in it, each a `Carried`: what a request
keeps of a secret it writes into bytes.

`SecretText.without_credentials()` is a URL as a log shows it: no secret, no
login and no query, whether a piece was called plain or not.
`path_without_credentials` shows a path held without its address the same way.

`SecretText.whole()` is a whole text as one secret, and `derived(value)` a
secret of another value made from one, such as a URL spelled again. Either
goes where the text may, under the name of the one bound secret in it, or of
its one secret where none is bound.

## Lent to an engine

`Lent` is how the kit's packages hand secrets to `lunarlight-native`: beside
a request, whose JSON names each by its place. `place(secret)` adds one,
`pieces(text)` those of a `SecretText`, and `text(written)` reads an answer
back with the secrets that were lent. `names()`, `bounds()` and `expose()` are
what crosses beside it: the name of each, the hosts it is bound to and its
value. No secret is written into JSON.

## Headers

`SecretHeader(name, value)` is a header whose value may carry a
credential, shown as `name: value` the way the Rust crate `lunarlight-http`
shows one, with the answers `vectors/http/credential/` holds:

```python
from lunarlight.secret import SecretHeader

print(SecretHeader("Authorization", "Bearer hunter2"))
# Authorization: Bearer [REDACTED]
print(SecretHeader("Location", "https://app.example/?token=hunter2"))
# Location: https://app.example/?[REDACTED]
SecretHeader.withholds("X-Api-Key")  # True
```

The name tells what is withheld, even where the value was given as plain
text: a credential's whole value, an `Authorization` but its scheme, a
cookie but its name. A URL, in `Location` or `Link` or anywhere in another
header's value, is shown without its credentials.

`SecretHeader.shown(headers)` shows several at once and reads the lines of
one header as the one list they are, so a credential in a
`Sec-WebSocket-Protocol` line after the one that names it is withheld too.

## Withholding

Another service's words often carry the credential it was handed: a driver
that fails to connect quotes the URL, password and all. `withheld(line)`,
`withheld_text(text)` and `excerpt(said, most)` take a credential out of
such words before an operator is shown them, with the rules of the Rust
crate `lunarlight-secret` and the answers `vectors/secret/` holds:

```python
from lunarlight.secret import withheld, is_secret

withheld("connect failed: postgres://app:hunter2@db/app")
# 'connect failed: postgres://[REDACTED]@db/app'
is_secret("STRIPE_API_KEY")  # True
```

A settings line loses its value where its name holds a credential word
(`is_secret`), and a sentence keeps its words but for an address's login, a
query, a key in an address's path or in the query of a path alone, a header
whose value is a credential, a field written out mid-sentence and a JWT.

`Withholder.of(marker)` shows another marker, and
`withheld_by(line, vouched_for)` lets the names a caller vouches for keep
their values. `login(url)` answers where a URL carries a login: a `Login`,
shown as the address with its login withheld, whose login leaves only
through `expose_login()`.

A character is a code point, as Rust counts one, and what is a letter, a
lowercase letter, a number or white space is Unicode 17.0's, the version
the crate reads. The package holds those tables itself rather than asking
`str` or `unicodedata`, whose Unicode is another in each Python version,
so it answers alike in every one.

A secret's value stays in Python: what the package holds of it is small,
and crossing into a binding would cost more than the work. The hosts a
secret is bound to are no secret, and `lunarlight-native` reads them, since
an A-label is read with IDNA's tables, which the package does not hold.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
open source under the [MIT licence](../../../LICENSE-MIT) or the
[Apache License 2.0](../../../LICENSE-APACHE), as you choose.
