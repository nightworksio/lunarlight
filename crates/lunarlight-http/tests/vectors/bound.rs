//! The `bound/` cases: a request that carries secrets bound to hosts, held
//! to them at its own URL and at the URL a redirect leads to, as the head
//! of `vectors.rs` describes them.

use lunarlight_http::withheld::shown_each;
use lunarlight_http::{Authorization, Credential, Headers, Method, Request};
use lunarlight_secret::{Bound, Secret, SecretText};
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::runner::Input;

/// A secret a case's request carries: its name, the hosts it is bound to,
/// whether the binding takes plain `http`, and where the request holds it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Held {
    name: Option<String>,
    hosts: Option<Vec<String>>,
    plain: bool,
    #[serde(rename = "in")]
    place: String,
}

impl Held {
    /// The secret, of the case's `value`.
    fn secret(&self, value: &str) -> Secret<String> {
        let secret: Secret<String> = Secret::named_if(self.name.as_deref(), value);
        let Some(hosts) = &self.hosts else {
            return secret;
        };
        let bound = Bound::new(hosts).expect("the vector's hosts are hosts");
        secret.bound_to(if self.plain {
            bound.over_plain()
        } else {
            bound
        })
    }
}

/// The request of a case: its URL with each secret held `in` its `query`
/// after it, then each secret in a header in the order given, and a body
/// sealed from the secrets held in it.
fn request(input: &Input) -> Request {
    let url = input.url.as_deref().expect("the vector names a URL");
    let value = input.value.as_deref().expect("the vector names a value");
    let carried = input.carried.as_deref().expect("the vector names secrets");
    let held = |place: &'static str| carried.iter().filter(move |held| held.place == place);
    let url = held("query")
        .enumerate()
        .fold(SecretText::plain(url), |url, (before, held)| {
            url.and(if before == 0 { "?key=" } else { "&key=" })
                .and_secret(held.secret(value))
        });
    let mut request = Request::new(Method::Get, url);
    for held in carried {
        let secret = held.secret(value);
        request = match held.place.as_str() {
            "bearer" => request.bearer(&Credential::new(secret).expect("a credential")),
            "header" => request.header("X-Api-Key", SecretText::secret(secret)),
            "basic" => {
                let written = Authorization::basic_header("user", &secret);
                request.header("Authorization", written.expect("basic credentials"))
            }
            "query" | "body" => request,
            other => panic!("{other} is no place a vector's secret is held in"),
        };
    }
    let body = held("body").fold(None, |body: Option<SecretText>, held| {
        let body = body.map_or_else(|| SecretText::plain("key="), |body| body.and("&key="));
        Some(body.and_secret(held.secret(value)))
    });
    match body {
        Some(body) => request.sealed_from(&body),
        None => request,
    }
}

/// The answer to the vector `case` below `bound/`, by the directory it is
/// in: `request/` holds the request to its own URL, and `redirect/` to the
/// URL its `to` names. A case of any other directory is refused, so none is
/// passed over, as is a `to` that a case of `request/` would not read.
pub(crate) fn answer(case: &str, input: &Input) -> Json {
    let value = input.value.as_deref().expect("the vector names a value");
    let request = request(input);
    let refused = match (case.split('/').nth(1), input.to.as_deref()) {
        (Some("request"), None) => request.misdirected(),
        (Some("redirect"), Some(to)) => request.misdirected_to(&SecretText::plain(to)),
        _ => panic!("{case}: no such kind of case, or a `to` where none is read"),
    };
    let unsendable = request.unsendable();
    let shown = [
        format!("{request} {request:?} {request:#?} {}", request.with_body()),
        format!("{refused:?} {unsendable:?} {unsendable:#?}"),
        refused
            .as_ref()
            .map(ToString::to_string)
            .unwrap_or_default(),
        unsendable
            .as_ref()
            .map(ToString::to_string)
            .unwrap_or_default(),
    ];
    let printed = shown.iter().any(|shown| shown.contains(value));
    let refused = refused.map(|refused| {
        json!({
            "kind": refused.kind(),
            "secret": refused.secret(),
            "host": refused.host(),
        })
    });
    json!({ "ok": {
        "refused": refused,
        "unsendable": unsendable.map(|refused| refused.kind()),
        "printed": printed,
    } })
}

/// The answer to a vector of a header as it is shown, or nothing where `case`
/// is of a credential by itself: `credential/header/` has the header's
/// `value`, `credential/lines/` the `lines` it is given in, which are one list,
/// and `credential/drawn/` the `texts` `tests/drawn.rs` puts together from a
/// fixed seed, each a value on its own. Each of the `texts` of
/// `credential/names/` is a header's name, and the answer whether its value is
/// withheld.
pub(crate) fn header(case: &str, input: &Input) -> Option<Json> {
    match case.split('/').nth(1)? {
        "header" => Some(shown(input)),
        "lines" => Some(lines(input)),
        "drawn" => Some(drawn(input)),
        "names" => Some(names(input)),
        _ => None,
    }
}

/// The answer to a vector of `credential/drawn/`: each of the `texts` as the
/// header `name` is shown with it.
fn drawn(input: &Input) -> Json {
    let name = input.name.as_deref().expect("the vector names a header");
    let texts = input.texts.as_deref().expect("the vector has texts");
    let shown: Vec<String> = texts
        .iter()
        .map(|text| lunarlight_http::withheld::shown(name, &SecretText::plain(text)))
        .collect();
    json!({ "ok": shown })
}

/// The answer to a vector of `credential/names/`: of each of the `texts`,
/// whether the header it names is withheld.
fn names(input: &Input) -> Json {
    let names = input.texts.as_deref().expect("the vector has texts");
    let withheld: Vec<bool> = names
        .iter()
        .map(|name| lunarlight_http::withheld::withholds(name))
        .collect();
    json!({ "ok": withheld })
}

/// The answer to a vector of `credential/lines/`: each of the `lines` of the
/// header `name`, as it is shown beside the others.
fn lines(input: &Input) -> Json {
    let name = input.name.as_deref().expect("the vector names a header");
    let lines = input.lines.as_deref().expect("the vector has lines");
    let headers: Vec<(String, SecretText)> = lines
        .iter()
        .map(|line| (name.to_owned(), SecretText::plain(line)))
        .collect();
    let shown: Vec<String> = shown_each(&headers).map(|(_, line)| line).collect();
    json!({ "ok": shown })
}

/// The answer to a vector of `credential/header/`: the header `name` as it
/// is shown with the plain `value` and, after it, the secret `credential`,
/// `named` so, where the case has one.
fn shown(input: &Input) -> Json {
    let name = input.name.as_deref().expect("the vector names a header");
    let plain = input.value.as_deref().expect("the vector names a value");
    let mut value = SecretText::plain(plain);
    if let Some(credential) = &input.credential {
        let secret: Secret<String> = Secret::named_if(input.named.as_deref(), credential.clone());
        value = value.and_secret(secret);
    }
    let mut headers = Headers::new();
    headers.add(name, value);
    let line = headers.to_string();
    json!({ "ok": line.strip_prefix(&format!("{name}: ")) })
}
