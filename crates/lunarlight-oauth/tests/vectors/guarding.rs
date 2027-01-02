//! The cases of an API that takes access tokens, by the directory each is
//! in.
//!
//! - `access/…`: a JWT access token held to what an API accepts. `input` is
//!   `{ "issuers", "audiences", "algorithms", "at", "token" }`, the
//!   algorithms as JWS names them, and `leeway` in seconds where it is not
//!   the default, 60. The keys of each issuer are at its `/keys`. `answer`
//!   is what is answered there where the keys are asked for: `{ "status",
//!   "headers", "body" }` as in `token/`, or `null` where nothing is, and
//!   it is left out where nobody is to be asked. `expect` is `{ "ok": {
//!   "asked", "token" } }`: whether the issuer was asked, and the token as
//!   it is read, or in the place of `token` `failed`, the refusal's kind,
//!   and beside `unchecked` `why`, the kind of the error that says why.
//! - `access/form/…`: the same, where the first issuer writes its tokens in
//!   a `form` of its own: `{ "client" }`, the claim its client is in, and
//!   where they are not as RFC 9068 has them, `id`, `null` for none,
//!   `scopes` or `scopes_listed`, `roles`, the names that lead to them, and
//!   `issuer` and `never_for`, a list. `told_by` is a list of what tells an
//!   access token: `{ "claim" }`, `{ "claim", "text" }` or `{ "audience":
//!   true }`. `expect` is `{ "error" }` where the form is refused.
//! - `vendors/access/…`, run with the `vendors` feature: the same, in the
//!   form of `vendor`: `keycloak`, `auth0`, `okta`, for the first issuer, or
//!   `microsoft`, for the tenant `tenant` of the cloud `cloud`.
//! - A `token` is `{ "issuer", "audiences", "subject", "client_id", "id",
//!   "issued", "expires", "scopes", "roles", "groups", "entitlements" }`,
//!   each `null` or an empty list where it says none, and each time in
//!   seconds since 1970.
//! - `introspection/request/…`: `input` is `{ "endpoint", "client",
//!   "token" }`, `client` as in `request/`, and `allowing_http` where the
//!   endpoint may be plain `http`. `expect` is as in `request/`.
//! - `introspection/check/…`: opaque tokens asked after in order, at an
//!   endpoint of the runner's own. `input` is `{ "steps" }`, and `issuer`,
//!   `audiences`, `prefixes`, and `leeway`, `keep` and `keep_refused` in
//!   seconds, where they are set. A
//!   step is `{ "at", "token" }`, and `answer`, what the issuer answers, as
//!   in `access/`. `expect` is `{ "ok": [...] }`, for each step what
//!   `access/` expects.
//! - `resource/write/…`: `input` is `{ "resource" }`, and
//!   `authorization_servers`, `scopes`, `bearer_methods`, `name` and
//!   `allowing_http` where they are given. `expect` is `{ "ok": { "url",
//!   "document" } }`, where the API's metadata is and its bytes, as text.
//! - `resource/read/…`: `input` is `{ "resource", "status", "body" }`, and
//!   `allowing_http` where it is given. `expect` is `{ "ok": { "resource",
//!   "authorization_servers", "scopes", "bearer_methods", "name" } }`, the
//!   last two `null` where it says nothing of them.
//! - `challenge/…`: `input` may have `realm`, `scopes`, `resource`, whose
//!   metadata it names, and `fault`, by its code, or `refused`, the kind a
//!   token was refused for. `expect` is `{ "ok": { "status", "header" } }`.
//!
//! The tokens of `access/` and `vendors/access/` were signed by OpenSSL with the keys of RFC
//! 7515's appendices A.2 and A.3 and of RFC 8037's appendix A.1.

use std::time::Duration;

use lunarlight_crypto::Algorithm;
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_http::{Headers, Method, Response, UnansweredKind};
use lunarlight_oauth::{
    AccessToken, AccessTokenError, AccessTokens, BearerChallenge, BearerFault, Introspector,
    Metadata, ProtectedResource, ProviderKeys, TokenForm,
};
use lunarlight_testkit::{ScriptedHttp, StoppedClock, answered};
use serde_json::{Value, json};

use crate::runner::{allowing_http, client, names, opt, refused, response, sent, text, time};

/// Where the opaque tokens of `introspection/check/` are asked after.
const ENDPOINT: &str = "https://id.example/introspect";

/// The texts of the list `name` of `input`, and none where it has none.
fn listed<'v>(input: &'v Value, name: &str) -> Vec<&'v str> {
    input.get(name).map(names).unwrap_or_default()
}

/// The seconds `name` of `input` counts, where it has them.
fn lasting(input: &Value, name: &str) -> Option<Duration> {
    let seconds = input.get(name).and_then(Value::as_u64);
    seconds.map(Duration::from_secs)
}

/// A service that gives `step`'s answer once at `url`, or one that is asked
/// nothing where it has none.
fn service(step: &Value, method: Method, url: &str) -> ScriptedHttp {
    let http = ScriptedHttp::default().strays_answered();
    match step.get("answer") {
        None => http,
        Some(Value::Null) => http.failing(method, url, UnansweredKind::TimedOut),
        Some(answer) => http.answering(method, url, response(answer)),
    }
}

/// What came of a token, as a vector writes it.
fn told(http: &ScriptedHttp, checked: &Result<AccessToken, AccessTokenError>) -> Value {
    let asked = !http.sent().is_empty();
    match checked {
        Ok(token) => json!({ "asked": asked, "token": {
            "issuer": token.issuer(),
            "audiences": token.audiences(),
            "subject": token.subject(),
            "client_id": token.client_id(),
            "id": token.id(),
            "issued": token.issued().map(jiff::Timestamp::as_second),
            "expires": token.expires().map(jiff::Timestamp::as_second),
            "scopes": token.scopes(),
            "roles": token.roles(),
            "groups": token.groups(),
            "entitlements": token.entitlements(),
        }}),
        Err(refused) => {
            let mut told = json!({ "asked": asked, "failed": refused.kind() });
            if let Some(error) = refused.unchecked() {
                told["why"] = json!(error.kind());
            }
            told
        }
    }
}

/// Where the keys of `issuer` are.
fn keys_uri(issuer: &str) -> String {
    format!("{}/keys", issuer.trim_end_matches('/'))
}

/// The keys of `issuer`, at its [`keys_uri`].
fn keys(issuer: &str) -> ProviderKeys {
    let document = json!({ "issuer": issuer, "jwks_uri": keys_uri(issuer) });
    let document = Response::new(200, Headers::new(), document.to_string());
    ProviderKeys::new(&Metadata::read(&document, issuer).unwrap()).unwrap()
}

/// The form `given` says.
fn form(given: &Value) -> TokenForm {
    let mut form = TokenForm::plain(text(&given["client"]));
    form = match given.get("id") {
        None => form,
        Some(Value::Null) => form.without_id(),
        Some(claim) => form.id_in(text(claim)),
    };
    if let Some(claim) = opt(given, "scopes") {
        form = form.scopes_in(&claim);
    }
    if let Some(claim) = opt(given, "scopes_listed") {
        form = form.scopes_listed_in(&claim);
    }
    if given.get("roles").is_some() {
        form = form.roles_in(&listed(given, "roles"));
    }
    if let Some(issuer) = opt(given, "issuer") {
        form = form.of_issuer(&issuer);
    }
    for audience in listed(given, "never_for") {
        form = form.never_for(audience);
    }
    for tell in given["told_by"].as_array().unwrap() {
        form = match (opt(tell, "claim"), opt(tell, "text")) {
            (Some(claim), Some(said)) => form.told_by_text(&claim, &said),
            (Some(claim), None) => form.told_by_claim(&claim),
            _ => form.told_by_audience(),
        };
    }
    form
}

/// The form of the vendor `input` names, for `issuer`.
#[cfg(feature = "vendors")]
fn vendor_form(input: &Value, issuer: &str) -> Result<TokenForm, Value> {
    use lunarlight_oauth::vendors::{auth0, keycloak, microsoft, okta};

    match text(&input["vendor"]) {
        "keycloak" => Ok(keycloak::token_form()),
        "auth0" => Ok(auth0::token_form()),
        "okta" => okta::token_form(issuer).map_err(|error| refused(&error)),
        "microsoft" => {
            let cloud = microsoft::Cloud::ALL
                .into_iter()
                .find(|cloud| cloud.name() == text(&input["cloud"]))
                .unwrap();
            let tenant = microsoft::Tenant::new(text(&input["tenant"])).unwrap();
            microsoft::token_form(cloud, &tenant).map_err(|error| refused(&error))
        }
        other => panic!("no vendor {other}"),
    }
}

fn access(input: &Value, form: Option<TokenForm>) -> Result<Value, Value> {
    let issuers = names(&input["issuers"]);
    let audiences = names(&input["audiences"]);
    let algorithms: Vec<Algorithm> = names(&input["algorithms"])
        .into_iter()
        .map(|name| Algorithm::from_jws(name).unwrap())
        .collect();
    let first = keys(issuers[0]);
    let mut api = match form {
        None => AccessTokens::new(first, audiences[0], &algorithms),
        Some(form) => AccessTokens::of_form(first, form, audiences[0], &algorithms)
            .map_err(|error| refused(&error))?,
    };
    for issuer in &issuers[1..] {
        api = api.with_issuer(keys(issuer));
    }
    for audience in &audiences[1..] {
        api = api.with_audience(audience);
    }
    if let Some(leeway) = lasting(input, "leeway") {
        api = api.leeway(leeway);
    }
    // The issuer that is asked is the one the token names, so its answer is
    // given at the last, which a case with several has its token name.
    let asked = issuers[issuers.len().saturating_sub(1)];
    let http = service(input, Method::Get, &keys_uri(asked));
    let clock = StoppedClock::at(time(&input["at"]));
    let verifier = RustCrypto::verifying();
    let checked = answered(api.check(&http, &clock, &verifier, text(&input["token"]))).unwrap();
    Ok(told(&http, &checked))
}

fn introspection_request(input: &Value) -> Result<Value, Value> {
    let endpoint = text(&input["endpoint"]);
    let make = if allowing_http(input) {
        Introspector::new_allowing_http
    } else {
        Introspector::new
    };
    let api = make(endpoint, client(&input["client"])).map_err(|error| refused(&error))?;
    let inactive =
        json!({ "answer": { "status": 200, "headers": [], "body": "{\"active\":false}" } });
    let http = service(&inactive, Method::Post, endpoint);
    let checked = answered(api.check(&http, &StoppedClock::default(), text(&input["token"])));
    assert_eq!(checked.unwrap(), Err(AccessTokenError::Inactive));
    let mut requests = http.sent();
    assert_eq!(requests.len(), 1, "one request is sent");
    Ok(sent(requests.remove(0), input))
}

fn introspection_check(input: &Value) -> Value {
    let client = client(&json!({ "proof": "basic", "id": "notes-api", "secret": "s3cr3t" }));
    let mut api = Introspector::new(ENDPOINT, client).unwrap();
    if let Some(issuer) = opt(input, "issuer") {
        api = api.issuer(&issuer);
    }
    for audience in listed(input, "audiences") {
        api = api.audience(audience);
    }
    for prefix in listed(input, "prefixes") {
        api = api.prefix(prefix);
    }
    if let Some(leeway) = lasting(input, "leeway") {
        api = api.leeway(leeway);
    }
    if let Some(keep) = lasting(input, "keep") {
        api = api.keep(keep);
    }
    if let Some(keep) = lasting(input, "keep_refused") {
        api = api.keep_refused(keep);
    }
    let steps = input["steps"].as_array().unwrap().iter().map(|step| {
        let http = service(step, Method::Post, ENDPOINT);
        let clock = StoppedClock::at(time(&step["at"]));
        let checked = answered(api.check(&http, &clock, text(&step["token"]))).unwrap();
        told(&http, &checked)
    });
    steps.collect()
}

fn resource_write(input: &Value) -> Result<Value, Value> {
    let make = if allowing_http(input) {
        ProtectedResource::new_allowing_http
    } else {
        ProtectedResource::new
    };
    let mut api = make(text(&input["resource"])).map_err(|error| refused(&error))?;
    for issuer in listed(input, "authorization_servers") {
        api = api.authorization_server(issuer);
    }
    for scope in listed(input, "scopes") {
        api = api.scope(scope);
    }
    for method in listed(input, "bearer_methods") {
        api = api.bearer_method(method);
    }
    if let Some(name) = opt(input, "name") {
        api = api.named(&name);
    }
    let document = api.document().map_err(|error| refused(&error))?;
    Ok(json!({ "url": api.metadata_url(), "document": document }))
}

fn resource_read(input: &Value) -> Result<Value, Value> {
    let response = response(&json!({
        "status": input["status"],
        "headers": [],
        "body": input["body"],
    }));
    let read = if allowing_http(input) {
        ProtectedResource::read_allowing_http
    } else {
        ProtectedResource::read
    };
    let api = read(&response, text(&input["resource"])).map_err(|error| refused(&error))?;
    Ok(json!({
        "resource": api.resource(),
        "authorization_servers": api.authorization_servers(),
        "scopes": api.scopes(),
        "bearer_methods": api.bearer_methods(),
        "name": api.name(),
    }))
}

fn challenge(input: &Value) -> Result<Value, Value> {
    let mut made = BearerChallenge::new();
    if let Some(realm) = opt(input, "realm") {
        made = made.realm(&realm);
    }
    for scope in listed(input, "scopes") {
        made = made.scope(scope);
    }
    if let Some(resource) = opt(input, "resource") {
        made = made.resource(&ProtectedResource::new(&resource).unwrap());
    }
    if let Some(name) = opt(input, "fault") {
        let faults = [
            BearerFault::InvalidRequest,
            BearerFault::InvalidToken,
            BearerFault::InsufficientScope,
        ];
        made = made.fault(
            faults
                .into_iter()
                .find(|fault| fault.name() == name)
                .unwrap(),
        );
    }
    if let Some(kind) = opt(input, "refused") {
        let refusals = [AccessTokenError::Expired, AccessTokenError::Scope];
        made = made.refused(refusals.iter().find(|one| one.kind() == kind).unwrap());
    }
    let header = made.header().map_err(|error| refused(&error))?;
    Ok(json!({ "status": made.status(), "header": header }))
}

/// What `case` answers, or nothing where it is no case of an API's.
pub(crate) fn answer(case: &str, input: &Value) -> Option<Result<Value, Value>> {
    let mut directories = case.split('/');
    Some(match (directories.next()?, directories.next()?) {
        ("access", "form") => access(input, Some(form(&input["form"]))),
        ("access", _) => access(input, None),
        #[cfg(feature = "vendors")]
        ("vendors", "access") => vendor_form(input, names(&input["issuers"])[0])
            .and_then(|form| access(input, Some(form))),
        ("introspection", "request") => introspection_request(input),
        ("introspection", "check") => Ok(introspection_check(input)),
        ("resource", "write") => resource_write(input),
        ("resource", "read") => resource_read(input),
        ("challenge", _) => challenge(input),
        _ => return None,
    })
}
