//! What the tests of more than one module share.
//!
//! An address a request may be sent to has to be outside every range set
//! aside for documentation, because those are refused. The ones used here are
//! in ranges with no host of anyone's behind them: the relays of a retired
//! transition mechanism, and the first part of the global range, which was
//! never handed out.
//!
//! A name a request may be sent to has to be no special-use name, because
//! those are refused too, `example` and `test` among them. The ones used here
//! are under `out-there`, which no top-level domain can ever be, since one of
//! ASCII is letters alone, so no one's host is named.

use std::net::IpAddr;

use lunarlight_http::{Headers, Method, Request, Response};
use lunarlight_secret::SecretText;
use lunarlight_testkit::{FakeResolver, ScriptedHttp};

/// An IPv4 address that is out on the internet.
pub(crate) const OUT_V4: &str = "192.88.99.10";
/// An IPv6 address that is out on the internet.
pub(crate) const OUT_V6: &str = "2000::7";

/// The address written, read as one.
pub(crate) fn ip(written: &str) -> IpAddr {
    written.parse().unwrap()
}

/// A resolver where `api.out-there` stands for `addresses`.
pub(crate) fn at(addresses: &[&str]) -> FakeResolver {
    let addresses = addresses.iter().map(|written| ip(written));
    FakeResolver::default().with("api.out-there", addresses)
}

/// An answer of `200 OK`, and a body.
pub(crate) fn ok() -> Response {
    Response::new(200, Headers::new(), "done")
}

/// A redirect to `location`.
pub(crate) fn moved(location: &str) -> Response {
    Response::new(302, Headers::received([("Location", location)]), "")
}

/// A client that answers a GET of each URL with what is beside it.
pub(crate) fn answering<const N: usize>(answers: [(&str, Response); N]) -> ScriptedHttp {
    answers
        .into_iter()
        .fold(ScriptedHttp::default(), |http, (url, response)| {
            http.answering(Method::Get, url, response)
        })
}

pub(crate) fn get(url: &str) -> Request {
    Request::new(Method::Get, SecretText::plain(url))
}
