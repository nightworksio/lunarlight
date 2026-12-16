# lunarlight-egress-reqwest

Layer 3, edges, runtime adapter: the egress policy carried out with
reqwest, for native hosts.

This is where a runtime is allowed: reqwest brings tokio and hyper, which
is why the adapter is a crate of its own and `lunarlight-egress` is not
built on it. TLS is rustls, never OpenSSL, so a static musl build keeps
working.

`client` is all most applications take: an `Http`
that checks every request against a `Policy` before it is sent. The two
halves it is made of are here as well, for an application that looks names
up its own way: `ReqwestHttp`, which sends, and `SystemResolver`.

Which certificates it accepts and shows, which proxy it reaches a host
through, why it cannot be built, and how it looks names up, are
`lunarlight-native`'s, which every native adapter shares.

reqwest reaches a proxy over TLS with the TLS it speaks to the host, so a
request a proxy over TLS carries goes through `native`'s tunnel instead,
over the proxy's own TLS, which trusts the policy's roots and neither
holds the proxy to the host's pins nor shows it the host's identity. The
host's TLS runs inside, and hyper sends the request reqwest built.

A proxy reached in the clear is reqwest's to reach, and is told who asks
only where the policy sends proxy credentials in the clear: `native`
refuses one whose URL carries a user otherwise.

## Lunarlight

One of [Lunarlight](../../../../../../../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is source-available under the
[Hippocratic License 3.0](../../../../../../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../../../../../../NOTICE.md) says why.
