# secret

A secret's value, which nothing prints, and the rules that keep a
credential out of what an operator is shown, in Go: a package of the module
`github.com/nightworksio/lunarlight-go`, written in Go, with the answers of
the Rust crate `lunarlight-secret`. The engine reads a host a secret is
bound to, and nothing else.

```go
import "github.com/nightworksio/lunarlight-go/secret"

key := secret.NewNamed("STRIPE", "sk_live_…")
fmt.Println(key)          // [REDACTED:STRIPE]
fmt.Printf("%#v\n", key)  // [REDACTED:STRIPE]
json.Marshal(key)         // "[REDACTED:STRIPE]"
slog.Info("sent", "key", key) // key=[REDACTED:STRIPE]
key.Expose()              // the value, for the code that sends it

secret.IsSecret("DB_PASSWORD") // true
secret.Withheld("connect failed: postgres://app:hunter2@db/app")
// connect failed: postgres://[REDACTED]@db/app
secret.WithoutCredentials("https://user:pw@host/?key=1")
// https://[REDACTED]@host/?[REDACTED]
```

A `Secret`, a `Text` (a text such as a URL that carries secrets among its
pieces), a `Held` (what a type made from a secret embeds, such as a key)
and a `Login` (the login `LoginIn` finds in a URL) show their redaction
wherever Go shows a value: every verb of `fmt`, `encoding/json`,
`encoding/xml` and every encoder of text, and `log/slog`.

They refuse `gob` and every binary encoder, and keep their value where
reflection does not reach it, so a struct of yours that holds one prints
none of it. The value leaves only through a method whose name starts with
`Expose`.

`Redaction(name)` is what a secret of that name shows, and `RedactedPrefix`,
`[REDACTED`, what every redaction opens with, for a redactor of your own
that writes or finds one.

A secret issued for a time, such as a token minted for an hour, carries
when it stops being good, which is no secret: `WithExpires(at)` gives it,
`Expires()` answers it, and `ExpiredAt(now)` is true from that instant on,
and never for a secret issued for no time.

`NewStandIn(name)` holds the place of a secret in a request that is written
and never sent, a dry run's: its value, `StandIn`, is one every header takes
and no credential, and it is shown by the name as the real secret would be.

`SameAs` compares the expiry and the hosts too. `Matches(presented)` answers whether
what a request presented, such as a token, is the value, in time that
tells neither where the two differ nor how long the value is.

## Bound to hosts

A key read under a name is sent to a URL the same configuration gives, and
a change that keeps the name and writes another URL sends the real key to
whoever answers there. So the code that reads a secret says where it may
go, and the secret carries that with it:

```go
key, err := secret.NewNamed("API_KEY", read).OnlyTo(ctx, "api.example")
key.Misdirected(ctx, "api.example", true) // nil: it may be sent
err = key.Misdirected(ctx, "api.evil.example", true)
var refused *secret.Misdirected
errors.As(err, &refused) // refused.Kind() is "unlisted"
```

A host is matched exactly, without wildcards: a host name, a name in
another script in its A-labels, or an address. Case does not count, one dot
of the root is left out, and a port is no part of a host. Plain `http` is
refused unless the binding says `OverPlain()`.

`OnlyTo` and `NewBound` refuse an entry that is no host on its own with a
`*BoundError`: its `Place` in the list, its `Reason`, a `HostFault`, and the
byte it is `At`, and never the entry, which may be a URL with a credential.
A secret bound twice is narrowed to what both take, and `Derived(value)`
keeps the name and the hosts.

`Text.Bound()` is where a whole text may go, and `Text.Carried()` the name
and hosts of each bound secret in it, each a `Carried`: what a request
keeps of a secret it writes into bytes. An error of `Misdirected` that is
no `*Misdirected` is the engine failing to read the host, and the secret is
not sent then either.

`Text.WithoutCredentials()` is a URL as a log shows it: no secret, no login
and no query, whether a piece was called plain or not.

`Text.Whole()` is a whole text as one secret, and `Text.Derived(value)` a
secret of another value made from one, such as a URL spelled again. Either
goes where the text may, under the name of the one bound secret in it, or of
its one secret where none is bound.

## Withholding

`IsSecret` is the one rule for a setting's name that holds a credential,
and `Withheld`, `WithheldText`, `Excerpt`, `WithoutQuery` and
`WithoutCredentials`, with a `Withholder` of a marker of your own, take
credentials out of another service's words before an operator is shown
them. `JWT` is a token's pattern, which Go, Python, JavaScript, PCRE and
Rust read alike.

A word is read by Unicode 17.0, the version the crate reads, from tables
of the package's own, whatever Unicode the Go that builds it knows.
`go test` runs the cases of `vectors/secret/` and holds the constants to
the crate's `tables.json`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
open source under the [MIT licence](../../../LICENSE-MIT) or the
[Apache License 2.0](../../../LICENSE-APACHE), as you choose.
