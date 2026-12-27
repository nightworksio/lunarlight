# LunarlightSecret

A secret's value, which nothing prints, and the rules that keep a
credential out of what an operator is shown. It is written in Swift, with
the answers of the Rust crate `lunarlight-secret`; the engine reads a host a
secret is bound to, and nothing else.

```swift
import LunarlightSecret

let key = Secret("sk_live_…", named: "STRIPE")
print(key)          // [REDACTED:STRIPE]
dump(key)           // [REDACTED:STRIPE]
key.expose()        // the value, for the code that sends it

let url: SecretText = "https://api.example/v1?key=\(key)"
print(url)          // https://api.example/v1?key=[REDACTED:STRIPE]

let bound = try key.only(to: "api.example")
try bound.check(host: "evil.example", secure: true)  // throws Misdirected

Withholder.standard.withheld("connect failed: https://app:hunter2@db.example/app")
// connect failed: https://[REDACTED]@db.example/app
```

A `Secret` and a `SecretText`, a text that carries secrets among its
pieces, are shown by their redaction wherever Swift shows a value: in an
interpolation, by `print`, `dump` and a debugger's `po`, and by a `Mirror`. A
type of yours that holds one prints none of it. The value leaves through
`expose()` alone.

`text.whole()` is a whole text as one secret, which goes where the text may.

`url.withoutCredentials()` is a URL as a log shows it: without its query, a
login, a fragment of parameters or a key in its path, plain text as they may
be. A type that holds a URL is shown by it.

A `SecretHeader` withholds the value of a header its name says is a
credential, such as `Authorization`, though it was given as plain text.
Where you show several, `SecretHeader.shown(headers)` reads the lines of one
header as the one list they are.

A `Withholder` takes credentials out of a line of prose, a URL or an error
another service wrote.

`swift test` holds the module to the vectors of `vectors/secret/` and to
the crate's constants.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components, under
`MIT OR Apache-2.0`.
