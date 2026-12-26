//! `lunarlight_registry`'s flows read any answer without stopping the
//! process.
//!
//! The first byte picks the registry and the call: a package's versions,
//! read back to a moment or not, its development versions, or a
//! namespace's packages; and what the caller chooses, whether pages are
//! asked for by number, tags by name, and a vendor of a repository's root or
//! of packagist.org. The second picks the status from a few a registry
//! answers with, and the third the `Content-Type`, which a Python index's
//! page is read by. What follows is the body, handed to every request the
//! flow asks for, so that a listing that pages is followed to its bound.
//!
//! A request goes below the API it was asked of, or to packagist.org's
//! listing; what a flow finds is within the most versions and packages it
//! reads, and is never whole where a next page elsewhere ended it; and an
//! error has a kind, and a name only where a listing gave it.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_http::{Headers, Request, Response};
use lunarlight_registry::{
    Answered, Api, Error, Flow, Kind, Limits, PACKAGIST_LISTING_API, Registry, Step, TagOrder,
    VendorListing,
};

/// The statuses the second byte picks from.
const STATUSES: [u16; 9] = [200, 200, 200, 304, 401, 403, 404, 429, 500];

/// The media types the third byte picks from.
const MEDIA: [&str; 5] = [
    "application/json",
    "application/vnd.pypi.simple.v1+json",
    "text/html",
    "application/vnd.pypi.simple.v1+html",
    "",
];

/// The most versions or packages read here, and the pages read back,
/// small so that an answer reaches them.
const MOST: usize = 5;

/// The most answers one flow is handed.
const MOST_ANSWERS: usize = 8;

/// The package each registry is asked about, and its namespace.
fn named(registry: Registry) -> (&'static str, &'static str) {
    match registry {
        Registry::Npm => ("@acme/app", "@acme"),
        Registry::CratesIo => ("app", "user:acme"),
        Registry::Packagist => ("acme/app", "acme"),
        Registry::PyPi => ("acme-app", "acme"),
        _ => ("acme/app", "acme"),
    }
}

/// What an error says: its kind, which is its reason's own name in
/// `snake_case`, and what it shows, which names the status the registry
/// answered where that is part of the reason.
fn said(error: &Error) {
    let kind = error.reason().name();
    assert_eq!(error.kind(), kind);
    assert!(
        !kind.is_empty()
            && kind
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte == b'_')
    );
    assert!(error.named().is_none() || error.reason() == Kind::Outside);
    let shown = error.to_string();
    if let Some(status) = error.status() {
        assert!(shown.contains(&format!("({status})")), "{shown}");
    }
    let _ = format!("{error:?}");
}

/// Whether `request` goes where the flow may send it.
fn below(request: &Request, base: &str) {
    let url = request.url.expose();
    assert!(
        url.starts_with(&format!("{base}/"))
            || url.starts_with(&format!("{PACKAGIST_LISTING_API}/")),
        "{}",
        url.as_str()
    );
}

/// What `flow` makes of `response`, handed to each request it asks for.
fn answered<F: Flow<Error = Error>>(
    mut flow: F,
    response: &Response,
    base: &str,
) -> Option<F::Output> {
    below(&flow.start(), base);
    for _ in 0..MOST_ANSWERS {
        match flow.answer(response.clone()) {
            Err(error) => {
                said(&error);
                return None;
            }
            Ok(Step::Send(next)) => below(&next, base),
            Ok(Step::Done(found)) => return Some(found),
        }
    }
    None
}

fuzz_target!(|data: &[u8]| {
    let [first, second, third, body @ ..] = data else {
        return;
    };
    let registry = Registry::ALL[usize::from(*first) % Registry::ALL.len()];
    let api = Api::public(registry).identified("fuzz").limits(
        Limits::new()
            .versions(MOST)
            .listed(MOST)
            .pages(MOST)
            .page(2),
    );
    let base = api.base().to_owned();
    let chosen = first / 20;
    let api = if chosen & 1 == 0 {
        api
    } else {
        api.pages_by_number()
    };
    let api = if chosen & 2 == 0 {
        api
    } else {
        api.vendors_listed_at(&base, VendorListing::Repository)
            .expect("the API's own base")
    };
    let order = if chosen & 4 == 0 {
        TagOrder::LastUpdated
    } else {
        TagOrder::Name
    };
    let mut headers = Headers::new();
    let media = MEDIA[usize::from(*third) % MEDIA.len()];
    if !media.is_empty() {
        headers.add("Content-Type", media.into());
    }
    let status = STATUSES[usize::from(*second) % STATUSES.len()];
    let response = Response::new(status, headers, body);
    let (name, namespace) = named(registry);
    let package = api.package(name).expect("each registry's own name");
    match (first / 5) % 4 {
        0 => {
            if let Some(Answered::Found(found)) =
                answered(package.versions().tags_by(order), &response, &base)
            {
                assert!(found.releases().len() <= MOST);
                let _ = (found.newest(), found.highest(true), found.highest(false));
            }
        }
        1 => {
            let since = "2026-01-01T00:00:00Z".parse().expect("a moment");
            if let Some(Answered::Found(found)) = answered(
                package.versions().tags_by(order).since(since),
                &response,
                &base,
            ) {
                assert!(found.releases().len() <= MOST);
                assert!(found.elsewhere().is_none() || !found.whole());
                let by_name = registry == Registry::DockerHub && order == TagOrder::Name;
                assert!(!(by_name && found.reached()));
            }
        }
        2 => {
            if let Ok(flow) = package.dev_versions() {
                let _ = answered(flow, &response, &base);
            }
        }
        _ => {
            if let Ok(flow) = api.namespace(namespace) {
                if let Some(Answered::Found(found)) = answered(flow.unscoped(), &response, &base) {
                    assert!(found.packages().len() <= MOST);
                    assert!(found.elsewhere().is_none() || !found.whole());
                }
            }
        }
    }
});
