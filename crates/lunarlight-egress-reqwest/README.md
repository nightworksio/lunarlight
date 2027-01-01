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

Both clients are a `StreamedHttp` too: a body is read as it arrives under the
same policy, and a whole body is a streamed one read to its end. A proxy
the environment names without a scheme is an `http` one.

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

Under the standard policy each request is held to the addresses its
host was checked to stand for, and is sent with a client whose resolver
answers those alone, so no pool holds a connection elsewhere. The last
sixteen such clients are kept, each by its set of addresses and the
time its connection may take, so a crawl or a sender of many requests
to one host keeps its connections rather than opening one each time.

## Filling the port

A function that calls another service takes the port, and the
application hands it the client:

```rust
use lunarlight_egress::Policy;
use lunarlight_http::{Http, HttpError, Method, Request, UnansweredKind};
use lunarlight_secret::SecretText;

/// The status a service's health page answers with.
async fn health(http: &impl Http, url: &str) -> Result<u16, HttpError> {
    let asked = Request::new(Method::Get, SecretText::plain(url));
    Ok(http.send(asked).await?.status)
}

let client = lunarlight_egress_reqwest::client(Policy::STANDARD)?;
// An address inside the network, such as a cloud's metadata service, is
// refused before anything is sent, so this asks no network.
let inward = health(&client, "http://169.254.169.254/latest/meta-data/").await;
assert_eq!(inward.map_err(|refused| refused.unanswered()), Err(UnansweredKind::Refused));
```

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
