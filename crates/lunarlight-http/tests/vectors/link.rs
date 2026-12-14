//! The `link/` and `next/` cases: a response's `Link` fields read each
//! way there is, and the next page a paged answer links to, as the head of
//! `vectors.rs` describes them.

use lunarlight_http::{Headers, Link, NextPage, NextPageError, Response, Untaken, WrittenLink};
use lunarlight_secret::SecretText;
use serde_json::{Value as Json, json};

use crate::runner::Input;

/// The answer to a vector below `link/`.
pub(crate) fn answer(input: &Input) -> Json {
    let headers = input.headers.clone().expect("the vector names headers");
    let response = Response::new(200, Headers::received(headers), "");
    let shown = |links: Vec<Link>| links.iter().map(link_of).collect::<Vec<_>>();
    let read = match input.reading.as_deref() {
        None => response.links().map(shown),
        Some("lenient") => response.links_lenient().map(shown),
        Some("as_written") => response
            .links_as_written()
            .map(|links| links.iter().map(written_of).collect()),
        Some(other) => panic!("{other} is no reading of a link"),
    };
    match read {
        Ok(links) => json!({ "ok": links }),
        Err(refused) => json!({ "error": refused.kind() }),
    }
}

/// The answer to a vector below `next/`.
pub(crate) fn next_page(input: &Input) -> Json {
    let headers = input.headers.clone().expect("the vector names headers");
    let page = input.page.as_deref().expect("the vector names a page");
    let response = Response::new(200, Headers::received(headers), "");
    if input.reading.as_deref() == Some("as_written") {
        return match response.next_page_as_written(page) {
            Ok(Some(NextPage::Untaken { link, why })) => json!({ "ok": {
                "untaken": why.kind(),
                "target": link.target_unchecked().expose().as_str(),
                "origin": if let Untaken::Elsewhere(origin) = &why { origin.clone() } else { None },
            } }),
            Ok(Some(NextPage::At(url))) => json!({ "ok": url.expose().as_str() }),
            Ok(None) => json!({ "ok": null }),
            Err(refused) => json!({ "error": refused.kind() }),
        };
    }
    match response.next_page(page) {
        Ok(next) => json!({ "ok": next.map(|url| url.expose().to_string()) }),
        Err(NextPageError::Elsewhere(Some(origin))) => {
            json!({ "error": "elsewhere", "origin": origin })
        }
        Err(refused) => json!({ "error": refused.kind() }),
    }
}

/// A link, as a vector holds it.
fn link_of(link: &Link) -> Json {
    shown_link(link.target(), link.relations(), link.parameters())
}

/// A link read as it is written, as a vector holds it.
fn written_of(link: &WrittenLink) -> Json {
    shown_link(link.target_unchecked(), link.relations(), link.parameters())
}

/// A link's target, relations and parameters, as a vector holds them.
fn shown_link<'l>(
    target: &SecretText,
    relations: impl Iterator<Item = &'l str>,
    parameters: impl Iterator<Item = &'l (String, SecretText)>,
) -> Json {
    let parameters = parameters.map(|(name, value)| json!([name, value.expose().as_str()]));
    json!({
        "target": target.expose().as_str(),
        "relations": relations.collect::<Vec<_>>(),
        "parameters": parameters.collect::<Vec<_>>(),
    })
}
