//! The `cookie/` cases: a cookie read and written, a `Cookie` header, and
//! a jar, as the head of `vectors.rs` describes them.

use lunarlight_http::{CookieError, Jar, SameSite, Scope, SetCookie, cookie_header, cookies};
use lunarlight_secret::Secret;
use lunarlight_testkit::StoppedClock;
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::runner::Input;

/// What a jar is asked to do at one moment.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct JarStep {
    pub(crate) at: i64,
    pub(crate) url: String,
    pub(crate) set: Option<Vec<String>>,
}

/// The answer to a vector below `cookie/set/`: the cookie it reads as.
pub(crate) fn set(input: &Input) -> Json {
    let text = input.text.as_deref().expect("the vector names a text");
    let read = SetCookie::parse(text).map(|cookie| {
        json!({
            "name": cookie.name(),
            "value": cookie.value().expose(),
            "expires": cookie.expires_at().map(jiff::Timestamp::as_second),
            "max_age": cookie.max_age_seconds(),
            "domain": cookie.domain_named(),
            "path": cookie.path_named(),
            "secure": cookie.is_secure(),
            "http_only": cookie.is_http_only(),
            "same_site": cookie.same_site_named().map(SameSite::written),
        })
    });
    json!({ "ok": read })
}

/// The answer to a vector of `case` below `cookie/header/`, `cookie/pairs/`
/// or `cookie/write/`.
pub(crate) fn answer(case: &str, input: &Input) -> Json {
    if case.starts_with("cookie/header/") {
        let text = input.text.as_deref().expect("the vector names a text");
        let pairs = cookies(text);
        let pairs = pairs
            .iter()
            .map(|(name, value)| json!([name, value.expose()]));
        return json!({ "ok": pairs.collect::<Vec<_>>() });
    }
    let written = if case.starts_with("cookie/pairs/") {
        let pairs = input.pairs.as_ref().expect("the vector names pairs");
        let held: Vec<(&str, Secret<String>)> = pairs
            .iter()
            .map(|(name, value)| (name.as_str(), Secret::new(value.clone())))
            .collect();
        cookie_header(held.iter().map(|(name, value)| (*name, value)))
            .map(|header| header.expose().to_string())
    } else {
        assert!(
            case.starts_with("cookie/write/"),
            "{case} is no kind of case this runner knows"
        );
        written_cookie(input).map(|cookie| cookie.header().expose().to_string())
    };
    match written {
        Ok(text) => json!({ "ok": text }),
        Err(refused) => json!({ "error": refused.kind() }),
    }
}

/// `jar` refusing what the Public Suffix List the `psl` feature carries
/// makes a public suffix.
#[cfg(feature = "psl")]
fn carried(jar: Jar<StoppedClock>) -> Jar<StoppedClock> {
    jar.public_suffix_list()
}

/// Without the `psl` feature there is no list to answer a case that asks
/// for it with.
#[cfg(not(feature = "psl"))]
fn carried(_: Jar<StoppedClock>) -> Jar<StoppedClock> {
    panic!("a case asks for the Public Suffix List, which the `psl` feature carries");
}

/// The answer to a case of `cookie/jar/`: what each step came to.
pub(crate) fn jar(input: &Input) -> Json {
    let clock = StoppedClock::default();
    let scope = match input.scope.as_deref() {
        None | Some("origin") => Scope::Origin,
        Some("host") => Scope::Host,
        Some(other) => panic!("no such scope: {other}"),
    };
    let mut jar = Jar::new(clock.clone()).scope(scope);
    if input.per_key.is_some() || input.total.is_some() {
        jar = jar.limits(
            input.per_key.unwrap_or(lunarlight_http::jar::PER_KEY),
            input.total.unwrap_or(lunarlight_http::jar::TOTAL),
        );
    }
    if input.public_suffix_list == Some(true) {
        jar = carried(jar);
    }
    if let Some(suffixes) = &input.public_suffixes {
        jar = jar.public_suffixes(suffixes);
    }
    let steps = input.steps.as_deref().expect("the vector names steps");
    let answers = steps.iter().map(|step| {
        clock.set(jiff::Timestamp::from_second(step.at).expect("a moment"));
        match &step.set {
            Some(texts) => {
                let kept = texts.iter().map(|text| {
                    let cookie = SetCookie::parse(text).expect("each reads as a cookie");
                    jar.set(&step.url, &cookie)
                        .map_or_else(|refused| refused.kind(), |()| "kept")
                });
                json!(kept.collect::<Vec<_>>())
            }
            None => json!(
                jar.header(&step.url)
                    .map(|header| header.expose().to_string())
            ),
        }
    });
    json!({ "ok": answers.collect::<Vec<_>>() })
}

/// The cookie a case of `cookie/write/` names.
fn written_cookie(input: &Input) -> Result<SetCookie, CookieError> {
    let name = input.name.as_deref().expect("the vector names a name");
    let value = input.value.clone().expect("the vector names a value");
    let mut cookie = SetCookie::new(name, Secret::new(value))?;
    if let Some(at) = input.expires {
        cookie = cookie.expires(jiff::Timestamp::from_second(at).expect("a moment"));
    }
    if let Some(seconds) = input.max_age {
        cookie = cookie.max_age(seconds);
    }
    if let Some(domain) = &input.domain {
        cookie = cookie.domain(domain)?;
    }
    if let Some(path) = &input.path {
        cookie = cookie.path(path)?;
    }
    if input.secure == Some(true) {
        cookie = cookie.secure();
    }
    if input.http_only == Some(true) {
        cookie = cookie.http_only();
    }
    Ok(match input.same_site.as_deref() {
        Some("Strict") => cookie.same_site(SameSite::Strict),
        Some("Lax") => cookie.same_site(SameSite::Lax),
        Some("None") => cookie.same_site(SameSite::None),
        Some(other) => panic!("no such SameSite: {other}"),
        None => cookie,
    })
}
