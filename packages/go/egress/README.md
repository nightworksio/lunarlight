# egress

Where a connection may be made, judged by a policy before it is made, in
Go, with the engine of the Rust crate `lunarlight-egress`, embedded in the
module `github.com/nightworksio/lunarlight-go`.

```go
import "github.com/nightworksio/lunarlight-go/egress"

policy, err := egress.New(ctx, egress.Policy{Hosts: egress.OnlyTo("api.example")})
passed, err := policy.Dialing(ctx, egress.Dial{Host: "api.example", Port: 443, TLS: true},
	net.DefaultResolver.LookupHost)
// connect to one of passed.Addresses, and to nothing else
```

A `Policy` says where a connection may lead (`Only` outward, the default,
`NamesUnchecked` or `InternalAllowed`), the only hosts it may lead to,
whether a special-use name such as `printer.local` is refused unasked, the
hosts of one label, such as `db`, it may lead to wherever they are, each
other one being refused unasked, and this host's own addresses, which no
connection leads back to.

The hosts are named by `OnlyTo`: of an empty list, as one a configuration has
lost, it lets a connection lead to none, and never to any.

`Dialing` judges a dial and `Opening` a WebSocket's handshake, whose URL
and headers are `secret.Text`s, asking your `Resolver` for each name it
looks up, in the context of the call that asks. Both answer what `Passed`: the host or the URL as the connection
is made to it, holding each secret the handshake's did, and the addresses
it may be made to and nothing else.

A secret bound to hosts goes nowhere else: a handshake that carries one, or
a dial that `Writes` one, is refused as `misdirected` where it leads to any
other host, before a name is looked up. The refusal unwraps to a
`*secret.Misdirected`, which names the secret and the host, and never the
value.

`InternalRanges` is the ranges a policy refuses as internal, for a
firewall's rules or a list you show.

A refusal is a `*RefusedError`, whose `Kind` every language shares, and
which unwraps to what your resolver said where it could not look a name
up.

A policy is freed when it is no longer reached, or at once by `Close`.
Every answer is the engine's, the answer of the Rust crate and every other
language's package to the dials, the handshakes and the ranges of
`vectors/egress/`, which `go test` runs; a tunnel's vectors read a proxy's
request head, which the engine does not carry.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
open source under the [MIT licence](../../../LICENSE-MIT) or the
[Apache License 2.0](../../../LICENSE-APACHE), as you choose.
