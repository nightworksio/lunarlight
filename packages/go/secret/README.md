# secret

A secret's value, which nothing prints, and the rules that keep a
credential out of what an operator is shown, in Go: a package of the module
`github.com/nightworksio/lunarlight-go`, written in Go alone, with the
answers of the Rust crate `lunarlight-secret`.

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

`SameAs` compares the expiry too. `Matches(presented)` answers whether
what a request presented, such as a token, is the value, in time that
tells neither where the two differ nor how long the value is.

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
source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
