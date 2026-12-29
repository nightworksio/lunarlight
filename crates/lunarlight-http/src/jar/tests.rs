use std::time::Duration;

use lunarlight_testkit::StoppedClock;

use super::*;
use crate::headers::Headers;

const LOGIN: &str = "http://127.0.0.1:8080/api/v2/auth/login";
const QUEUE: &str = "http://127.0.0.1:8080/api/v2/torrents/info";
const OTHER: &str = "http://127.0.0.1:9696/api/v1/indexer";

fn clock() -> StoppedClock {
    StoppedClock::at(Timestamp::from_second(1_700_000_000).unwrap())
}

fn cookie(text: &str) -> SetCookie {
    SetCookie::parse(text).unwrap()
}

fn sent<C: Clock>(jar: &Jar<C>, url: &str) -> Option<String> {
    jar.header(url).map(|header| header.expose().to_string())
}

fn refused<C: Clock>(jar: &Jar<C>, url: &str, text: &str) -> Option<&'static str> {
    jar.set(url, &cookie(text)).err().map(|error| error.kind())
}

fn answered(cookies: &[&str]) -> Response {
    let headers = cookies.iter().map(|cookie| ("Set-Cookie", *cookie));
    Response::new(200, Headers::received(headers), "")
}

/// Every service on one address is a port of its own, and a store that keeps
/// cookies by host hands one service's session to all of them.
#[test]
fn a_cookie_set_by_one_service_is_never_sent_to_another() {
    let jar = Jar::new(clock());
    let refused = jar.store(LOGIN, &answered(&["SID=a-session-token; path=/"]));
    assert_eq!(refused, []);
    assert_eq!(sent(&jar, OTHER), None);
    assert_eq!(sent(&jar, "https://127.0.0.1:8080/"), None);
}

/// A store that leaked nothing and remembered nothing would be no store.
#[test]
fn a_cookie_comes_back_to_the_service_that_set_it() {
    let jar = Jar::new(clock());
    jar.store(LOGIN, &answered(&["SID=a-session-token; path=/"]));
    assert_eq!(sent(&jar, QUEUE).as_deref(), Some("SID=a-session-token"));
    let header = jar.header(QUEUE).unwrap();
    assert_eq!(header.redacted(), "SID=[REDACTED]");
}

#[test]
fn by_host_a_cookie_goes_to_every_port_and_both_schemes() {
    let jar = Jar::new(clock()).scope(Scope::Host);
    assert_eq!(jar.kept_by(), Scope::Host);
    jar.store(LOGIN, &answered(&["SID=a; path=/"]));
    assert_eq!(sent(&jar, OTHER).as_deref(), Some("SID=a"));
    assert_eq!(sent(&jar, "https://127.0.0.1/").as_deref(), Some("SID=a"));
    assert_eq!(sent(&jar, "http://127.0.0.2/"), None);
}

#[test]
fn a_domain_widens_by_host_and_is_held_to_the_origin_by_origin() {
    let set = "https://api.example.com/login";
    let sibling = "https://www.example.com/";
    let host = Jar::new(clock()).scope(Scope::Host);
    assert_eq!(refused(&host, set, "a=1; Domain=.Example.com"), None);
    assert_eq!(sent(&host, sibling).as_deref(), Some("a=1"));
    assert_eq!(sent(&host, "https://example.com/").as_deref(), Some("a=1"));
    assert_eq!(sent(&host, "https://notexample.com/"), None);
    let origin = Jar::new(clock());
    assert_eq!(origin.kept_by(), Scope::Origin);
    assert_eq!(refused(&origin, set, "a=1; Domain=example.com"), None);
    assert_eq!(sent(&origin, sibling), None);
    assert_eq!(sent(&origin, set).as_deref(), Some("a=1"));
}

#[test]
fn a_domain_the_host_is_not_within_or_a_public_suffix_is_refused_in_either_scope() {
    let set = "https://api.example.co.uk/";
    for scope in [Scope::Origin, Scope::Host] {
        let jar = Jar::new(clock()).scope(scope).public_suffixes([".CO.uk"]);
        assert_eq!(
            refused(&jar, set, "a=1; Domain=other.example"),
            Some("domain")
        );
        assert_eq!(
            refused(&jar, set, "a=1; Domain=pi.example.co.uk"),
            Some("domain")
        );
        assert_eq!(
            refused(&jar, set, "a=1; Domain=co.uk"),
            Some("public_suffix")
        );
        assert_eq!(refused(&jar, set, "a=1; Domain=uk"), Some("public_suffix"));
        assert_eq!(refused(&jar, set, "a=1; Domain=example.co.uk"), None);
        assert_eq!(jar.len(), 1, "{scope:?}");
    }
    // A public suffix that is the host itself is the host's alone.
    let host = Jar::new(clock()).scope(Scope::Host);
    assert_eq!(
        refused(&host, "http://localhost/", "a=1; Domain=localhost"),
        None
    );
    assert_eq!(
        sent(&host, "http://localhost:3000/").as_deref(),
        Some("a=1")
    );
    assert_eq!(sent(&host, "http://a.localhost/"), None);
    // A domain of `.` is none.
    assert_eq!(refused(&host, "http://a.example/", "b=2; Domain=."), None);
    assert_eq!(sent(&host, "http://b.a.example/"), None);
}

#[test]
fn an_address_is_under_nothing_but_itself() {
    let jar = Jar::new(clock()).scope(Scope::Host);
    assert_eq!(
        refused(&jar, "http://10.0.0.1/", "a=1; Domain=0.0.1"),
        Some("domain")
    );
    assert_eq!(
        refused(&jar, "http://10.0.0.1/", "a=1; Domain=10.0.0.1"),
        None
    );
    assert_eq!(sent(&jar, "http://10.0.0.1:81/").as_deref(), Some("a=1"));
    assert_eq!(
        refused(&jar, "http://[::1]/", "b=2; Domain=1]"),
        Some("public_suffix")
    );
    assert!(is_address("[::1]"));
    assert!(is_address("1.2.3.4."));
    assert!(is_address("a.0x7f"));
    assert!(!is_address("a.example"));
}

#[test]
fn secure_is_set_over_https_alone_and_sent_over_it_alone() {
    let jar = Jar::new(clock()).scope(Scope::Host);
    assert_eq!(
        refused(&jar, "http://a.example/", "s=1; Secure"),
        Some("secure")
    );
    assert_eq!(refused(&jar, "https://a.example/", "s=1; Secure"), None);
    assert_eq!(sent(&jar, "http://a.example/"), None);
    assert_eq!(sent(&jar, "https://a.example/").as_deref(), Some("s=1"));
    // Plain `http` sets nothing that would stand beside it.
    assert_eq!(refused(&jar, "http://a.example/", "s=2"), Some("overwrite"));
    assert_eq!(
        refused(&jar, "http://a.example/x", "s=2; Path=/x"),
        Some("overwrite")
    );
    assert_eq!(refused(&jar, "http://b.example/", "s=2"), None);
    assert_eq!(refused(&jar, "https://a.example/", "s=3"), None);
    // By origin, `http` and `https` are two places, and neither shadows.
    let origin = Jar::new(clock());
    assert_eq!(refused(&origin, "https://a.example/", "s=1; Secure"), None);
    assert_eq!(refused(&origin, "http://a.example/", "s=2"), None);
    assert_eq!(sent(&origin, "http://a.example/").as_deref(), Some("s=2"));
}

#[test]
fn same_site_none_needs_secure_and_the_prefixes_hold_what_they_promise() {
    let jar = Jar::new(clock()).scope(Scope::Host);
    let https = "https://a.example/x/y";
    assert_eq!(
        refused(&jar, https, "n=1; SameSite=None"),
        Some("same_site")
    );
    assert_eq!(refused(&jar, https, "n=1; SameSite=None; Secure"), None);
    assert_eq!(refused(&jar, https, "l=1; SameSite=Lax; HttpOnly"), None);
    assert_eq!(refused(&jar, https, "__Secure-a=1"), Some("prefix"));
    assert_eq!(refused(&jar, https, "__secure-a=1; Secure"), None);
    assert_eq!(refused(&jar, https, "__Host-a=1; Secure"), Some("prefix"));
    assert_eq!(
        refused(&jar, https, "__HOST-a=1; Secure; Path=/x"),
        Some("prefix")
    );
    let domain = "__Host-a=1; Secure; Path=/; Domain=a.example";
    assert_eq!(refused(&jar, https, domain), Some("prefix"));
    assert_eq!(refused(&jar, https, "__Host-a=1; Path=/"), Some("prefix"));
    assert_eq!(refused(&jar, https, "__Host-a=1; Secure; Path=/"), None);
}

#[test]
fn a_set_cookie_that_is_no_cookie_is_not_kept() {
    let jar = Jar::new(clock()).scope(Scope::Host);
    let url = "https://a.example/";
    let answer = answered(&["a=1; Domain=..example", "b=2; Domain=. a.example", "c=3"]);
    assert_eq!(jar.store(url, &answer), Vec::<JarError>::new());
    assert_eq!(jar.len(), 1);
    assert_eq!(sent(&jar, "https://b.a.example/"), None);
    assert_eq!(sent(&jar, url).as_deref(), Some("c=3"));
}

#[test]
fn a_control_character_or_a_long_cookie_is_refused() {
    let jar = Jar::new(clock());
    let url = "https://a.example/";
    // A cookie read holds none, so the path a URL gives one is all that can.
    let below = "https://a.example/\u{1}/x";
    assert_eq!(refused(&jar, below, "a=1"), Some("character"));
    assert_eq!(refused(&jar, below, "a=1; Path=/"), None);
    assert_eq!(refused(&jar, "https://a.example/\t/x", "b=1"), None);
    assert_eq!(refused(&jar, url, "c=1\t2"), None);
    for text in [
        "a=1\u{1}",
        "a=1; Path=/\u{7f}",
        "a=1; Domain=a\u{0}.example",
    ] {
        assert!(jar.store(url, &answered(&[text])).is_empty(), "{text:?}");
    }
    assert_eq!(sent(&jar, url).as_deref(), Some("a=1; c=1\t2"));
    let long = SetCookie::new("a", Secret::new("v".repeat(4096))).unwrap();
    assert_eq!(jar.set(url, &long), Err(JarError(JarKind::TooLong)));
    let held = SetCookie::new("a", Secret::new("v".repeat(4095))).unwrap();
    assert_eq!(jar.set(url, &held), Ok(()));
    for url in ["ftp://a.example/", "/relative", "https://:443/"] {
        assert_eq!(refused(&jar, url, "a=1"), Some("url"), "{url}");
    }
    assert_eq!(jar.header("mailto:a@a.example"), None);
}

#[test]
fn a_path_holds_the_path_and_below_it() {
    let jar = Jar::new(clock());
    let url = "https://a.example/docs/web/page";
    jar.set(url, &cookie("deep=1")).unwrap();
    jar.set(url, &cookie("root=1; Path=/")).unwrap();
    jar.set(url, &cookie("slash=1; Path=/docs/")).unwrap();
    assert_eq!(
        sent(&jar, "https://a.example/docs/web/x").as_deref(),
        Some("deep=1; slash=1; root=1")
    );
    assert_eq!(
        sent(&jar, "https://a.example/docs/web").as_deref(),
        Some("deep=1; slash=1; root=1")
    );
    assert_eq!(
        sent(&jar, "https://a.example/docs/webby").as_deref(),
        Some("slash=1; root=1")
    );
    assert_eq!(
        sent(&jar, "https://a.example/docs").as_deref(),
        Some("root=1")
    );
    assert_eq!(sent(&jar, "https://a.example").as_deref(), Some("root=1"));
    assert_eq!(default_path("/a"), "/");
    assert_eq!(default_path("/a/b/"), "/a/b");
    assert_eq!(default_path(""), "/");
    assert!(paths_match("/a", "/a"));
    assert!(!paths_match("/ab", "/a"));
}

#[test]
fn a_cookie_takes_the_place_of_its_namesake_and_keeps_when_that_was_made() {
    let jar = Jar::new(clock());
    let url = "https://a.example/";
    jar.set(url, &cookie("a=1")).unwrap();
    jar.set(url, &cookie("b=1")).unwrap();
    jar.set(url, &cookie("a=2")).unwrap();
    assert_eq!(sent(&jar, url).as_deref(), Some("a=2; b=1"));
    jar.set(url, &cookie("a=3; Path=/x")).unwrap();
    assert_eq!(
        sent(&jar, "https://a.example/x").as_deref(),
        Some("a=3; a=2; b=1")
    );
    assert_eq!(jar.len(), 3);
}

#[test]
fn a_cookie_lives_as_its_max_age_or_its_expires_says() {
    let clock = clock();
    let jar = Jar::new(clock.clone());
    let url = "https://a.example/";
    jar.set(
        url,
        &cookie("m=1; Max-Age=10; Expires=Wed, 09 Jun 2100 10:18:14 GMT"),
    )
    .unwrap();
    jar.set(url, &cookie("e=1; Expires=Tue, 14 Nov 2023 22:13:40 GMT"))
        .unwrap();
    jar.set(url, &cookie("s=1")).unwrap();
    clock.advance(Duration::from_secs(9));
    assert_eq!(sent(&jar, url).as_deref(), Some("m=1; e=1; s=1"));
    clock.advance(Duration::from_secs(1));
    assert_eq!(sent(&jar, url).as_deref(), Some("e=1; s=1"));
    clock.advance(Duration::from_secs(10));
    assert_eq!(sent(&jar, url).as_deref(), Some("s=1"));
    assert!(!jar.is_empty(), "a jar holding a cookie is not empty");
    jar.set(url, &cookie("s=; Max-Age=0")).unwrap();
    assert_eq!(sent(&jar, url), None);
    assert!(jar.is_empty());
}

#[test]
fn an_expiry_past_400_days_is_held_to_400_days() {
    let clock = clock();
    let jar = Jar::new(clock.clone());
    let url = "https://a.example/";
    jar.set(url, &cookie("far=1; Expires=Wed, 09 Jun 2100 10:18:14 GMT"))
        .unwrap();
    clock.advance(Duration::from_secs(u64::from(MOST_MAX_AGE) - 1));
    assert_eq!(jar.len(), 1);
    clock.advance(Duration::from_secs(1));
    assert_eq!(jar.len(), 0);
    // A cookie a server wrote with a longer `Max-Age` is held to it too.
    let written = SetCookie::new("w", Secret::new("1".to_owned()))
        .unwrap()
        .max_age(u32::MAX);
    jar.set(url, &written).unwrap();
    clock.advance(Duration::from_secs(u64::from(MOST_MAX_AGE) - 1));
    assert_eq!(jar.len(), 1);
    clock.advance(Duration::from_secs(1));
    assert_eq!(jar.len(), 0);
    let edge = StoppedClock::at(Timestamp::MAX);
    assert_eq!(
        expiry(&cookie("a=1; Max-Age=5"), edge.now()),
        Some(Timestamp::MAX)
    );
}

#[test]
fn past_its_limits_the_cookie_used_longest_ago_goes() {
    let two = NonZeroUsize::new(2).unwrap();
    let three = NonZeroUsize::new(3).unwrap();
    let jar = Jar::new(clock()).limits(two, three);
    let a = "https://a.example/";
    let b = "https://b.example/";
    jar.set(a, &cookie("one=1")).unwrap();
    jar.set(a, &cookie("two=1")).unwrap();
    // Sending `a` makes both used last; `one` was made first, so it goes.
    sent(&jar, a);
    jar.set(a, &cookie("three=1")).unwrap();
    assert_eq!(sent(&jar, a).as_deref(), Some("two=1; three=1"));
    jar.set(b, &cookie("four=1")).unwrap();
    jar.set(b, &cookie("five=1")).unwrap();
    // Four in all, past three: the one used longest ago of any origin goes.
    assert_eq!(sent(&jar, a).as_deref(), Some("three=1"));
    assert_eq!(sent(&jar, b).as_deref(), Some("four=1; five=1"));
    assert_eq!(jar.len(), 3);
    jar.clear();
    assert!(jar.is_empty());
}

#[test]
fn the_defaults_are_rfc_6265_s_minimums() {
    let jar = Jar::new(clock());
    assert_eq!((jar.per_key.get(), jar.total.get()), (50, 3000));
    for at in 0..51 {
        jar.set("https://a.example/", &cookie(&format!("c{at}=1")))
            .unwrap();
    }
    assert_eq!(jar.len(), 50);
}

#[test]
fn nothing_it_says_shows_a_name_or_a_value() {
    let jar = Jar::new(clock()).public_suffixes(["co.uk"]);
    jar.set("https://a.example/", &cookie("session-of-alice=s3cr3t"))
        .unwrap();
    let shown = format!("{jar:?}");
    assert!(
        !shown.contains("alice") && !shown.contains("s3cr3t"),
        "{shown}"
    );
    assert!(shown.contains("held: 1"), "{shown}");
    for kind in [
        JarKind::Url,
        JarKind::Character,
        JarKind::TooLong,
        JarKind::Domain,
        JarKind::PublicSuffix,
        JarKind::Secure,
        JarKind::Overwrite,
        JarKind::SameSite,
        JarKind::Prefix,
    ] {
        let error = JarError(kind);
        assert_eq!(error.reason(), kind);
        assert_eq!(error.kind(), kind.name());
        assert_ne!(error.to_string(), "");
    }
    assert_eq!(
        (Scope::Origin.name(), Scope::Host.name()),
        ("origin", "host")
    );
    assert_eq!(Scope::default(), Scope::Origin);
}

#[test]
fn a_cookie_let_go_is_the_one_of_its_name_domain_and_path_whatever_its_value() {
    let jar = Jar::new(clock()).scope(Scope::Host);
    jar.set(LOGIN, &cookie("SID=one")).unwrap();
    jar.set(LOGIN, &cookie("SID=two; Path=/")).unwrap();
    jar.set(LOGIN, &cookie("lang=nl")).unwrap();
    jar.let_go(LOGIN, &cookie("SID=renewed"));
    assert_eq!(sent(&jar, LOGIN).as_deref(), Some("lang=nl; SID=two"));
    // Where the jar would refuse the cookie, it holds none of it to let go.
    jar.let_go("ftp://127.0.0.1/", &cookie("SID=two; Path=/"));
    jar.let_go(LOGIN, &cookie("SID=two; Path=/; Domain=other.example"));
    assert_eq!(jar.len(), 2);
}

#[test]
fn a_plain_cookie_beside_a_secure_one_of_its_name_is_let_go_all_the_same() {
    let jar = Jar::new(clock()).scope(Scope::Host);
    jar.set("http://api.example/api/login", &cookie("SID=plain"))
        .unwrap();
    jar.set("https://api.example/", &cookie("SID=secure; Secure"))
        .unwrap();
    // Taking it away as a server would is refused here, as RFC 6265bis has
    // plain `http` leave a cookie beside a secure one alone.
    let expired = cookie("SID=plain; Max-Age=0");
    assert_eq!(
        jar.set("http://api.example/api/login", &expired)
            .err()
            .map(|error| error.kind()),
        Some("overwrite")
    );
    jar.let_go("http://api.example/api/login", &cookie("SID=plain"));
    assert_eq!(sent(&jar, "http://api.example/api/x"), None);
    assert_eq!(jar.len(), 1);
}

#[test]
fn rules_are_read_as_the_list_writes_them_and_added_to_those_held() {
    let jar = Jar::new(clock())
        .scope(Scope::Host)
        .public_suffixes(["// the list's own comment", "*.ck", "!www.ck"])
        .public_suffixes(["\u{516c}\u{53f8}.cn"]);
    assert_eq!(
        refused(&jar, "https://evil.co.ck/", "a=1; Domain=co.ck"),
        Some("public_suffix")
    );
    assert_eq!(
        refused(&jar, "https://a.www.ck/", "a=1; Domain=www.ck"),
        None
    );
    assert_eq!(
        refused(
            &jar,
            "https://a.xn--55qx5d.cn/",
            "a=1; Domain=xn--55qx5d.cn"
        ),
        Some("public_suffix")
    );
    assert!(format!("{jar:?}").contains("suffixes: 3"), "{jar:?}");
}

#[cfg(feature = "psl")]
#[test]
fn the_list_the_crate_carries_refuses_its_suffixes_and_each_of_its_rules_is_read() {
    let lines: Vec<&str> = public_suffix_list().collect();
    assert!(lines.first().is_some_and(|line| line.starts_with("//")));
    assert!(
        !lines
            .iter()
            .any(|line| line.starts_with("public-suffix-list "))
    );
    let rules = lines
        .iter()
        .filter(|line| !line.is_empty() && !line.starts_with("//"))
        .count();
    let jar = Jar::new(clock()).scope(Scope::Host).public_suffix_list();
    assert!(
        format!("{jar:?}").contains(&format!("suffixes: {rules}")),
        "{jar:?}"
    );
    assert_eq!(
        refused(&jar, "https://evil.co.uk/", "a=1; Domain=co.uk"),
        Some("public_suffix")
    );
    assert_eq!(
        refused(&jar, "https://evil.co.ck/", "a=1; Domain=co.ck"),
        Some("public_suffix")
    );
    assert_eq!(
        refused(&jar, "https://a.www.ck/", "a=1; Domain=www.ck"),
        None
    );
    assert_eq!(
        refused(
            &jar,
            "https://a.xn--55qx5d.cn/",
            "a=1; Domain=xn--55qx5d.cn"
        ),
        Some("public_suffix")
    );
}
