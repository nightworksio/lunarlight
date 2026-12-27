use std::net::IpAddr;
use std::sync::{Arc, Mutex};

use http::Request;
use lunarlight_http::Listening;

use super::*;
use crate::testing::{answered, listening};
use crate::watch::{Watch, Watching};
use crate::{App, Refusal, RequestId};

/// The proxies of the tests, in `10.0.0.0/8`, which write `forwarding`.
fn balancers(forwarding: Forwarding) -> TrustedProxies {
    TrustedProxies::new(forwarding, ["10.0.0.0/8".parse().unwrap()]).unwrap()
}

/// A `GET` of `/`, sent to where the tests listen, which arrived from
/// `address` with `headers`.
fn arrived(address: Option<&str>, headers: &[(&str, &str)]) -> Request<Vec<u8>> {
    let mut request = Request::get("/").header("host", "notes.example");
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let mut request = request.body(Vec::new()).unwrap();
    if let Some(address) = address {
        let address: IpAddr = address.parse().unwrap();
        request.extensions_mut().insert(Peer::new(address));
    }
    request
}

/// An application that answers with the client it sees.
fn app() -> App<()> {
    let seen = |peer: Option<Peer>| async move {
        peer.map_or("nobody".to_owned(), |peer| peer.address().to_string())
    };
    App::new(()).get("/", seen).unwrap()
}

/// The client `app` sees a request of `headers` that arrived from
/// `address` come from.
fn seen(app: &App<()>, address: Option<&str>, headers: &[(&str, &str)]) -> String {
    let answer = answered(app, arrived(address, headers));
    String::from_utf8(answer.into_body()).unwrap()
}

#[test]
fn no_proxy_is_trusted_unless_the_application_names_it() {
    let forged = [
        ("forwarded", "for=192.0.2.7"),
        ("x-forwarded-for", "192.0.2.7"),
    ];
    assert_eq!(seen(&app(), Some("10.0.0.1"), &forged), "10.0.0.1");
}

#[test]
fn a_trusted_proxy_names_the_client_and_a_client_names_no_address_of_its_own() {
    let app = app().trusting(balancers(Forwarding::Forwarded));
    let named = [("forwarded", "for=192.0.2.7")];
    assert_eq!(seen(&app, Some("10.0.0.1"), &named), "192.0.2.7");
    // The client wrote the first address, and the proxy added the second.
    let forged = [("forwarded", "for=203.0.113.9, for=192.0.2.7")];
    assert_eq!(seen(&app, Some("10.0.0.1"), &forged), "192.0.2.7");
    // Two proxies on the way, the client before both.
    let onward = [("forwarded", "for=192.0.2.7, for=10.0.0.2")];
    assert_eq!(seen(&app, Some("10.0.0.1"), &onward), "192.0.2.7");
    // A client that reaches the application itself is where it arrived from.
    assert_eq!(seen(&app, Some("192.0.2.8"), &named), "192.0.2.8");
    // The header the application did not name is the client's to write.
    let other = [("x-forwarded-for", "203.0.113.9")];
    assert_eq!(seen(&app, Some("10.0.0.1"), &other), "10.0.0.1");
    assert_eq!(seen(&app, None, &named), "nobody");
}

#[test]
fn a_list_that_trusts_nobody_or_everybody_is_refused() {
    let named = |ranges: &[&str]| {
        let ranges = ranges.iter().map(|range| range.parse().unwrap());
        TrustedProxies::new(Forwarding::Forwarded, ranges)
    };
    let nobody = named(&[]).unwrap_err();
    assert_eq!(nobody, ProxiesError::Nobody);
    assert_eq!(nobody.kind(), "nobody");
    assert_eq!(nobody.to_string(), "no trusted proxy is named");
    for (ranges, at) in [
        (&["0.0.0.0/0"][..], 0),
        (&["10.0.0.1", "::/0"], 1),
        (&["10.0.0.1", "10.0.0.2", "::ffff:0:0/96"], 2),
    ] {
        let everybody = named(ranges).unwrap_err();
        assert_eq!(everybody, ProxiesError::Everybody { at });
        assert_eq!(everybody.kind(), "everybody");
        let said = everybody.to_string();
        assert!(
            said.contains(&format!("at {at} is every address")),
            "{said}"
        );
    }
    // Half of all addresses is a range like any other.
    for half in ["0.0.0.0/1", "128.0.0.0/1", "::ffff:0:0/97"] {
        assert!(named(&[half]).is_ok(), "{half}");
    }
}

#[test]
fn the_other_header_is_read_where_the_application_names_it() {
    let app = app().trusting(balancers(Forwarding::XForwardedFor));
    let named = [("x-forwarded-for", "203.0.113.9, 192.0.2.7")];
    assert_eq!(seen(&app, Some("10.0.0.1"), &named), "192.0.2.7");
}

/// A watch that keeps the client of each request as it begins.
struct Clients(Arc<Mutex<Vec<Option<String>>>>);

impl Watch for Clients {
    fn request(&self, request: &mut Parts, _: Option<&RequestId>) -> Option<Box<dyn Watching>> {
        self.0.lock().unwrap().push(Peer::subject_of(request));
        None
    }
}

#[test]
fn a_watch_and_a_connection_past_the_router_see_the_client_as_a_handler_does() {
    let kept = Arc::new(Mutex::new(Vec::new()));
    let app = app()
        .trusting(balancers(Forwarding::Forwarded))
        .watch(Clients(Arc::clone(&kept)));
    let named = [("forwarded", "for=192.0.2.7")];
    assert_eq!(seen(&app, Some("10.0.0.1"), &named), "192.0.2.7");
    assert_eq!(*kept.lock().unwrap(), [Some("192.0.2.7".to_owned())]);
    let (mut head, _) = arrived(Some("10.0.0.1"), &named).into_parts();
    let admitted = lunarlight_testkit::answered(app.admit(&mut head)).unwrap();
    assert!(admitted.is_ok(), "the request passes");
    assert_eq!(Peer::subject_of(&head).as_deref(), Some("192.0.2.7"));
}

#[test]
fn what_a_trusted_proxy_says_of_tls_decides_whether_a_browser_is_held_to_it() {
    let held = |listening: Listening, address: &str, forwarded: &str| {
        let app = app()
            .listening(listening)
            .trusting(balancers(Forwarding::Forwarded));
        let answer = answered(&app, arrived(Some(address), &[("forwarded", forwarded)]));
        answer.headers().contains_key("strict-transport-security")
    };
    let plain = || Listening::here(80).named("notes.example".parse().unwrap());
    let over = "for=192.0.2.7;proto=HTTPS";
    assert!(held(plain(), "10.0.0.1", over));
    assert!(!held(plain(), "192.0.2.8", over), "a client says nothing");
    assert!(!held(plain(), "10.0.0.1", "for=192.0.2.7"));
    assert!(!held(listening(), "10.0.0.1", "for=192.0.2.7;proto=http"));
    assert!(held(listening(), "10.0.0.1", "for=192.0.2.7"));
}

#[test]
fn a_refusal_past_the_router_holds_a_browser_to_tls_as_the_proxy_said_it() {
    let app = app().trusting(balancers(Forwarding::Forwarded));
    let over = [("forwarded", "for=192.0.2.7;proto=https")];
    let (mut head, _) = arrived(Some("10.0.0.1"), &over).into_parts();
    let admitted = lunarlight_testkit::answered(app.admit(&mut head)).unwrap();
    assert!(admitted.is_ok(), "the request passes");
    let refused = app.refuse(&head, Refusal::NotFound);
    assert!(refused.headers().contains_key("strict-transport-security"));
}

#[test]
fn a_host_asks_who_a_request_came_from_before_the_application_is_handed_it() {
    let trusting = app().trusting(balancers(Forwarding::Forwarded));
    let proxies = trusting.proxies().unwrap();
    let peer = |address: &str| Peer::new(address.parse().unwrap());
    assert!(proxies.hold(peer("10.0.0.1").address()));
    assert!(!proxies.hold(peer("192.0.2.7").address()));
    let mut headers = HeaderMap::new();
    headers.insert("forwarded", "for=192.0.2.7".parse().unwrap());
    assert_eq!(
        proxies.client(peer("10.0.0.1"), &headers),
        peer("192.0.2.7")
    );
    // Nothing after a quote its client left open is read, and it is told from
    // a request of the proxy's own.
    let mut forged = HeaderMap::new();
    forged.insert("forwarded", "for=\", for=192.0.2.7".parse().unwrap());
    assert_eq!(proxies.client(peer("10.0.0.1"), &forged), peer("10.0.0.1"));
    assert!(proxies.passed_on(&forged) && proxies.passed_on(&headers));
    let mut own = HeaderMap::new();
    own.insert("x-forwarded-for", "192.0.2.7".parse().unwrap());
    assert!(!proxies.passed_on(&own), "it is not the header they write");
    let other = peer("198.51.100.1");
    assert_eq!(proxies.client(other, &headers), other, "it is no proxy");
    assert!(app().proxies().is_none());
}

#[test]
fn a_host_that_ended_tls_says_so_unless_a_trusted_proxy_says_of_the_client_s() {
    let strict = |app: &App<()>, headers: &[(&str, &str)], over_tls: bool| {
        let mut request = arrived(Some("10.0.0.1"), headers);
        if over_tls {
            request.extensions_mut().insert(crate::Encrypted);
        }
        let answer = answered(app, request);
        answer.headers().contains_key("strict-transport-security")
    };
    assert!(strict(&app(), &[], true));
    assert!(!strict(&app(), &[], false));
    let trusting = app().trusting(balancers(Forwarding::Forwarded));
    let plain = [("forwarded", "for=192.0.2.7;proto=http")];
    assert!(!strict(&trusting, &plain, true));
    assert!(strict(&trusting, &[("forwarded", "for=192.0.2.7")], true));
}
