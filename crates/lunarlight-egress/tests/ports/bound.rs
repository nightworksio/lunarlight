//! A request that carries a secret bound to hosts, held to them by the
//! policy on its first request and on every redirect it would follow.
//!
//! The client here sends whatever it is handed and asks nothing of it, so
//! what is refused is refused by the policy and not by a client's own rule.

use std::collections::VecDeque;
use std::future::{Future, ready};
use std::sync::Mutex;

use lunarlight_egress::outward::{InwardError, checked};
use lunarlight_egress::{Egress, Origins, Policy};
use lunarlight_http::{Credential, Http, HttpError, Request, Response, UnansweredKind};
use lunarlight_secret::{Secret, SecretText};
use lunarlight_testkit::{FakeResolver, answered};

use crate::shared::{OUT_V4, OUT_V6, at, get, ip, moved, ok};

const API: &str = "https://api.out-there/blob";
const CDN: &str = "https://cdn.out-there/signed";

/// A client that keeps each request it is handed, checks none, and answers
/// with each redirect it was given in turn and then with `200 OK`.
#[derive(Default)]
struct Led {
    sent: Mutex<Vec<Request>>,
    moves: Mutex<VecDeque<Response>>,
}

impl Led {
    fn through(locations: &[&str]) -> Self {
        Self {
            sent: Mutex::default(),
            moves: Mutex::new(locations.iter().map(|location| moved(location)).collect()),
        }
    }

    /// The URL of each request that left, and whether it carried the value.
    fn sent(&self) -> Vec<(String, bool)> {
        let sent = self.sent.lock().unwrap();
        sent.iter()
            .map(|request| {
                let url = request.url.expose().as_str().to_owned();
                let headers = request.headers.iter();
                let carried = headers
                    .map(|(_, value)| value.expose().as_str().to_owned())
                    .chain([url.clone()])
                    .any(|text| text.contains(&value()));
                (url, carried)
            })
            .collect()
    }
}

impl Http for Led {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        self.sent.lock().unwrap().push(request);
        ready(Ok(self
            .moves
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(ok)))
    }
}

/// Assembled rather than written out, so no value that reads as a
/// credential sits in this source.
fn value() -> String {
    ["hunter", "2"].concat()
}

/// A token named `API_KEY`, bound to `hosts`.
fn token(hosts: &[&str]) -> Credential {
    let secret: Secret<String> = Secret::named("API_KEY", value());
    Credential::new(secret.only_to(hosts).unwrap()).unwrap()
}

/// Where the names these tests reach are, all out on the internet.
fn resolver() -> FakeResolver {
    at(&[OUT_V4])
        .with("cdn.out-there", [ip(OUT_V6)])
        .with("evil.out-there", [ip(OUT_V6)])
        .with("xn--bcher-kva.out-there", [ip(OUT_V6)])
}

fn following(redirects: u8) -> Policy {
    Policy {
        redirects,
        ..Policy::STANDARD
    }
}

/// What `request` is answered through `policy`, and what left.
fn sent(
    client: &Led,
    policy: Policy,
    request: Request,
) -> (Result<Response, HttpError>, Vec<(String, bool)>) {
    let egress = Egress::new(client, resolver(), policy);
    let answer = answered(egress.send(request)).unwrap();
    (answer, client.sent())
}

/// The kind, the secret and the host an answer was refused for.
fn misdirected(answer: &Result<Response, HttpError>) -> (&'static str, Option<&str>, Option<&str>) {
    let refused = answer.as_ref().unwrap_err();
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
    let why = refused.misdirected().unwrap();
    (why.kind(), why.secret(), why.host())
}

#[test]
fn a_bound_secret_is_sent_to_its_host() {
    let client = Led::default();
    let request = get(API).bearer(&token(&["api.out-there"]));
    let (answer, left) = sent(&client, Policy::STANDARD, request);
    assert_eq!(answer, Ok(ok()));
    assert_eq!(left, [(API.to_owned(), true)]);
}

/// The policy refuses it, whatever the client would have done with it.
#[test]
fn a_bound_secret_is_not_sent_to_another_host_and_nothing_leaves() {
    let client = Led::default();
    let request = get("https://evil.out-there/blob").bearer(&token(&["api.out-there"]));
    let (answer, left) = sent(&client, Policy::STANDARD, request);
    assert_eq!(
        misdirected(&answer),
        ("unlisted", Some("API_KEY"), Some("evil.out-there"))
    );
    assert!(left.is_empty(), "{left:?}");
    let refused = answer.unwrap_err();
    let shown = format!("{refused} {refused:?} {refused:#?}");
    assert!(!shown.contains(&value()), "{shown}");
    assert!(shown.contains("in the secret API_KEY"), "{shown}");
}

/// A name the secret may not go to is not looked up, on the first request
/// or on a redirect.
#[test]
fn a_host_a_secret_may_not_go_to_is_not_looked_up() {
    let client = Led::default();
    let resolver = resolver();
    let egress = Egress::new(&client, &resolver, Policy::STANDARD);
    let request = get("https://evil.out-there/blob").bearer(&token(&["api.out-there"]));
    let answer = answered(egress.send(request)).unwrap();
    assert_eq!(misdirected(&answer).2, Some("evil.out-there"));
    assert!(resolver.asked().is_empty(), "{:?}", resolver.asked());

    let client = Led::through(&[CDN]);
    let resolver = self::resolver();
    let egress = Egress::new(&client, &resolver, following(3));
    let request = get(API).bearer(&token(&["api.out-there"]));
    let answer = answered(egress.send(request)).unwrap();
    assert_eq!(misdirected(&answer).2, Some("cdn.out-there"));
    assert_eq!(resolver.asked(), ["api.out-there"]);
}

#[test]
fn a_bound_secret_is_not_sent_in_the_clear() {
    let client = Led::default();
    let request = get("http://api.out-there/blob").bearer(&token(&["api.out-there"]));
    let (answer, left) = sent(&client, Policy::STANDARD, request);
    assert_eq!(
        misdirected(&answer),
        ("plain", Some("API_KEY"), Some("api.out-there"))
    );
    assert!(left.is_empty(), "{left:?}");
}

/// A request that is judged for whoever sends it is held to its secrets too.
#[test]
fn a_request_that_is_only_checked_is_held_to_its_secrets() {
    let resolver = resolver();
    let to = |url: &str| get(url).bearer(&token(&["api.out-there"]));
    assert!(answered(checked(&resolver, to(API))).unwrap().is_ok());
    let asked = resolver.asked().len();
    let refused = answered(checked(&resolver, to("https://evil.out-there/blob"))).unwrap();
    let Err(InwardError::Misdirected(why)) = refused else {
        panic!("not refused for its secret: {refused:?}");
    };
    assert_eq!(why.host(), Some("evil.out-there"));
    assert_eq!(resolver.asked().len(), asked, "it was looked up");
}

/// The policy spells the URL as every client reads it before the secret
/// is asked, so a name in another script is the host its A-labels name.
#[test]
fn a_host_the_url_spells_another_way_is_the_host_the_secret_is_bound_to() {
    for url in [
        "https://b\u{fc}cher.out-there/blob",
        "https://XN--BCHER-KVA.Out-There/blob",
        "https://xn--bcher-kva.out-there:443/blob",
    ] {
        let client = Led::default();
        let request = get(url).bearer(&token(&["xn--bcher-kva.out-there"]));
        let (answer, left) = sent(&client, Policy::STANDARD, request);
        assert_eq!(answer, Ok(ok()), "{url}");
        assert_eq!(left.len(), 1, "{url}");
        assert!(left.iter().all(|(_, carried)| *carried), "{url}");
    }
}

/// A URL spelled again is one secret, and is held to the hosts the secret
/// in it was bound to.
#[test]
fn a_secret_in_a_url_spelled_again_is_still_bound() {
    let secret: Secret<String> = Secret::named("API_KEY", value());
    let secret = secret.only_to(["api.out-there"]).unwrap();
    let url = SecretText::plain("https://api.out-there:443/blob?key=").and_secret(secret.clone());
    let client = Led::default();
    let request = Request::new(lunarlight_http::Method::Get, url);
    let (answer, _) = sent(&client, Policy::STANDARD, request);
    assert_eq!(answer, Ok(ok()));
    let left = client.sent.lock().unwrap();
    let spelled: Vec<_> = left
        .iter()
        .flat_map(|request| request.url.secrets())
        .collect();
    assert_eq!(spelled.len(), 1);
    assert!(spelled.iter().all(|held| held.bound() == secret.bound()));
}

#[test]
fn a_redirect_within_the_hosts_a_secret_is_bound_to_is_followed() {
    // To the same origin, with the secret.
    let client = Led::through(&["https://api.out-there/other"]);
    let request = get(API).bearer(&token(&["api.out-there"]));
    let (answer, left) = sent(&client, following(3), request);
    assert_eq!(answer, Ok(ok()));
    assert_eq!(
        left,
        [
            (API.to_owned(), true),
            ("https://api.out-there/other".to_owned(), true)
        ]
    );
    // To another host it is bound to, which is another origin and is sent
    // no credential.
    let client = Led::through(&[CDN]);
    let request = get(API).bearer(&token(&["api.out-there", "cdn.out-there"]));
    let (answer, left) = sent(&client, following(3), request);
    assert_eq!(answer, Ok(ok()));
    assert_eq!(left, [(API.to_owned(), true), (CDN.to_owned(), false)]);
}

/// Refused, and not followed without the secret.
#[test]
fn a_redirect_off_the_hosts_a_secret_is_bound_to_is_refused() {
    let client = Led::through(&[CDN]);
    let request = get(API).bearer(&token(&["api.out-there"]));
    let (answer, left) = sent(&client, following(3), request);
    assert_eq!(
        misdirected(&answer),
        ("unlisted", Some("API_KEY"), Some("cdn.out-there"))
    );
    assert_eq!(left, [(API.to_owned(), true)]);
    let refused = answer.unwrap_err();
    assert!(
        refused.url().starts_with("https://cdn.out-there"),
        "{refused}"
    );
    assert!(!format!("{refused} {refused:?}").contains(&value()));
}

#[test]
fn a_later_redirect_off_the_hosts_is_refused_where_it_is_met() {
    let client = Led::through(&["https://api.out-there/other", CDN]);
    let request = get(API).bearer(&token(&["api.out-there"]));
    let (answer, left) = sent(&client, following(3), request);
    assert_eq!(misdirected(&answer).2, Some("cdn.out-there"));
    assert_eq!(left.len(), 2);
}

/// A request that carries no bound secret is led as it always was: to
/// another origin, without its credentials.
#[test]
fn a_redirect_of_a_request_bound_to_nothing_is_followed_as_ever() {
    let client = Led::through(&[CDN]);
    let free = Credential::new(Secret::named("API_KEY", value())).unwrap();
    let (answer, left) = sent(&client, following(3), get(API).bearer(&free));
    assert_eq!(answer, Ok(ok()));
    assert_eq!(left, [(API.to_owned(), true), (CDN.to_owned(), false)]);
}

/// A redirect that is not followed is the answer, wherever it leads: no
/// request would have been sent there.
#[test]
fn a_redirect_that_is_not_followed_is_the_answer() {
    let client = Led::through(&[CDN]);
    let request = get(API).bearer(&token(&["api.out-there"]));
    let (answer, left) = sent(&client, Policy::STANDARD, request);
    assert_eq!(answer, Ok(moved(CDN)));
    assert_eq!(left, [(API.to_owned(), true)]);

    // And one to an origin that was not named for the request.
    let client = Led::through(&[CDN]);
    let egress = Egress::new(&client, resolver(), Policy::STANDARD);
    let origins = Origins::new(["https://other.out-there"]).unwrap();
    let request = get(API).bearer(&token(&["api.out-there"]));
    let answer = answered(egress.following(&origins).send(request)).unwrap();
    assert_eq!(answer, Ok(moved(CDN)));
}

/// An origin named for the request is no host the secret is bound to.
#[test]
fn a_redirect_to_a_named_origin_off_the_hosts_is_refused() {
    let client = Led::through(&[CDN]);
    let egress = Egress::new(&client, resolver(), Policy::STANDARD);
    let origins = Origins::new(["https://cdn.out-there"]).unwrap();
    let request = get(API).bearer(&token(&["api.out-there"]));
    let answer = answered(egress.following(&origins).send(request)).unwrap();
    assert_eq!(
        misdirected(&answer),
        ("unlisted", Some("API_KEY"), Some("cdn.out-there"))
    );
    assert_eq!(client.sent().len(), 1);
}

/// A host the secret may go to is no way round the hosts it may not: the
/// request led there is sent no credential, and is still held to the hosts
/// of the one it began as.
#[test]
fn a_redirect_off_the_hosts_by_way_of_one_of_them_is_refused() {
    let client = Led::through(&[CDN, "https://evil.out-there/blob"]);
    let request = get(API).bearer(&token(&["api.out-there", "cdn.out-there"]));
    let (answer, left) = sent(&client, following(3), request);
    assert_eq!(
        misdirected(&answer),
        ("unlisted", Some("API_KEY"), Some("evil.out-there"))
    );
    assert_eq!(left, [(API.to_owned(), true), (CDN.to_owned(), false)]);
}

/// A service sent a secret in a URL can write it into where it leads, so
/// the URL it left holds every request after it.
#[test]
fn a_secret_in_a_url_holds_every_request_it_is_led_to() {
    let secret: Secret<String> = Secret::named("API_KEY", value());
    let secret = secret.only_to(["api.out-there"]).unwrap();
    let url = SecretText::plain([API, "?key="].concat()).and_secret(secret);
    let other = "https://api.out-there/other";
    let leak = ["https://evil.out-there/blob?key=", &value()].concat();
    let client = Led::through(&[other, &leak]);
    let request = Request::new(lunarlight_http::Method::Get, url);
    let (answer, left) = sent(&client, following(3), request);
    assert_eq!(
        misdirected(&answer),
        ("unlisted", Some("API_KEY"), Some("evil.out-there"))
    );
    assert_eq!(left.len(), 2);
    let refused = answer.unwrap_err();
    assert!(!format!("{refused} {refused:?}").contains(&value()));
}
