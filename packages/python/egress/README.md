# lunarlight-egress

Where a connection may be made, judged by a policy before it is made, with
the engine of the Rust crate `lunarlight-egress`, reached through
`lunarlight-native`.

```python
import socket

from lunarlight.egress import Egress, Refused


def resolve(host: str) -> list[str]:
    return [str(found[4][0]) for found in socket.getaddrinfo(host, None, type=socket.SOCK_STREAM)]


policy = Egress(hosts=["api.example"])
try:
    passed = policy.dialing("api.example", 443, resolve, tls=True)
except Refused as refused:
    print(refused.kind)  # such as "internal", where the name leads inward
# Connect to one of passed.addresses, and to nothing else.
```

Connect to an address that passed and not to the name again: a name may
stand for another address by the time it is looked up twice.

The standard policy lets a connection lead outward only, to any host. Each
part of it is an argument of `Egress`:

| Argument | What it says |
|---|---|
| `outward` | `Outward.ONLY`, `NAMES_UNCHECKED` for a host that looks names up itself, or `INTERNAL_ALLOWED` for a stack that calls its own services |
| `hosts` | the only hosts a connection may lead to |
| `special_use` | whether a name such as `printer.local` is refused unasked or looked up |
| `one_label` | the hosts of one label, such as `db`, it may lead to |
| `own` | this host's own addresses, which none leads back to |

`dialing` judges a dial and `opening` a WebSocket's handshake, whose URL and
headers may be a `Secret` or a `SecretText`. A secret crosses beside the
request and never as its text, and the URL that passed holds it as it did.
One that would cross in the clear is refused unless `cleartext` allows it.

A secret bound to hosts goes nowhere else: a handshake that carries one, or a
dial that `writes` one, is refused as `misdirected` where it leads to any
other host, before a name is looked up. `Refused.misdirected` names the secret
and the host, and never the value.

A connection that is not let through raises `Refused`, whose `kind` every
language shares. What your resolver raised is its cause. An entry of a list
that is no host raises `NotAHost`, which says its place and never the entry.

The resolver is called where the policy asks, on the thread that asked. In an
`asyncio` program, judge a connection with `asyncio.to_thread`.

`internal_ranges()` are the ranges a policy refuses as internal, for a
firewall's rules or a list you show.

Every answer is the engine's, the answer of the Rust crate, the PHP extension
and the Go package to the dials, the handshakes and the ranges of
`vectors/egress/`. A client's requests, its cookies and a proxy's tunnel are
the crate's alone.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
open source under the [MIT licence](../../../LICENSE-MIT) or the
[Apache License 2.0](../../../LICENSE-APACHE), as you choose.
