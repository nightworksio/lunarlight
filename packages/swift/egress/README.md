# LunarlightEgress

Where a connection may be made, judged by a policy before it is made, so a
URL somebody handed over leads into no network of yours.

```swift
import LunarlightEgress

let egress = try Egress(EgressPolicy(hosts: ["api.example"]))
let passed = try await egress.dialing(.init(host: "api.example", port: 443, isTLS: true)) { host in
    try await lookUp(host)
}
// connect to one of passed.addresses, and to nothing else
```

`opening` judges a WebSocket's handshake, whose URL and headers may carry
secrets. `Egress.internalRanges()` is what a policy refuses as internal.

A `Dial` names the secrets its protocol `writes` once it is open, such as a
password. A connection that would take a bound secret to another host is
refused as `misdirected`, and the refusal says which secret and which host.

A refusal is an `EgressRefusal`, by its `kind`, which holds what your
resolver threw where a name could not be looked up.

`swift test` holds the module to the dials, the handshakes and the ranges
of `vectors/egress/`; a tunnel's vectors read a proxy's request head, which
the engine does not carry.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components, under
`MIT OR Apache-2.0`.
