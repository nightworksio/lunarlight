# LunarlightRedact

Credentials and private content taken out of a text, a JSON value or a
stream, and a gate that lets nothing past that still holds a secret.

```swift
import LunarlightRedact
import LunarlightSecret

let redactor = try Redactor(RedactRules(known: [Secret("hunter2")]))
let shown = try redactor.redact("password=hunter2")
shown.text          // password=[REDACTED]

let stream = try redactor.stream()
var out = try stream.push(chunk)
out += try stream.finish()

let gate = try Gate([Secret("hunter2")])
let safe = try gate.check(shown.text)   // throws where the secret is in it
```

`RedactRules` says the keys whose values are secret, the shapes a
credential has, and the values that are known. `Keys.holds(_:)` answers
whether a name alone says that what is under it is to be removed, before
there is a value. `Learned` keeps the secrets a
program comes by while it runs, and lets each go once it has expired.

A refusal is a `RedactError`, by its `reason`.

Every answer is the engine's, the Rust crate `lunarlight-redact`, and `swift
test` holds the module to the vectors of `vectors/redact/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components, under
`MIT OR Apache-2.0`.
