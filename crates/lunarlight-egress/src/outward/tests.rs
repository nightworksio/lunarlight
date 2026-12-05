use lunarlight_http::Method;
use lunarlight_secret::SecretText;

use super::*;

fn calling(url: &str) -> Request {
    Request::new(Method::Get, SecretText::plain(url))
}

#[test]
fn each_refusal_says_why_and_whether_asking_again_may_help() {
    let failed = Inward::Unresolved(Unresolved("no answer".to_owned()));
    assert_eq!(failed.unanswered(), Unanswered::Unconnected);
    assert_eq!(
        failed.to_string(),
        "its name could not be looked up: no answer"
    );
    for (why, said) in [
        (
            Inward::Nameless,
            "it is not an http or https address with a host",
        ),
        (
            Inward::Addressed,
            "it names a user, and a credential goes in a header",
        ),
        (
            Inward::Nowhere,
            "its host stands for no address that may be reached",
        ),
        (
            Inward::Internal(IpAddr::from([10, 0, 0, 5])),
            "its host stands for an address that is not on the internet",
        ),
        (
            Inward::Unlisted("cdn.example".to_owned()),
            "its host is not one the policy lists",
        ),
    ] {
        assert_eq!(why.unanswered(), Unanswered::Refused);
        assert_eq!(why.to_string(), said);
    }
}

/// Nobody is asked what a name stands for, so the URL is all that is judged.
#[test]
fn a_request_judged_as_written_is_refused_for_an_internal_host_and_held_to_nothing() {
    for url in [
        "http://127.1/",
        "http://0xa9fea9fe/",
        "http://[::1]/",
        "http://localhost/",
        "http://LOCALHOST:8080/",
        "http://localhost./",
        "http://app.localhost/",
    ] {
        let refused = written(calling(url));
        assert!(
            matches!(refused, Err(Inward::Internal(_))),
            "{url}: {refused:?}"
        );
    }
    assert_eq!(
        written(calling("ftp://api.example/")),
        Err(Inward::Nameless)
    );
    for (url, spelled) in [
        ("https://192.88.99.10/x", "https://192.88.99.10/x"),
        ("https://localhost.example/x", "https://localhost.example/x"),
        ("https://notlocalhost/x", "https://notlocalhost/x"),
        ("https:\\\\api.example\\x", "https://api.example/x"),
    ] {
        assert_eq!(written(calling(url)), Ok(calling(spelled)), "{url}");
    }
}
