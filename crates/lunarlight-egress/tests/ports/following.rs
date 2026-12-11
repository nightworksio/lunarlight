//! One request let follow redirects to the origins named for it.

use lunarlight_egress::{Egress, Hosts, Origins, Pin, Policy};
use lunarlight_http::{Credential, Headers, Http, Method, Request, Response, UnansweredKind};
use lunarlight_secret::{Secret, SecretText};
use lunarlight_testkit::{FakeResolver, ScriptedHttp, answered};

use crate::shared::{OUT_V4, OUT_V6, at, get, ip};

const API: &str = "https://api.out-there/blob";
const CDN: &str = "https://cdn.out-there/signed";

fn ok() -> Response {
    Response::new(200, Headers::new(), "done")
}

fn moved(location: &str) -> Response {
    Response::new(302, Headers::received([("Location", location)]), "")
}

/// A client that answers a request to each URL with what is beside it.
fn answering<const N: usize>(answers: [(&str, Response); N]) -> ScriptedHttp {
    answers
        .into_iter()
        .fold(ScriptedHttp::default(), |http, (url, response)| {
            http.answering(Method::Get, url, response)
        })
}

/// Where `api.out-there` and `cdn.out-there` are, both out on the internet.
fn resolver() -> FakeResolver {
    at(&[OUT_V4]).with("cdn.out-there", [ip(OUT_V6)])
}

fn named(origins: &[&str]) -> Origins {
    Origins::new(origins).unwrap()
}

fn token() -> Secret<String> {
    Secret::new(["hunter", "2"].concat())
}

/// A request that carries a credential in every way a header can.
fn authenticated(url: &str) -> Request {
    get(url)
        .bearer(&Credential::new(token()).unwrap())
        .header("X-Api-Key", SecretText::secret(token()))
        .header("Cookie", SecretText::plain("session=plain"))
        .accepting("application/octet-stream")
        .identified("acme/1")
}

/// The headers another origin is sent: those that say what is asked for
/// and by what, and nothing that may be a credential.
fn uncredentialed() -> Headers {
    let mut kept = Headers::new();
    kept.add("Accept", SecretText::plain("application/octet-stream"));
    kept.add("User-Agent", SecretText::plain("acme/1"));
    kept
}

/// What each request sent was sent to, and with which headers.
fn sent(http: &ScriptedHttp) -> Vec<(String, Headers)> {
    let sent = http.sent().into_iter();
    sent.map(|request| (request.url.expose().as_str().to_owned(), request.headers))
        .collect()
}

#[test]
fn a_request_follows_a_redirect_to_a_named_origin_where_the_policy_follows_none() {
    let http = answering([(API, moved(CDN)), (CDN, ok())]);
    let resolver = resolver();
    let egress = Egress::new(&http, &resolver, Policy::STANDARD);
    let origins = named(&["https://cdn.out-there"]);
    let answer = answered(egress.following(&origins).send(authenticated(API))).unwrap();
    assert_eq!(answer, Ok(ok()));
    assert_eq!(resolver.asked(), ["api.out-there", "cdn.out-there"]);
    let held: Vec<_> = http.sent().into_iter().map(|sent| sent.addresses).collect();
    assert_eq!(held, [Some(vec![ip(OUT_V4)]), Some(vec![ip(OUT_V6)])]);
}

/// The origin named is let have the request, and no credential: what was
/// meant for the first origin stays with it, whatever its header is called.
#[test]
fn a_named_origin_is_sent_no_credential() {
    let http = answering([(API, moved(CDN)), (CDN, ok())]);
    let egress = Egress::new(&http, resolver(), Policy::STANDARD);
    let origins = named(&["https://cdn.out-there"]);
    answered(egress.following(&origins).send(authenticated(API)))
        .unwrap()
        .unwrap();
    let sent = sent(&http);
    assert_eq!(sent[0], (API.to_owned(), authenticated(API).headers));
    assert_eq!(sent[1], (CDN.to_owned(), uncredentialed()));
}

/// Nothing is sent to an origin the caller did not name: the redirect is
/// the answer, so the caller can read where it led, though the policy itself
/// would follow it.
#[test]
fn a_redirect_to_an_origin_not_named_is_the_answer_and_nothing_is_sent_there() {
    let elsewhere = moved("https://other.out-there/signed");
    for (origins, policy) in [
        (named(&["https://cdn.out-there"]), Policy::STANDARD),
        (named(&[]), Policy::STANDARD),
        (
            named(&["https://cdn.out-there"]),
            Policy {
                redirects: 5,
                ..Policy::STANDARD
            },
        ),
    ] {
        let http = answering([(API, elsewhere.clone())]);
        let resolver = resolver().with("other.out-there", [ip(OUT_V6)]);
        let egress = Egress::new(&http, &resolver, policy);
        let answer = answered(egress.following(&origins).send(authenticated(API))).unwrap();
        assert_eq!(answer, Ok(elsewhere.clone()));
        assert_eq!(http.finish(), Ok(()));
        assert_eq!(resolver.asked(), ["api.out-there"]);
    }
}

/// An origin is its scheme, host and port: the neighbours of a named one are
/// not named.
#[test]
fn an_origin_beside_a_named_one_is_not_followed() {
    let origins = named(&["https://cdn.out-there"]);
    for location in [
        "https://cdn.out-there:8443/signed",
        "https://eu.cdn.out-there/signed",
        "https://cdn.out-there./signed",
    ] {
        let http = answering([(API, moved(location))]);
        let egress = Egress::new(&http, resolver(), Policy::STANDARD);
        let answer = answered(egress.following(&origins).send(get(API))).unwrap();
        assert_eq!(answer, Ok(moved(location)), "{location}");
        assert_eq!(http.finish(), Ok(()), "{location}");
    }
}

#[test]
fn a_redirect_within_the_request_s_own_origin_keeps_its_credentials() {
    let next = "https://api.out-there/blob/2";
    let http = answering([(API, moved("/blob/2")), (next, ok())]);
    let egress = Egress::new(&http, at(&[OUT_V4]), Policy::STANDARD);
    let origins = named(&[]);
    let answer = answered(egress.following(&origins).send(authenticated(API))).unwrap();
    assert_eq!(answer, Ok(ok()));
    assert_eq!(
        sent(&http)[1],
        (next.to_owned(), authenticated(API).headers)
    );
}

/// Once a credential is left behind it is not picked up again, not even
/// where a redirect leads back to the origin it was meant for.
#[test]
fn a_credential_left_behind_is_not_carried_back() {
    let back = "https://api.out-there/again";
    let http = answering([(API, moved(CDN)), (CDN, moved(back)), (back, ok())]);
    let egress = Egress::new(&http, resolver(), Policy::STANDARD);
    let origins = named(&["https://cdn.out-there"]).redirects(2);
    let answer = answered(egress.following(&origins).send(authenticated(API))).unwrap();
    assert_eq!(answer, Ok(ok()));
    let headers: Vec<_> = sent(&http)
        .into_iter()
        .map(|(_, headers)| headers)
        .collect();
    assert_eq!(
        headers,
        [
            authenticated(API).headers,
            uncredentialed(),
            uncredentialed()
        ]
    );
}

#[test]
fn no_more_redirects_are_followed_than_the_origins_say() {
    let last = moved("https://cdn.out-there/3");
    let script = || {
        answering([
            (API, moved("https://cdn.out-there/1")),
            ("https://cdn.out-there/1", moved("https://cdn.out-there/2")),
            ("https://cdn.out-there/2", last.clone()),
        ])
    };
    let origins = named(&["https://cdn.out-there"]);

    let http = answering([(API, moved("https://cdn.out-there/1"))]);
    let egress = Egress::new(&http, resolver(), Policy::STANDARD);
    let none = origins.clone().redirects(0);
    let answer = answered(egress.following(&none).send(get(API))).unwrap();
    assert_eq!(answer, Ok(moved("https://cdn.out-there/1")));
    assert_eq!(http.finish(), Ok(()));

    let http = script();
    let policy = Policy {
        redirects: 1,
        ..Policy::STANDARD
    };
    let egress = Egress::new(&http, resolver(), policy);
    let two = origins.redirects(2);
    let answer = answered(egress.following(&two).send(get(API))).unwrap();
    assert_eq!(answer, Ok(last));
    assert_eq!(http.finish(), Ok(()));
}

/// The redirects one request may follow are its own: the same client sends
/// every other request as the policy says.
#[test]
fn another_request_on_the_same_client_keeps_the_policy() {
    let http = answering([(API, moved(CDN)), (API, moved(CDN)), (CDN, ok())]);
    let egress = Egress::new(&http, resolver(), Policy::STANDARD);
    let origins = named(&["https://cdn.out-there"]);
    assert_eq!(answered(egress.send(get(API))).unwrap(), Ok(moved(CDN)));
    let following = egress.following(&origins);
    assert_eq!(answered(following.send(get(API))).unwrap(), Ok(ok()));
    assert_eq!(http.finish(), Ok(()));
}

/// Naming an origin lets a redirect be followed there and nothing more: the
/// rest of the redirect rule holds as it does for every request.
#[test]
fn only_a_get_without_a_body_is_followed_and_never_out_of_tls() {
    let origins = named(&["https://cdn.out-there", "http://cdn.out-there"]);
    let downgrade = moved("http://cdn.out-there/signed");
    for (request, answer) in [
        (
            Request {
                method: Method::Post,
                ..get(API)
            },
            moved(CDN),
        ),
        (get(API).body("{}"), moved(CDN)),
        (get(API), downgrade.clone()),
    ] {
        let http = ScriptedHttp::default().answering(request.method, API, answer.clone());
        let egress = Egress::new(&http, resolver(), Policy::STANDARD);
        let following = egress.following(&origins);
        assert_eq!(answered(following.send(request)).unwrap(), Ok(answer));
        assert_eq!(http.finish(), Ok(()));
    }
}

/// A named origin is still judged by the policy: it has to be on the list of
/// hosts where there is one, and may not lead inward.
#[test]
fn a_named_origin_is_held_to_the_rest_of_the_policy() {
    let origins = named(&["https://cdn.out-there"]);
    let listed = Policy::STANDARD.only(Hosts::new(["api.out-there"]).unwrap());
    let inward = at(&[OUT_V4]).with("cdn.out-there", [ip("10.0.0.5")]);
    for (policy, resolver, said) in [
        (listed, resolver(), "its host is not one the policy lists"),
        (
            Policy::STANDARD,
            inward,
            "its host stands for an address that is not on the internet",
        ),
    ] {
        let http = answering([(API, moved(CDN))]);
        let egress = Egress::new(&http, resolver, policy);
        let refused = answered(egress.following(&origins).send(get(API)))
            .unwrap()
            .unwrap_err();
        assert_eq!(refused.unanswered(), UnansweredKind::Refused);
        assert_eq!(refused.reason(), said);
        assert_eq!(refused.url(), "https://cdn.out-there[REDACTED]");
        assert_eq!(http.finish(), Ok(()));
    }
}

#[test]
fn a_request_held_to_addresses_or_to_a_pin_is_not_redirected() {
    let origins = named(&["https://cdn.out-there"]);
    let held = Request {
        addresses: Some(vec![ip(OUT_V4)]),
        ..get(API)
    };
    let pinned = Policy {
        pins: Some(vec![Pin::new([0; 32])]),
        ..Policy::STANDARD
    };
    for (policy, request) in [(Policy::STANDARD, held), (pinned, get(API))] {
        let http = answering([(API, moved(CDN))]);
        let egress = Egress::new(&http, resolver(), policy);
        let answer = answered(egress.following(&origins).send(request)).unwrap();
        assert_eq!(answer, Ok(moved(CDN)));
        assert_eq!(http.finish(), Ok(()));
    }
}

/// A request the policy refuses is refused before its origin counts for
/// anything.
#[test]
fn a_request_the_policy_refuses_is_refused_with_origins_too() {
    let http = ScriptedHttp::default();
    let egress = Egress::new(&http, at(&["10.0.0.5"]), Policy::STANDARD);
    let origins = named(&["https://api.out-there"]);
    let refused = answered(egress.following(&origins).send(get(API)))
        .unwrap()
        .unwrap_err();
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
    assert_eq!(http.finish(), Ok(()));
}
