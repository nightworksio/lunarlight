use std::collections::BTreeMap;

use super::*;

fn environment(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
    let map: BTreeMap<String, String> = pairs
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect();
    move |name| map.get(name).cloned()
}

fn at(url: &str) -> Result<Option<Via>, BuildError> {
    via(&Proxy::At(SecretText::plain(url)), environment(&[]))
}

#[test]
fn no_proxy_is_used_where_none_is_named() {
    assert!(
        via(
            &Proxy::Direct,
            environment(&[("HTTPS_PROXY", "http://p:1")])
        )
        .unwrap()
        .is_none()
    );
    assert!(
        via(&Proxy::Environment, environment(&[]))
            .unwrap()
            .is_none()
    );
    let empty = environment(&[("HTTPS_PROXY", ""), ("ALL_PROXY", "")]);
    assert!(via(&Proxy::Environment, empty).unwrap().is_none());
}

#[test]
fn the_environment_names_the_proxy_and_the_hosts_it_is_bypassed_for() {
    let named = environment(&[
        ("all_proxy", "http://fallback.example:9"),
        ("HTTPS_PROXY", "http://proxy.example:3128"),
        ("no_proxy", " .Internal.example, localhost,,"),
    ]);
    let via = via(&Proxy::Environment, named).unwrap().unwrap();
    assert_eq!((via.host.as_str(), via.port), ("proxy.example", 3128));
    for host in ["internal.example", "db.internal.example", "LOCALHOST"] {
        assert!(via.bypasses(host), "{host}");
    }
    for host in ["xinternal.example", "smtp.example", "internal.example.org"] {
        assert!(!via.bypasses(host), "{host}");
    }
    let everything = environment(&[("ALL_PROXY", "http://p.example"), ("NO_PROXY", "*")]);
    let via = super::via(&Proxy::Environment, everything)
        .unwrap()
        .unwrap();
    assert_eq!((via.port, via.secured), (80, false));
    assert!(via.bypasses("smtp.example"));
    let secured = environment(&[("HTTPS_PROXY", "https://p.example")]);
    let via = super::via(&Proxy::Environment, secured).unwrap().unwrap();
    assert_eq!((via.port, via.secured), (443, true));
}

#[test]
fn a_proxy_s_user_is_sent_as_http_basic_and_never_shown() {
    let via = at("https://us%2Ber+1:p%40ss@[::1]:8080").unwrap().unwrap();
    assert_eq!(via.host, "::1");
    assert!(via.secured);
    let authorization = via.authorization.clone().unwrap();
    let expected = Authorization::basic_header("us+er+1", &Secret::new("p@ss".to_owned()));
    assert_eq!(
        Some(authorization.expose()),
        expected.map(|header| header.expose())
    );
    let shown = format!("{via:?}");
    assert_eq!(
        shown,
        "Via { host: \"::1\", port: 8080, secured: true, .. }"
    );
    let told_nothing = at("http://proxy.example").unwrap().unwrap();
    assert!(told_nothing.authorization.is_none() && !told_nothing.secured);
}

#[test]
fn a_proxy_that_cannot_be_used_says_why_without_its_url() {
    for (url, why) in [
        ("not a url", "its URL cannot be read"),
        (
            "socks5://proxy.example",
            "a tunnel is asked of an http or https proxy alone",
        ),
        ("http:/", "its URL cannot be read"),
        (
            "http://mail:s3cret@proxy.example",
            "its user would be sent in the clear, so it is reached over https or told no user",
        ),
        (
            "http://mail@proxy.example",
            "its user would be sent in the clear, so it is reached over https or told no user",
        ),
        ("https://a%3Ab:c@proxy.example", "its user cannot be sent"),
    ] {
        let reason = why.to_owned();
        assert_eq!(at(url).err(), Some(BuildError::Proxy { reason }), "{url}");
    }
}
