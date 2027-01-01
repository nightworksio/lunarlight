//! What is asked of a package registry: a package's versions and the
//! packages of a namespace.

use jiff::Timestamp;
use lunarlight_http::Http;
use lunarlight_problem::{Code, Problem};
use lunarlight_registry::{
    Answered, Api, Elsewhere, Error, Kind, Limits, Listed, MOST_PAGE, Registry, Release, Releases,
    run,
};
use lunarlight_said::Sentence;
use lunarlight_secret::{Secret, withheld::Quoted};
use serde_json::{Value, json};

use super::call::{
    AGENT, API, Call, INSIDE, MOST, MOST_ENTRIES, OfPackage, PAGE, PRE_RELEASES, USER,
};
use super::explain::{
    ASK_LIMITED, ASK_REFUSED, ASK_TOO_LONG, ASK_UNREADABLE, answered, missing, refused, unanswered,
    unasked, usage, waiting,
};

use crate::messages;

/// The pages of versions read where the caller says no other: a thousand
/// versions, which few packages have.
const PAGES: usize = 10;

/// What `call` is answered by its registry.
///
/// # Errors
///
/// Where the registry or the name is not written as one, the package is not
/// there, or the registry does not answer it.
pub(super) async fn answer<H: Http>(
    call: &Call,
    asked: OfPackage,
    secret: Option<&Secret<String>>,
    http: &H,
) -> Result<Value, Problem> {
    let registry = Registry::named(call.word(0))
        .ok_or_else(|| usage(&messages::explained_usage_registry()))?;
    let api = api(call, registry, secret)?;
    match asked {
        OfPackage::Versions => {
            let package = api.package(call.word(1)).map_err(|error| unasked(&error))?;
            // Back to the first moment there is: every page is read, up to
            // the most the limits take.
            let reading = package.versions().since(Timestamp::MIN);
            let found = run(reading, http).await.map_err(|error| told(&error))?;
            let releases = present(found, &messages::explained_missing_package())?;
            Ok(versions(call, package.name(), registry, &releases))
        }
        OfPackage::Packages => {
            let reading = api
                .namespace(call.word(1))
                .map_err(|error| unasked(&error))?;
            let found = run(reading, http).await.map_err(|error| told(&error))?;
            let packages = present(found, &messages::explained_missing_namespace())?;
            Ok(json!({
                "registry": registry.name(),
                "whole": packages.whole(),
                "elsewhere": origin(packages.elsewhere()),
                "counted": packages.counted(),
                "packages": packages.packages().iter().map(listed).collect::<Vec<_>>(),
            }))
        }
    }
}

/// `registry`'s API, its public one or the one `--api` names, with the
/// credential and the bounds of `call`.
fn api(call: &Call, registry: Registry, secret: Option<&Secret<String>>) -> Result<Api, Problem> {
    let api = match call.one(API) {
        None => Ok(Api::public(registry)),
        Some(base) if call.has(INSIDE) => Api::at_allowing_http(registry, base),
        Some(base) => Api::at(registry, base),
    };
    let mut api = api.map_err(|error| unasked(&error))?;
    if let Some(secret) = secret {
        let held = match call.one(USER) {
            Some(user) => api.account(user, secret.clone()),
            None => api.token(secret.clone()),
        };
        api = held.map_err(|error| unasked(&error))?;
    }
    if let Some(agent) = call.one(AGENT) {
        api = api.identified(agent);
    }
    let page = call.count(PAGE, MOST_PAGE)?;
    if page.is_some() && !registry.pages() {
        return Err(usage(format!(
            "`{PAGE}` says nothing to a registry that answers a listing whole."
        )));
    }
    Ok(api.limits(limits(registry, call.count(MOST, MOST_ENTRIES)?, page)))
}

/// The bounds `most` entries are read within, `page` of them at a time. A
/// registry that pages is read as many pages back as hold them; one that
/// answers every version at once is refused where they are more.
fn limits(registry: Registry, most: Option<usize>, page: Option<usize>) -> Limits {
    let limits = Limits::new();
    let size = page.unwrap_or(MOST_PAGE);
    match most {
        None => limits
            .page(size)
            .pages(PAGES.saturating_mul(MOST_PAGE).div_ceil(size)),
        Some(most) if registry.pages() => limits
            .listed(most)
            .page(size.min(most))
            .pages(most.div_ceil(size)),
        Some(most) => limits.listed(most).versions(most),
    }
}

/// What was found, where it was.
fn present<T>(found: Answered<T>, what: &Sentence<'_>) -> Result<T, Problem> {
    found.found().ok_or_else(|| missing(what))
}

fn versions(call: &Call, name: &str, registry: Registry, releases: &Releases) -> Value {
    let version = |release: &Release| release.version().to_owned();
    json!({
        "registry": registry.name(),
        "package": name,
        "scheme": registry.scheme().name(),
        "whole": releases.whole(),
        "elsewhere": origin(releases.elsewhere()),
        "newest": releases.newest().map(version),
        "highest": releases.highest(call.has(PRE_RELEASES)).map(version),
        "versions": releases.releases(),
    })
}

fn listed(package: &Listed) -> Value {
    json!({ "name": package.name(), "private": package.private() })
}

/// Where the rest of a listing is, where it leads off the API.
fn origin(elsewhere: Option<&Elsewhere>) -> Option<&str> {
    elsewhere.and_then(Elsewhere::origin).map(Quoted::as_str)
}

/// `error`, of what the registry answered.
fn told(error: &Error) -> Problem {
    let code: Code = match error.reason() {
        Kind::Unauthorized | Kind::Forbidden | Kind::NoToken => ASK_REFUSED,
        Kind::RateLimited => ASK_LIMITED,
        Kind::TooLong | Kind::TooMany => ASK_TOO_LONG,
        Kind::Answered => answered(error.status()),
        Kind::Unanswered(kind) => unanswered(kind),
        _ => ASK_UNREADABLE,
    };
    let problem = refused(error, code, error.status());
    waiting(problem, error.retry_after())
}
