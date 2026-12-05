use lunarlight_http::{Headers, Method, Unanswered};
use lunarlight_secret::SecretText;

use super::*;
use crate::pin::Pin;
use crate::testing::{OUT_V4, OUT_V6, Scripted, Standing, ip, now};

fn get(url: &str) -> Request {
    Request::new(Method::Get, SecretText::plain(url))
}

fn ok() -> Response {
    Response::new(200, Headers::new(), "done")
}

fn moved(location: &str) -> Response {
    Response::new(302, Headers::received([("Location", location)]), "")
}

fn following(redirects: u8) -> Policy {
    Policy {
        redirects,
        ..Policy::STANDARD
    }
}

#[test]
fn a_request_is_sent_held_to_the_addresses_it_was_checked_for() {
    let egress = Egress::new(
        Scripted::new([ok()]),
        Standing::at(&[OUT_V4]),
        Policy::STANDARD,
    );
    let answer = now(egress.send(get("https://api.example/x")));
    assert_eq!(answer, Ok(ok()));
    assert_eq!(
        egress.client.sent(),
        [Request {
            addresses: Some(vec![ip(OUT_V4)]),
            ..get("https://api.example/x")
        }]
    );
}

#[test]
fn a_request_that_leads_inward_is_refused_unsent_and_the_address_is_not_named() {
    let egress = Egress::new(
        Scripted::new([]),
        Standing::at(&["10.0.0.5"]),
        Policy::STANDARD,
    );
    let refused = now(egress.send(get("https://api.example/x"))).unwrap_err();
    assert_eq!(refused.unanswered(), Unanswered::Refused);
    assert_eq!(
        refused.to_string(),
        "https://api.example/x may not be reached: \
         its host stands for an address that is not on the internet"
    );
    assert_eq!(egress.client.sent(), Vec::new());
}

#[test]
fn a_name_that_cannot_be_looked_up_may_be_asked_again() {
    let egress = Egress::new(
        Scripted::new([]),
        Standing::failing("no answer"),
        Policy::STANDARD,
    );
    let failed = now(egress.send(get("https://api.example/x"))).unwrap_err();
    assert_eq!(failed.unanswered(), Unanswered::Unconnected);
}

#[test]
fn a_request_reads_no_more_than_the_policy_and_no_more_than_it_asked() {
    let policy = Policy {
        body_most: 4,
        ..Policy::STANDARD
    };
    let egress = Egress::new(Scripted::new([ok(), ok()]), Standing::at(&[OUT_V4]), policy);
    now(egress.send(get("https://api.example/"))).unwrap();
    now(egress.send(get("https://api.example/").at_most(2))).unwrap();
    let most: Vec<usize> = egress.client.sent().iter().map(|sent| sent.most).collect();
    assert_eq!(most, [4, 2]);
}

/// Where internal addresses are allowed nothing is looked up, and a URL is
/// still read the one way.
#[test]
fn an_internal_address_is_reached_where_the_policy_says_so() {
    let egress = Egress::new(
        Scripted::new([ok(), ok()]),
        Standing::at(&[]),
        Policy::STANDARD.internal_allowed(),
    );
    now(egress.send(get("http://127.1:8080/x"))).unwrap();
    now(egress.send(get("http://media:8096/x"))).unwrap();
    assert_eq!(
        egress.client.sent(),
        [get("http://127.0.0.1:8080/x"), get("http://media:8096/x")]
    );
    assert_eq!(egress.resolver.asked(), Vec::<String>::new());
    for url in ["file:///etc/passwd", "http://ana:word@media/"] {
        let refused = now(egress.send(get(url))).unwrap_err();
        assert_eq!(refused.unanswered(), Unanswered::Refused, "{url}");
    }
}

#[test]
fn a_redirect_is_answered_and_not_followed_unless_the_policy_says_so() {
    let answer = moved("https://cdn.example/");
    let egress = Egress::new(
        Scripted::new([answer.clone()]),
        Standing::at(&[OUT_V4]),
        Policy::STANDARD,
    );
    assert_eq!(now(egress.send(get("https://api.example/"))), Ok(answer));
}

#[test]
fn each_host_a_request_is_redirected_to_is_checked_for_itself() {
    let egress = Egress::new(
        Scripted::new([moved("https://cdn.example/c"), ok()]),
        Standing::rebinding(&[&[OUT_V4], &[OUT_V6]]),
        following(2),
    );
    assert_eq!(now(egress.send(get("https://api.example/"))), Ok(ok()));
    assert_eq!(egress.resolver.asked(), ["api.example", "cdn.example"]);
    let held: Vec<_> = egress
        .client
        .sent()
        .into_iter()
        .map(|sent| sent.addresses)
        .collect();
    assert_eq!(held, [Some(vec![ip(OUT_V4)]), Some(vec![ip(OUT_V6)])]);
}

#[test]
fn a_redirect_inward_is_refused_and_says_where_it_led() {
    for location in [
        "https://169.254.169.254/latest/meta-data",
        "https://0xa9fea9fe/",
        "https://[::1]/",
    ] {
        let egress = Egress::new(
            Scripted::new([moved(location)]),
            Standing::at(&[OUT_V4]),
            following(2),
        );
        let refused = now(egress.send(get("https://api.example/"))).unwrap_err();
        assert_eq!(refused.unanswered(), Unanswered::Refused, "{location}");
        assert_eq!(egress.client.sent().len(), 1, "{location}");
    }
    let egress = Egress::new(
        Scripted::new([moved("https://cdn.example/c?key=x")]),
        Standing::rebinding(&[&[OUT_V4], &["10.0.0.5"]]),
        following(2),
    );
    let refused = now(egress.send(get("https://api.example/"))).unwrap_err();
    assert_eq!(refused.url(), "https://cdn.example[REDACTED]");
}

#[test]
fn no_more_redirects_are_followed_than_the_policy_says() {
    let last = moved("/3");
    let egress = Egress::new(
        Scripted::new([moved("/1"), moved("/2"), last.clone()]),
        Standing::at(&[OUT_V4]),
        following(2),
    );
    assert_eq!(now(egress.send(get("https://api.example/"))), Ok(last));
    assert_eq!(egress.client.sent().len(), 3);
}

#[test]
fn a_request_held_to_addresses_or_to_a_pin_is_not_redirected() {
    let answer = moved("https://cdn.example/");
    let held = Request {
        addresses: Some(vec![ip(OUT_V4)]),
        ..get("https://api.example/")
    };
    let pinned = Policy {
        pins: Some(vec![Pin::new([0; 32])]),
        ..following(2)
    };
    for (policy, request) in [(following(2), held), (pinned, get("https://api.example/"))] {
        let egress = Egress::new(
            Scripted::new([answer.clone()]),
            Standing::at(&[OUT_V4]),
            policy,
        );
        assert_eq!(now(egress.send(request)), Ok(answer.clone()));
    }
}

/// A client that can be held to addresses is not led inward by them because
/// names are left unchecked.
#[test]
fn addresses_a_request_is_held_to_are_judged_where_names_are_not() {
    let egress = Egress::new(
        Scripted::new([ok()]),
        Standing::at(&[]),
        Policy::STANDARD.names_unchecked(),
    );
    let held = |address| Request {
        addresses: Some(vec![ip(address)]),
        ..get("https://api.example/")
    };
    assert_eq!(now(egress.send(held(OUT_V4))), Ok(ok()));
    let refused = now(egress.send(held("10.0.0.5"))).unwrap_err();
    assert_eq!(refused.unanswered(), Unanswered::Refused);
    assert_eq!(egress.resolver.asked(), Vec::<String>::new());
}

/// A redirect leads to another host, whose spelling is judged as the first
/// one's was.
#[test]
fn a_redirect_is_judged_as_written_where_names_are_unchecked() {
    let client = Scripted::new([moved("https://cdn.example/"), moved("https://127.1/")]);
    let policy = following(2).names_unchecked();
    let egress = Egress::hosted(client, policy).unwrap();
    let refused = now(egress.send(get("https://api.example/"))).unwrap_err();
    assert_eq!(refused.unanswered(), Unanswered::Refused);
    let held = egress.client.sent().into_iter().map(|sent| sent.addresses);
    assert_eq!(held.collect::<Vec<_>>(), [None, None]);
}
