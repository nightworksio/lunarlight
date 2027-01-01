//! The `local/` cases: a request held to where a local API listens, as the
//! head of `vectors.rs` describes them.

use lunarlight_http::local::{Listening, stays_here};
use lunarlight_http::{Headers, HostName};
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::runner::Input;

/// Where the API of a case listens.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Place {
    pub(crate) port: u16,
    pub(crate) encrypted: bool,
    pub(crate) beyond: bool,
    #[serde(default)]
    pub(crate) strictly: bool,
    pub(crate) names: Vec<String>,
}

/// The answer to a vector below `local/`.
pub(crate) fn answer(case: &str, input: &Input) -> Json {
    if case.starts_with("local/url/") {
        let url = input.url.as_ref().expect("the vector names a URL");
        return json!({ "ok": stays_here(url) });
    }
    let place = input
        .listening
        .as_ref()
        .expect("the vector names where it listens");
    let mut listening = Listening::here(place.port);
    if place.encrypted {
        listening = listening.encrypted();
    }
    if place.beyond {
        listening = listening.beyond();
    }
    if place.strictly {
        listening = listening.strictly();
    }
    for name in &place.names {
        listening = listening.named(HostName::new(name).expect("a name it answers to is one"));
    }
    let headers = Headers::received(input.headers.clone().expect("the vector names headers"));
    let answer = if case.starts_with("local/host/") {
        listening.admits_host(&headers)
    } else if case.starts_with("local/origin/") {
        listening.admits_origin(&headers)
    } else {
        listening.admits(&headers)
    };
    match answer {
        Ok(()) => json!({ "ok": true }),
        Err(refused) => json!({ "error": refused.kind() }),
    }
}
