//! What the tests of more than one module share.
//!
//! An address a request may be sent to has to be outside every range set
//! aside for documentation, because those are refused. The ones used here are
//! in ranges with no host of anyone's behind them: the relays of a retired
//! transition mechanism, and the first part of the global range, which was
//! never handed out.

use std::future::Future;
use std::net::IpAddr;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use lunarlight_http::{Method, Request};
use lunarlight_secret::SecretText;
use lunarlight_testkit::FakeResolver;

/// An IPv4 address that is out on the internet.
pub(crate) const OUT_V4: &str = "192.88.99.10";
/// An IPv6 address that is out on the internet.
pub(crate) const OUT_V6: &str = "2000::7";

/// What `future` answers, for a future that answers at once, as every fake
/// here does.
pub(crate) fn now<F: Future>(future: F) -> F::Output {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(answer) => answer,
        Poll::Pending => panic!("a future of these tests answers at once"),
    }
}

/// The address written, read as one.
pub(crate) fn ip(written: &str) -> IpAddr {
    written.parse().unwrap()
}

/// A resolver where `api.example` stands for `addresses`.
pub(crate) fn at(addresses: &[&str]) -> FakeResolver {
    let addresses = addresses.iter().map(|written| ip(written));
    FakeResolver::default().with("api.example", addresses)
}

pub(crate) fn get(url: &str) -> Request {
    Request::new(Method::Get, SecretText::plain(url))
}
