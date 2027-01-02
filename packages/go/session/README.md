# session

A cookie session's core in Go, with the engine of the Rust crate
`lunarlight-session`, embedded in the module
`github.com/nightworksio/lunarlight-go`: the opaque id a browser holds and
the key the store keeps it under, where a session stands against its idle
and absolute limits, and the check that a request which changes something
was sent by the application's own pages.

```go
import "github.com/nightworksio/lunarlight-go/session"

random := make([]byte, 32)
_, _ = rand.Read(random)
drawn, err := session.Draw(ctx, random) // set drawn.ID.Expose() as the cookie, keep the session under drawn.Key
key, err := session.Key(ctx, secret.New(cookie))
standing, err := session.StandingOf(ctx, created, seen, time.Now(), session.Limits{})
sent, err := session.Check(ctx, []string{"https://notes.example"}, session.Request{Method: "POST", Site: session.Header{site}})
```

`Draw` draws an id from random bytes the caller hands, as a component reads no
source of its own, and answers it as a `secret.Secret` beside its key. `Key`
keys whatever a cookie presented, and `ReadKey` reads a kept key back.

`StandingOf` says whether a session is `live`, to be `touch`ed, `idle` or
`expired`, and the seconds its cookie is kept for. Its times are `time.Time`s,
each read to its whole second, cut down; `time.Unix(seconds, 0)` is one a store
keeps in seconds.

`Check` takes a request's
`Sec-Fetch-Site` and `Origin`, and its form's tokens where the browser says
neither.

A cookie's id and a form's tokens cross to the engine as the library's
secret handles, never as text. What the engine refuses is an `*Error`,
whose `Kind` every language shares: `cross_origin`, `form_token`,
`bad_origin`, `bad_key` or `unrandom`.

Every answer is the engine's, the answer of the Rust crate and every other
language's package to the cases of `vectors/session/`, which `go test`
runs.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
open source under the [MIT licence](../../../LICENSE-MIT) or the
[Apache License 2.0](../../../LICENSE-APACHE), as you choose.
