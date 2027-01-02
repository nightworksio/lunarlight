use lunarlight_http::Method;
use lunarlight_secret::SecretText;

use super::*;

fn calling(url: &str) -> Request {
    Request::new(Method::Get, SecretText::plain(url))
}

#[test]
fn each_refusal_says_why_and_whether_asking_again_may_help() {
    let failed = InwardError::Unresolved(ResolverError::new("no answer"));
    assert_eq!(failed.unanswered(), UnansweredKind::Unconnected);
    assert_eq!(failed.kind(), "unresolved");
    assert_eq!(
        failed.to_string(),
        "its name could not be looked up: no answer"
    );
    assert_eq!(
        lunarlight_said::Says::said(&failed).json(),
        r#"{"id":"egress.inward.unresolved","arguments":{"reason":null}}"#
    );
    for (why, kind, said) in [
        (
            InwardError::Nameless,
            "nameless",
            "it is not a web address with a host",
        ),
        (
            InwardError::Addressed,
            "addressed",
            "it names a user, and a credential goes in a header",
        ),
        (
            InwardError::Nowhere,
            "nowhere",
            "its host stands for no address that may be reached",
        ),
        (
            InwardError::Internal(IpAddr::from([10, 0, 0, 5])),
            "internal",
            "its host stands for an address that is not on the internet",
        ),
        (
            InwardError::SpecialUse("local"),
            "special_use",
            "its host is a special-use name, which leads nowhere on the internet",
        ),
        (
            InwardError::OneLabel,
            "one_label",
            "its host is a name of one label, which no host on the internet has",
        ),
        (
            InwardError::Unlisted("cdn.example".to_owned()),
            "unlisted",
            "its host is not one the policy lists",
        ),
        (
            InwardError::Own(IpAddr::from([192, 88, 99, 10])),
            "own",
            "its host stands for an address of this host's own",
        ),
    ] {
        assert_eq!(why.unanswered(), UnansweredKind::Refused);
        assert_eq!(why.to_string(), said);
        assert_eq!(why.kind(), kind);
        assert_eq!(
            lunarlight_said::Says::said(&why).id(),
            format!("egress.inward.{kind}")
        );
    }
}

#[test]
fn a_misdirected_secret_is_said_in_the_secret_s_own_message() {
    let key: lunarlight_secret::Secret<String> =
        lunarlight_secret::Secret::named("API_KEY", "tok-4f9a");
    let key = key.only_to(["api.example"]).unwrap();
    let refused = key.misdirected(Some("evil.example"), true).unwrap();
    let why = InwardError::Misdirected(refused.clone());
    let own = lunarlight_said::Says::said(&refused).json();
    assert_eq!(why.to_string(), refused.to_string());
    assert_eq!(
        lunarlight_said::Says::said(&why).json(),
        format!(r#"{{"id":"egress.inward.misdirected","arguments":{{"refusal":{own}}}}}"#)
    );
}

/// Nobody is asked what a name stands for, so the URL is all that is judged.
#[test]
fn a_request_judged_as_written_is_refused_for_an_internal_host_and_held_to_nothing() {
    for url in ["http://127.1/", "http://0xa9fea9fe/", "http://[::1]/"] {
        let refused = written(calling(url), &OneLabel::NONE);
        assert!(
            matches!(refused, Err(InwardError::Internal(_))),
            "{url}: {refused:?}"
        );
    }
    assert_eq!(
        written(calling("ftp://api.out-there/"), &OneLabel::NONE),
        Err(InwardError::Nameless)
    );
    for (url, spelled) in [
        ("https://192.88.99.10/x", "https://192.88.99.10/x"),
        (
            "https://localhost.out-there/x",
            "https://localhost.out-there/x",
        ),
        ("https:\\\\api.out-there\\x", "https://api.out-there/x"),
    ] {
        assert_eq!(
            written(calling(url), &OneLabel::NONE),
            Ok(calling(spelled)),
            "{url}"
        );
    }
}

/// A special-use name is refused as it is written, the names that stand for
/// this machine among them: nothing is looked up where a request is judged
/// as written, so no policy has one looked up there.
#[test]
fn a_special_use_name_is_refused_as_written() {
    for (url, listed) in [
        ("http://localhost/", "localhost"),
        ("http://LOCALHOST:8080/", "localhost"),
        ("http://localhost./", "localhost"),
        ("http://app.localhost/", "localhost"),
        ("https://api.example/", "example"),
        ("https://printer.local/", "local"),
        ("https://db.internal/", "internal"),
        ("https://nas.lan/", "lan"),
        ("https://box.localdomain/", "localdomain"),
    ] {
        assert_eq!(
            written(calling(url), &OneLabel::NONE),
            Err(InwardError::SpecialUse(listed)),
            "{url}"
        );
    }
}

/// The names of this machine are its address however special-use names are
/// taken, and only those names are.
#[test]
fn the_names_of_this_machine_are_its_address_wherever_names_are_looked_up() {
    let here = Err(InwardError::Internal(IpAddr::V4(Ipv4Addr::LOCALHOST)));
    for name in [
        "localhost",
        "LocalHost",
        "localhost.",
        "app.localhost",
        "a.b.LOCALHOST.",
    ] {
        assert_eq!(named(name, SpecialUse::LookedUp), here, "{name}");
        assert_eq!(
            named(name, SpecialUse::Refused),
            Err(InwardError::SpecialUse("localhost")),
            "{name}"
        );
    }
    for name in [
        "localhost.out-there",
        "printer.local",
        "db.internal",
        "nas.lan",
        "api.example",
    ] {
        assert_eq!(named(name, SpecialUse::LookedUp), Ok(()), "{name}");
    }
}

/// What passed the rest of the policy is matched against the host's own
/// addresses: those it is held to, and the host written as an address.
#[test]
fn an_address_of_the_hosts_own_is_refused_however_it_is_reached() {
    let own = IpAddr::from([192, 88, 99, 10]);
    let policy = Policy::STANDARD.own([own]);
    let other = IpAddr::from([192, 88, 99, 11]);
    assert_eq!(elsewhere(&policy, "api.out-there", Some(&[other])), Ok(()));
    assert_eq!(elsewhere(&policy, "api.out-there", None), Ok(()));
    assert_eq!(
        elsewhere(&policy, "api.out-there", Some(&[other, own])),
        Err(InwardError::Own(own))
    );
    assert_eq!(
        elsewhere(&policy, "192.88.99.10", None),
        Err(InwardError::Own(own))
    );
    let mapped = "[::ffff:c058:630a]";
    assert!(matches!(
        elsewhere(&policy, mapped, None),
        Err(InwardError::Own(_))
    ));
    assert_eq!(
        elsewhere(&Policy::STANDARD, "192.88.99.10", Some(&[own])),
        Ok(()),
        "a policy that names none refuses none"
    );
}

/// A name of one label is refused as it is written, whether or not
/// special-use names are looked up, and one the policy names is not.
#[test]
fn a_name_of_one_label_is_refused_unless_it_is_named() {
    for name in ["db", "db.", "notlocalhost", "localhost-a"] {
        for special in SpecialUse::ALL {
            assert_eq!(named(name, special), Err(InwardError::OneLabel), "{name}");
        }
    }
    let let_in = OneLabel::new(["db", "localhost"]).unwrap();
    for url in ["http://db:5432/", "http://DB./", "http://localhost/"] {
        assert!(written(calling(url), &let_in).is_ok(), "{url}");
    }
    assert_eq!(
        written(calling("http://redis/"), &let_in),
        Err(InwardError::OneLabel)
    );
    assert_eq!(
        written(calling("http://app.localhost/"), &let_in),
        Err(InwardError::SpecialUse("localhost"))
    );
}

#[test]
fn a_refusal_printed_for_debugging_withholds_what_its_message_withholds() {
    let internal: IpAddr = "10.1.2.3".parse().unwrap();
    let own: IpAddr = "192.168.7.7".parse().unwrap();
    for (inward, shown) in [
        (InwardError::Internal(internal), "Internal([REDACTED])"),
        (InwardError::Own(own), "Own([REDACTED])"),
        (
            InwardError::Unlisted("db.corp.example".to_owned()),
            "Unlisted([REDACTED])",
        ),
        (InwardError::Nameless, "Nameless"),
        (InwardError::Addressed, "Addressed"),
        (InwardError::Nowhere, "Nowhere"),
        (InwardError::OneLabel, "OneLabel"),
        (InwardError::Cleartext, "Cleartext"),
        (
            InwardError::SpecialUse("internal"),
            "SpecialUse(\"internal\")",
        ),
    ] {
        assert_eq!(format!("{inward:?}"), shown);
    }
    let failed = format!(
        "{:?}",
        InwardError::Unresolved(ResolverError::new("no answer"))
    );
    assert!(failed.starts_with("Unresolved("), "{failed}");
}
