//! `lunarlight_url::Url::parse` and `Url::join` read any text without
//! stopping the process, and what they read is written one way.
//!
//! The first line is read on its own, and the second against it, as a link
//! is read against its page. A URL read is held as the text the URL
//! Standard's serializer writes, so that text reads again as the same URL
//! and is written again as the same text. Each part is a run of that text:
//! the scheme in lower case at its start, the path and the whole where
//! their places say, a port only where it is not the scheme's own, and a
//! host written as the URL writes it. A login is shown by nothing but the
//! methods named `expose`: where the URL has one, what it prints says
//! `[REDACTED]` and no run of its parts holds a byte of it. What it prints is
//! its text as every URL is shown, without its query.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_secret::withheld::without_credentials;
use lunarlight_url::{Position, SPECIAL_SCHEMES, Url, default_port};

/// Every place in a URL's text, in the order they stand in it.
const PLACES: [Position; 16] = [
    Position::BeforeScheme,
    Position::AfterScheme,
    Position::BeforeUsername,
    Position::AfterUsername,
    Position::BeforePassword,
    Position::AfterPassword,
    Position::BeforeHost,
    Position::AfterHost,
    Position::BeforePort,
    Position::AfterPort,
    Position::BeforePath,
    Position::AfterPath,
    Position::BeforeQuery,
    Position::AfterQuery,
    Position::BeforeFragment,
    Position::AfterFragment,
];

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let (first, second) = text.split_once('\n').unwrap_or((text, ""));
    let base = match Url::parse(first) {
        Ok(base) => base,
        Err(refused) => {
            let _ = refused.to_string();
            assert!(!refused.kind().is_empty());
            return;
        }
    };
    read(&base);
    match base.join(second) {
        Ok(joined) => read(&joined),
        Err(refused) => assert!(!refused.kind().is_empty()),
    }
});

/// Every promise a URL that was read keeps.
fn read(url: &Url) {
    let href = url.expose_href();
    let again = Url::parse(href).expect("what a URL is written as reads again");
    assert_eq!(again.expose_href(), href, "a URL is written two ways");
    assert_eq!(&again, url);
    assert_eq!(href.parse::<Url>().as_ref(), Ok(url));

    let scheme = url.scheme();
    assert_eq!(scheme, scheme.to_ascii_lowercase());
    assert!(
        href.strip_prefix(scheme)
            .is_some_and(|rest| rest.starts_with(':'))
    );
    let special = SPECIAL_SCHEMES.iter().any(|(named, _)| *named == scheme);
    assert_eq!(url.is_special(), special);

    let known = default_port(scheme);
    assert!(url.port().is_none() || url.port() != known);
    assert_eq!(url.port_or_known_default(), url.port().or(known));
    assert_eq!(
        url.host().map(|host| host.to_string()).as_deref(),
        url.host_str()
    );
    assert_eq!(url.path_segments().is_none(), url.has_opaque_path());
    if let Some(fragment) = url.fragment() {
        assert!(href.ends_with(fragment));
    }
    assert_eq!(url.origin().to_string(), again.origin().to_string());
    assert_eq!(
        url.origin().same_origin(&again.origin()),
        url.origin().is_tuple()
    );

    assert_eq!(url.expose_slice(..), Some(href));
    assert_eq!(url.slice(..Position::AfterScheme), Some(scheme));
    assert_eq!(
        url.expose_slice(Position::BeforePath..Position::AfterPath),
        Some(url.path())
    );
    let login = url.userinfo();
    for (at, from) in PLACES.iter().enumerate() {
        for to in PLACES.iter().skip(at) {
            let whole = url.expose_slice(*from..*to);
            let shown = url.slice(*from..*to);
            if let Some(whole) = whole {
                assert!(href.contains(whole));
            }
            // A run is shown as it is, or not at all where it holds a byte
            // of the login.
            assert!(shown.is_none() || shown == whole);
            assert!(login.is_some() || shown == whole);
        }
    }

    let shown = url.to_string();
    assert_eq!(shown, without_credentials(href));
    let Some(login) = login else {
        return;
    };
    assert!(shown.contains("[REDACTED]"));
    assert!(format!("{url:?}").contains(&shown));
    assert_eq!(login.has_password(), login.expose_password().is_some());
    assert_eq!(login.to_string(), format!("{login:?}"));
    // What follows the login is shown, so a login spelled as a part of it
    // is told from nothing; any other long enough to be told is not shown.
    let after = url.expose_slice(Position::BeforeHost..).unwrap_or_default();
    for secret in [Some(login.expose_username()), login.expose_password()]
        .into_iter()
        .flatten()
    {
        let told = secret.len() >= 8
            && !after.contains(secret)
            && !scheme.contains(secret)
            && !"[REDACTED]".contains(secret);
        assert!(!told || !shown.contains(secret), "a login is shown");
    }
}
