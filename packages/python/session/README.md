# lunarlight-session

A cookie session's core in Python, with the engine of the Rust crate
`lunarlight-session`, reached through `lunarlight-native`: the opaque id a
browser holds and the key the store keeps it under, where a session stands
against its idle and absolute limits, and the check that a request which
changes something was sent by the application's own pages.

```python
import secrets
from lunarlight.session import Stands, check, draw, key, standing

drawn = draw(secrets.token_bytes(32))
# Set drawn.id.expose() as the cookie, and keep the session under drawn.key.
key(presented) == drawn.key
standing(created, seen, now).stands is Stands.TOUCH  # write its last use again
check(["https://notes.example"], "POST", site, origin, (expected, presented_token))
```

A cookie's id and a form's tokens are credentials, each a `Secret` of
`lunarlight-secret`: they cross to the engine beside the request, never
written into it, and an id drawn comes back as one. Random bytes are the
caller's to draw, as a component reads no source of its own.

`standing` takes each time as a `datetime` with its offset from UTC, such as
`datetime.fromtimestamp(row.created, UTC)`, and refuses one without. It
answers where a session stands, `live`, `touch`, `idle` or `expired`, and the
seconds its cookie is kept for. `check` takes a
request's `Sec-Fetch-Site` and `Origin`, each `None`, a text or a list, and
the form's tokens where the browser says neither.

What the engine refuses raises `SessionError`, whose `kind` every language
shares: `cross_origin`, `form_token`, `bad_origin`, `bad_key` or
`unrandom`.

Every answer is the engine's, the answer of the Rust crate and of every
binding to the cases of `vectors/session/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
open source under the [MIT licence](../../../LICENSE-MIT) or the
[Apache License 2.0](../../../LICENSE-APACHE), as you choose.
