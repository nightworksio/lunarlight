//! The shared vectors of `vectors/oauth/`, run through this crate.
//!
//! # The shape of a vector
//!
//! The first directory of a case says what it does.
//!
//! - `request/…`: `input` is `{ "endpoint", "client", "grant", "params" }`.
//!   `client` is `{ "proof" }`, one of `public`, `unnamed`, `basic`, `post`
//!   and `assertion`, with `id`, `secret` and `assertion` as the proof
//!   needs. `grant` is `{ "type" }`, one of `client_credentials`,
//!   `refresh_token` (with `refresh_token`), `jwt_bearer` (with
//!   `assertion`), `authorization_code` (with `code`, and `redirect_uri`
//!   and `code_verifier` where they are sent), `token_exchange` (with
//!   `subject_token`, `subject_token_type`, and `actor_token` and
//!   `actor_token_type` where there is an actor), `device_code` (with
//!   `device_code`) and `extension` (with `grant_type`). `params` lists what is added, in order, each
//!   `[what, value]` for `scope`, `resource`, `audience` and
//!   `requested_token_type`, or `["with", name, value]`. Where they are
//!   given, `order` lists the names of the parameters written first, in
//!   its order; `encoding` is `form` or `unreserved`; `within` narrows the
//!   bytes of the answer that are read; and `agent` is the `User-Agent`
//!   sent. `again`, where it is given, holds `order`, `encoding`, `within`
//!   and `agent` once more, each given after the first, so that a value
//!   refused stays refused when another replaces it. `expect` is
//!   `{ "ok": { "method", "url", "headers", "body" } }`, the headers as
//!   `[name, value]` pairs in order, and `most`, the bytes of the answer
//!   that are read, where `within` is given. A `client` with a secret may
//!   have `only_to`, the hosts its secret is bound to, and `expect.ok` then
//!   has `misdirected`: `{ "kind", "host" }`, why the request may not be
//!   sent where it goes, or `null` where it may.
//! - `preview/…`: `input` as in `request/`, with any token, secret and
//!   assertion empty or not. `expect` is `{ "ok": { "method", "url",
//!   "headers", "body" } }` as in `request/`, the request written with
//!   every credential left empty, or the error it is refused with, which is
//!   never one for an empty credential.
//! - `token/…`: `input` is `{ "status", "headers", "body" }`, the body as
//!   text or `null` where it was dropped for its length. `expect` is
//!   `{ "ok": { "access_token", "token_type", "expires_in",
//!   "refresh_token", "id_token", "scope", "issued_token_type" } }`, each
//!   `null` where there is none and `expires_in` in seconds, or the error,
//!   `too_large` naming `most_bytes` beside it, the most bytes of the
//!   answer that were read, the least of the request's and the crate's.
//! - `refusal/…`: `input` as in `token/`. `expect` is `{ "ok": { "kind",
//!   "status", "code", "number", "retry_after" } }`, what the refusal
//!   names, each `null` where it names none and `retry_after` in seconds.
//! - `held/…`: `input` is `{ "steps" }`, and `margin` and `longest` in
//!   seconds where they are not the default, 300 and 3600. A step is
//!   `{ "at", "keep" }`, a token lasting `keep` seconds, or `null` for one
//!   that did not say, kept at `at`; or `{ "at", "current" }`, which asks
//!   whether a token is held at `at`; or `{ "at", "keep_until" }`, a token
//!   held until the instant `keep_until`. `expect` is `{ "ok": [...] }`,
//!   for each step whether a token is held, and for `keep_until` whether
//!   it is held to be sent at `at`.
//! - `keys/…`: a provider's keys asked for, in order. `input` is
//!   `{ "steps" }`, and `jwks_uri`, where its metadata says they are, or
//!   `null` where it says nothing, `https://id.example/keys` where it is
//!   left out; `least`, `most`, `last` and `between` in seconds, and
//!   `most_bytes` and `most_keys`, where they are not the default. A step
//!   is `{ "at", "alg" }`, the token's algorithm as JWS names it, with
//!   `kid` where the token names a key, and `answer`, what the provider
//!   answers where it is asked: `{ "status", "headers", "body" }` as in
//!   `token/`, or `null` where nothing does. `expect` is `{ "ok": [...] }`,
//!   for each step `asked`, whether the provider was asked, and `key`, the
//!   one key found as it is published, or `failed`, the refusal's kind.
//! - `assertion/…`: `input` is `{ "issuer", "subject", "audience",
//!   "issued", "lasts", "algorithm" }`, and `id`, `key_id`, `claims`, a
//!   list of `[name, value]`, `order`, the names of the claims written
//!   first, in its order, and `key`, a JWK, where there are. `expect`
//!   is `{ "ok": { "signing_input", "assertion" } }`, the assertion only
//!   where there is a key.
//! - `pkce/…`: `input` is `{ "bytes" }`, 32 byte values, or
//!   `{ "verifier" }`. `expect` is `{ "ok": { "verifier", "challenge" } }`.
//! - `authorization/…`: `input` is `{ "endpoint", "client_id", "state",
//!   "verifier" }`, and `redirect_uri`, `scope` and `with`, a list of
//!   `[name, value]`, where there are. `expect` is `{ "ok": "<the URL>" }`.
//! - `callback/…`: `input` is `{ "url", "state" }`, and `issuer` where the
//!   answer must name one. `expect` is `{ "ok": "<the code>" }`.
//! - `discovery/url/…`: `input` is `{ "issuer", "well_known" }`, the
//!   latter `openid-configuration` or `oauth-authorization-server`.
//!   `expect` is `{ "ok": "<the URL>" }`.
//! - `discovery/read/…`: `input` is `{ "issuer", "status", "body" }`, and
//!   `endpoints`, the members read as endpoints, where only those are
//!   read. `expect` is `{ "ok": { "issuer", "endpoints", "supported",
//!   "pkce", "iss_parameter" } }`, the endpoints and lists named as the
//!   metadata names them. A refusal adds `endpoint`, the member it is
//!   about, where it is about one.
//!
//! - `device/request/…` and `device/preview/…`: `input` is `{ "endpoint",
//!   "client", "params" }`, `client` as in `request/` and `params` each
//!   `["scope", value]` or `["with", name, value]`, in order, and
//!   `allowing_http`, `order`, `encoding`, `within`, `agent` and `again`
//!   as in `request/`. `expect` is as in `request/` and `preview/`.
//! - `device/read/…`: `input` is `{ "status", "headers", "body" }` as in
//!   `token/`, and `allowing_http` where it is given. `expect` is
//!   `{ "ok": { "device": { "device_code", "user_code",
//!   "verification_uri", "verification_uri_complete", "expires_in",
//!   "interval" } } }`, the complete URI `null` where there is none and
//!   each time in seconds; or `{ "ok": { "failed": { "kind", "status",
//!   "code", "number", "retry_after" } } }`, what an answer that gives no
//!   codes names, as in `refusal/`, with `most_bytes` as in `token/` where
//!   it is `too_large`.
//! - `device/poll/…`: `input` is `{ "steps" }`, and `interval`, the
//!   seconds the polling starts at, where it is not the default, 5. A
//!   step is an answer of the token endpoint, `{ "status", "headers",
//!   "body" }` as in `token/`, or `{ "timed_out": true }`, a request that
//!   had no answer. `expect` is `{ "ok": [...] }`, for each step
//!   `{ "token": "<the access token>" }`, `{ "wait": <seconds> }` for how
//!   long the device waits before it asks again, or `{ "failed": {...} }`
//!   as in `device/read/`.
//! - `revocation/request/…` and `revocation/preview/…`: `input` is
//!   `{ "endpoint", "client", "token", "params" }`, `params` each
//!   `["token_type_hint", value]` or `["with", name, value]`, in order,
//!   and the settings as in `device/request/`. `expect` is as in
//!   `request/` and `preview/`.
//! - `revocation/read/…`: `input` as in `token/`. `expect` is
//!   `{ "ok": { "revoked": true } }`, or `{ "ok": { "failed": {...} } }`
//!   as in `device/read/`.
//!
//! - `vendors/…`, run with the `vendors` feature, for which
//!   `vectors/oauth/vendors/README.md` cites each vendor's documentation.
//!   `vendors/microsoft/endpoints/…`: `input` is
//!   `{ "cloud", "tenant" }`, the cloud by its name: `public`,
//!   `us_government`, `us_government_dod` or `china`. `expect` is
//!   `{ "ok": { "login", "graph", "federation_audience", "token",
//!   "authorize", "openid_configuration", "issuer" } }`, the issuer
//!   `null` where the tenant is no id.
//!   `vendors/microsoft/tenant/…`: `input` is `{ "tenant" }`, and `expect`
//!   `{ "ok": { "kind", "one" } }`, the kind `id`, `domain`, `common`,
//!   `organizations` or `consumers`, and `one` whether it names one
//!   tenant. `vendors/microsoft/scope/…`: `input` is `{ "resource" }`, and
//!   `expect` `{ "ok": "<the scope>" }`. `vendors/google/table/…`: `input`
//!   is `{}`, and `expect` `{ "ok": { "token_url", "issuer",
//!   "id_token_issuers", "lifetime", "sts_token_url",
//!   "openid_configuration" } }`, the lifetime in seconds and the last the
//!   URL of the issuer's discovery document. `vendors/google/audience/…`:
//!   `input` is `{ "provider" }`, and `expect` `{ "ok": "<the audience>" }`.
//!   A tenant that is none is refused as `bad_setting`.
//!   `vendors/forge/endpoints/…`: `input` is `{ "forge" }`, `github`,
//!   `gitlab` or `forgejo`, and `base` for an instance that is not its
//!   public one. `expect` is `{ "ok": { "base", "authorize", "token",
//!   "issuer", "device", "revocation", "token_info" } }`, the issuer `null`
//!   where it is no `OpenID` provider, and each after it where the forge has
//!   no such endpoint. `vendors/forge/info/request/…`: `input` is `{
//!   "endpoint", "token" }`, and `expect` the request, as `request/…` writes
//!   one. `vendors/forge/info/read/…`: `input` is as `revocation/read/…`'s,
//!   and `expect` `{ "ok": { "owner", "scopes", "expires_in",
//!   "application", "created" } }`, the last two in seconds and as RFC 3339
//!   writes a time, or `failed`, as a revocation's is.
//!
//! - `access/…`, `introspection/…`, `resource/…`, `challenge/…` and
//!   `vendors/access/…`, of an API that takes access tokens, as the head
//!   of `vectors/guarding.rs` says them.
//!
//! A published token a secret scanner would read as a credential, and
//! every JWT, has a seam in it, `<>`, which is removed from every string
//! before the case is run.
//!
//! In `request/`, `preview/`, `device/`, `revocation/`, `authorization/`
//! and `discovery/`, `allowing_http`, where it is `true`, allows an
//! endpoint, an issuer or a verification URI that is plain `http` to any
//! host, and not to this machine's alone.
//!
//! A time is RFC 3339. An error is its kind's name, and an error
//! `{ "error": "bad_url" }` adds `fault`, what is wrong with the URL as
//! `http`'s base names the fault. The keys are those of
//! RFC 7515's appendices A.1 and A.2 and of RFC 8037's appendix A.1; each
//! signature a vector expects was made by OpenSSL or Python's `hmac`, so no
//! vector expects what the library under test made itself.

#[cfg(test)]
#[path = "vectors/guarding.rs"]
mod guarding;

#[cfg(test)]
mod runner {
    use std::time::Duration;

    use jiff::Timestamp;
    use lunarlight_crypto::{Algorithm, Jwk, Limits};
    use lunarlight_crypto_rustcrypto::RustCrypto;
    use lunarlight_http::{Headers, Method, Request, Response, UnansweredKind};
    use lunarlight_oauth::{
        Assertion, Authorization, Client, Device, DeviceAuthorization, Encoding, Error, Exchange,
        Grant, Held, Metadata, Polling, Preview, ProviderKeys, Revocation, State, Token, Verifier,
        WellKnown, callback,
    };
    use lunarlight_secret::Secret;
    use lunarlight_testkit::vectors::{Vector, without_seams};
    use lunarlight_testkit::{FakeClock, FakeRandom, ScriptedHttp, answered};
    use serde_json::{Value, json};

    pub(super) fn text(value: &Value) -> &str {
        value.as_str().unwrap()
    }

    fn secret(value: &Value) -> Secret<String> {
        Secret::new(text(value).to_owned())
    }

    pub(super) fn opt(value: &Value, key: &str) -> Option<String> {
        value.get(key).and_then(Value::as_str).map(str::to_owned)
    }

    fn pairs(value: &Value) -> Vec<(String, String)> {
        value
            .as_array()
            .map(|list| {
                list.iter()
                    .map(|pair| (text(&pair[0]).to_owned(), text(&pair[1]).to_owned()))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub(super) fn names(value: &Value) -> Vec<&str> {
        value.as_array().unwrap().iter().map(text).collect()
    }

    pub(super) fn time(value: &Value) -> Timestamp {
        text(value).parse().unwrap()
    }

    pub(super) fn client(value: &Value) -> Client {
        match text(&value["proof"]) {
            "public" => Client::public(text(&value["id"])),
            "unnamed" => Client::unnamed(),
            "basic" => Client::basic(text(&value["id"]), bound_secret(value)),
            "post" => Client::post(text(&value["id"]), bound_secret(value)),
            "assertion" => {
                Client::assertion(opt(value, "id").as_deref(), secret(&value["assertion"]))
            }
            other => panic!("no proof {other}"),
        }
    }

    /// The client's secret, bound to the hosts `only_to` names where the
    /// client has it.
    fn bound_secret(client: &Value) -> Secret<String> {
        let secret = secret(&client["secret"]);
        match client.get("only_to").and_then(Value::as_array) {
            Some(hosts) => secret.only_to(hosts.iter().map(text)).unwrap(),
            None => secret,
        }
    }

    fn grant(value: &Value) -> Grant {
        match text(&value["type"]) {
            "client_credentials" => Grant::client_credentials(),
            "refresh_token" => Grant::refresh(secret(&value["refresh_token"])),
            "jwt_bearer" => Grant::jwt_bearer(secret(&value["assertion"])),
            "authorization_code" => {
                let verifier = opt(value, "code_verifier")
                    .map(|text| Verifier::new(Secret::new(text)).unwrap());
                Grant::authorization_code(
                    secret(&value["code"]),
                    opt(value, "redirect_uri").as_deref(),
                    verifier.as_ref(),
                )
            }
            "token_exchange" => {
                let mut exchange = Exchange::new(
                    secret(&value["subject_token"]),
                    text(&value["subject_token_type"]),
                );
                if let Some(actor) = value.get("actor_token") {
                    exchange = exchange.actor(secret(actor), text(&value["actor_token_type"]));
                }
                Grant::token_exchange(exchange)
            }
            "device_code" => Grant::device_code(secret(&value["device_code"])),
            "extension" => Grant::extension(text(&value["grant_type"])),
            other => panic!("no grant {other}"),
        }
    }

    pub(super) fn allowing_http(input: &Value) -> bool {
        input
            .get("allowing_http")
            .is_some_and(|allowing| allowing.as_bool().unwrap())
    }

    /// The grant `input` gives, with its parameters and its settings.
    fn given(input: &Value) -> Grant {
        let mut grant = grant(&input["grant"]);
        for param in input["params"].as_array().unwrap() {
            let value = text(&param[1]);
            grant = match text(&param[0]) {
                "scope" => grant.scope(value),
                "resource" => grant.resource(value),
                "audience" => grant.audience(value),
                "requested_token_type" => grant.requested_token_type(value),
                "with" => grant.with(value, text(&param[2])),
                other => panic!("no parameter {other}"),
            };
        }
        set(grant, input)
    }

    fn request(input: &Value) -> Result<Value, Value> {
        let request = given(input)
            .request(text(&input["endpoint"]), &client(&input["client"]))
            .map_err(|error| refused(&error))?;
        Ok(sent(request, input))
    }

    /// What `request` is, as a vector writes it.
    pub(super) fn sent(request: Request, input: &Value) -> Value {
        let refused = request.misdirected();
        let headers: Vec<Value> = request
            .headers
            .iter()
            .map(|(name, value)| json!([name, value.expose().as_str()]))
            .collect();
        let mut answer = json!({
            "method": request.method.to_string(),
            "url": request.url.expose().as_str(),
            "headers": headers,
            "body": String::from_utf8(request.body).unwrap(),
        });
        if input.get("within").is_some() {
            answer["most"] = json!(request.most);
        }
        if input["client"].get("only_to").is_some() {
            answer["misdirected"] = refused.map_or(
                Value::Null,
                |refused| json!({ "kind": refused.kind(), "host": refused.host() }),
            );
        }
        answer
    }

    fn preview(input: &Value) -> Result<Value, Value> {
        let preview = given(input)
            .preview(text(&input["endpoint"]), &client(&input["client"]))
            .map_err(|error| refused(&error))?;
        Ok(shown(&preview))
    }

    /// What `preview` is, as a vector writes it.
    fn shown(preview: &Preview) -> Value {
        json!({
            "method": preview.method().to_string(),
            "url": preview.url(),
            "headers": preview.headers(),
            "body": preview.body(),
        })
    }

    /// What is set on a request the way a grant's are.
    trait Settings: Sized {
        fn allowing_http(self) -> Self;
        fn order(self, names: &[&str]) -> Self;
        fn encoding(self, encoding: Encoding) -> Self;
        fn within(self, bytes: usize) -> Self;
        fn identified(self, agent: &str) -> Self;
    }

    macro_rules! settings {
        ($($made:ty),*) => {$(
            impl Settings for $made {
                fn allowing_http(self) -> Self {
                    <$made>::allowing_http(self)
                }
                fn order(self, names: &[&str]) -> Self {
                    <$made>::order(self, names)
                }
                fn encoding(self, encoding: Encoding) -> Self {
                    <$made>::encoding(self, encoding)
                }
                fn within(self, bytes: usize) -> Self {
                    <$made>::within(self, bytes)
                }
                fn identified(self, agent: &str) -> Self {
                    <$made>::identified(self, agent)
                }
            }
        )*};
    }

    settings!(Grant, DeviceAuthorization, Revocation);

    /// `made` with the order, the encoding, the bound and the agent
    /// `input` gives, each where it gives one.
    fn settings<S: Settings>(mut made: S, input: &Value) -> S {
        if let Some(order) = input.get("order") {
            made = made.order(&names(order));
        }
        if let Some(encoding) = input.get("encoding") {
            made = made.encoding(match text(encoding) {
                "form" => Encoding::Form,
                "unreserved" => Encoding::Unreserved,
                other => panic!("no encoding {other}"),
            });
        }
        if let Some(within) = input.get("within") {
            made = made.within(usize::try_from(within.as_u64().unwrap()).unwrap());
        }
        if let Some(agent) = input.get("agent") {
            made = made.identified(text(agent));
        }
        made
    }

    /// `made` with `allowing_http` where `input` asks, and every setting of
    /// `input`, and of its `again` after them.
    fn set<S: Settings>(mut made: S, input: &Value) -> S {
        if allowing_http(input) {
            made = made.allowing_http();
        }
        made = settings(made, input);
        if let Some(again) = input.get("again") {
            made = settings(made, again);
        }
        made
    }

    /// The device authorization `input` gives.
    fn device_authorization(input: &Value) -> DeviceAuthorization {
        let mut made = DeviceAuthorization::new();
        for param in input["params"].as_array().unwrap() {
            made = match text(&param[0]) {
                "scope" => made.scope(text(&param[1])),
                "with" => made.with(text(&param[1]), text(&param[2])),
                other => panic!("no parameter {other}"),
            };
        }
        set(made, input)
    }

    /// The revocation `input` gives.
    fn revocation(input: &Value) -> Revocation {
        let mut made = Revocation::new(secret(&input["token"]));
        for param in input["params"].as_array().unwrap() {
            made = match text(&param[0]) {
                "token_type_hint" => made.token_type_hint(text(&param[1])),
                "with" => made.with(text(&param[1]), text(&param[2])),
                other => panic!("no parameter {other}"),
            };
        }
        set(made, input)
    }

    /// What `input` asks of the device authorization or the revocation its
    /// `case` names.
    fn posted(case: &str, input: &Value) -> Result<Value, Value> {
        let endpoint = text(&input["endpoint"]);
        let client = client(&input["client"]);
        let kind = |error: Error| refused(&error);
        match kind_of(case) {
            ("device", "request") => device_authorization(input)
                .request(endpoint, &client)
                .map(|request| sent(request, input))
                .map_err(kind),
            ("device", "preview") => device_authorization(input)
                .preview(endpoint, &client)
                .map(|preview| shown(&preview))
                .map_err(kind),
            ("revocation", "request") => revocation(input)
                .request(endpoint, &client)
                .map(|request| sent(request, input))
                .map_err(kind),
            ("revocation", "preview") => revocation(input)
                .preview(endpoint, &client)
                .map(|preview| shown(&preview))
                .map_err(kind),
            other => panic!("no kind of case {other:?}"),
        }
    }

    /// The first two directories of `case`.
    fn kind_of(case: &str) -> (&str, &str) {
        let mut parts = case.split('/');
        (parts.next().unwrap(), parts.next().unwrap())
    }

    /// What an answer that gave nothing names, as a vector writes it: an
    /// answer too long names the most bytes of it that were read, too.
    fn failed(error: &Error) -> Value {
        let mut failed = json!({
            "kind": error.kind(),
            "status": error.status(),
            "code": error.code(),
            "number": error.number(),
            "retry_after": error.retry_after().map(|wait| wait.as_secs()),
        });
        if let Some(most) = error.most() {
            failed["most_bytes"] = json!(most);
        }
        json!({ "failed": failed })
    }

    /// A refusal as a vector expects it: its kind, and the most bytes read
    /// of an answer too long, where it names them.
    pub(super) fn refused(error: &Error) -> Value {
        let mut refused = json!({ "error": error.kind() });
        if let Some(most) = error.most() {
            refused["most_bytes"] = json!(most);
        }
        if let Some(endpoint) = error.endpoint() {
            refused["endpoint"] = json!(endpoint);
        }
        if let Some(fault) = error.fault() {
            refused["fault"] = json!(fault.kind());
        }
        refused
    }

    fn device_read(input: &Value) -> Value {
        let read = if allowing_http(input) {
            Device::read_allowing_http
        } else {
            Device::read
        };
        match read(response(input)) {
            Ok(device) => json!({ "device": {
                "device_code": device.device_code().expose(),
                "user_code": device.user_code().expose(),
                "verification_uri": device.verification_uri(),
                "verification_uri_complete":
                    device.verification_uri_complete().map(|uri| uri.expose().clone()),
                "expires_in": device.expires_in().as_secs(),
                "interval": device.interval().as_secs(),
            }}),
            Err(error) => failed(&error),
        }
    }

    fn poll(input: &Value) -> Value {
        let interval = input.get("interval").map_or(Device::INTERVAL, |seconds| {
            Duration::from_secs(seconds.as_u64().unwrap())
        });
        let mut polling = Polling::every(interval);
        let answers: Vec<Value> = input["steps"]
            .as_array()
            .unwrap()
            .iter()
            .map(|step| {
                if step.get("timed_out").is_some() {
                    return json!({ "wait": polling.timed_out().as_secs() });
                }
                match polling.read(response(step)) {
                    Ok(Some(token)) => json!({ "token": token.access_token().expose() }),
                    Ok(None) => json!({ "wait": polling.interval().as_secs() }),
                    Err(error) => failed(&error),
                }
            })
            .collect();
        json!(answers)
    }

    fn revocation_read(input: &Value) -> Value {
        match Revocation::read(response(input)) {
            Ok(()) => json!({ "revoked": true }),
            Err(error) => failed(&error),
        }
    }

    pub(super) fn response(input: &Value) -> Response {
        let headers = Headers::received(pairs(&input["headers"]));
        let status = u16::try_from(input["status"].as_u64().unwrap()).unwrap();
        match input["body"].as_str() {
            Some(body) => Response::new(status, headers, body),
            None => Response {
                status,
                headers,
                body: None,
                most: Request::MOST,
            },
        }
    }

    fn token(input: &Value) -> Result<Value, Value> {
        let token = Token::read(response(input)).map_err(|error| refused(&error))?;
        let shown = |secret: Option<&Secret<String>>| secret.map(|secret| secret.expose().clone());
        Ok(json!({
            "access_token": token.access_token().expose(),
            "token_type": token.token_type(),
            "expires_in": token.expires_in().map(|lasts| lasts.as_secs()),
            "refresh_token": shown(token.refresh_token()),
            "id_token": shown(token.id_token()),
            "scope": token.scope(),
            "issued_token_type": token.issued_token_type(),
        }))
    }

    fn refusal(input: &Value) -> Value {
        let error = Token::read(response(input)).unwrap_err();
        json!({
            "kind": error.kind(),
            "status": error.status(),
            "code": error.code(),
            "number": error.number(),
            "retry_after": error.retry_after().map(|wait| wait.as_secs()),
        })
    }

    fn held(input: &Value) -> Value {
        let mut held = Held::new();
        if let Some(margin) = input.get("margin").and_then(Value::as_u64) {
            held = held.margin(Duration::from_secs(margin));
        }
        if let Some(longest) = input.get("longest").and_then(Value::as_u64) {
            held = held.longest(Duration::from_secs(longest));
        }
        let answers: Vec<bool> = input["steps"]
            .as_array()
            .unwrap()
            .iter()
            .map(|step| {
                let clock = FakeClock::at(time(&step["at"]));
                if let Some(until) = step.get("keep_until") {
                    held.keep_until(Secret::new("t".to_owned()), time(until));
                    return held.current(&clock).is_some();
                }
                match step.get("keep") {
                    Some(lasts) => {
                        let expires = lasts
                            .as_u64()
                            .map_or(String::new(), |lasts| format!(",\"expires_in\":{lasts}"));
                        let body = format!("{{\"access_token\":\"t\"{expires}}}");
                        let token = Token::read(Response::new(200, Headers::new(), body)).unwrap();
                        held.keep(&token, &clock)
                    }
                    None => held.current(&clock).is_some(),
                }
            })
            .collect();
        json!(answers)
    }

    /// A setting of a provider's keys in seconds, by its name in a vector.
    type Setting = (&'static str, fn(ProviderKeys, Duration) -> ProviderKeys);

    /// The keys of the provider `input` gives, with its settings.
    fn provider(input: &Value) -> Result<ProviderKeys, Error> {
        let issuer = "https://id.example";
        let mut document = json!({ "issuer": issuer });
        document["jwks_uri"] = input
            .get("jwks_uri")
            .cloned()
            .unwrap_or_else(|| json!("https://id.example/keys"));
        let response = Response::new(200, Headers::new(), document.to_string());
        let mut keys = ProviderKeys::new(&Metadata::read_allowing_http(&response, issuer)?)?;
        let number = |name: &str| input.get(name).and_then(Value::as_u64);
        let settings: [Setting; 4] = [
            ("least", ProviderKeys::least),
            ("most", ProviderKeys::most),
            ("last", ProviderKeys::last),
            ("between", ProviderKeys::between),
        ];
        for (name, set) in settings {
            if let Some(seconds) = number(name) {
                keys = set(keys, Duration::from_secs(seconds));
            }
        }
        let mut limits = Limits::new();
        if let Some(bytes) = number("most_bytes") {
            limits = limits.bytes(usize::try_from(bytes).unwrap());
        }
        if let Some(most) = number("most_keys") {
            limits = limits.keys(usize::try_from(most).unwrap());
        }
        Ok(keys.limits(limits))
    }

    fn keys(input: &Value) -> Result<Value, Value> {
        let keys = provider(input).map_err(|error| refused(&error))?;
        let steps = input["steps"].as_array().unwrap().iter().map(|step| {
            let clock = FakeClock::at(time(&step["at"]));
            let algorithm = Algorithm::from_jws(text(&step["alg"])).unwrap();
            let http = ScriptedHttp::default().strays_answered();
            let http = match step.get("answer") {
                None => http,
                Some(Value::Null) => {
                    http.failing(Method::Get, keys.jwks_uri(), UnansweredKind::TimedOut)
                }
                Some(answer) => http.answering(Method::Get, keys.jwks_uri(), response(answer)),
            };
            let id = opt(step, "kid");
            let found = answered(keys.key(&http, &clock, id.as_deref(), algorithm)).unwrap();
            let asked = !http.sent().is_empty();
            match found {
                Ok(set) => json!({
                    "asked": asked,
                    "key": serde_json::from_str::<Value>(
                        &set.only().unwrap().to_public_json().unwrap(),
                    )
                    .unwrap(),
                }),
                Err(error) => json!({ "asked": asked, "failed": error.kind() }),
            }
        });
        Ok(steps.collect())
    }

    fn assertion(input: &Value) -> Result<Value, &'static str> {
        let mut assertion = Assertion::new(
            text(&input["issuer"]),
            text(&input["subject"]),
            text(&input["audience"]),
            time(&input["issued"]),
            Duration::from_secs(input["lasts"].as_u64().unwrap()),
        );
        if let Some(id) = opt(input, "id") {
            assertion = assertion.id(&id);
        }
        if let Some(key_id) = opt(input, "key_id") {
            assertion = assertion.key_id(&key_id);
        }
        for (name, value) in pairs(&input["claims"]) {
            assertion = assertion.claim(&name, &value);
        }
        if let Some(order) = input.get("order") {
            assertion = assertion.order(&names(order));
        }
        let algorithm = Algorithm::from_jws(text(&input["algorithm"])).unwrap();
        let signing_input = assertion
            .signing_input(algorithm)
            .map_err(|error| error.kind())?;
        let Some(key) = input.get("key") else {
            return Ok(json!({ "signing_input": signing_input }));
        };
        let key = Jwk::read(key.to_string().as_bytes()).unwrap();
        let signed = lunarlight_testkit::answered(assertion.sign(
            &RustCrypto::new(FakeRandom::seeded(7)),
            algorithm,
            key.signing().unwrap(),
        ))
        .unwrap()
        .map_err(|error| error.kind())?;
        Ok(json!({ "signing_input": signing_input, "assertion": signed.expose() }))
    }

    fn pkce(input: &Value) -> Result<Value, &'static str> {
        let verifier = match input.get("bytes") {
            Some(bytes) => {
                let bytes: Vec<u8> = bytes
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|byte| u8::try_from(byte.as_u64().unwrap()).unwrap())
                    .collect();
                Verifier::from_bytes(&bytes.try_into().unwrap())
            }
            None => Verifier::new(secret(&input["verifier"])).map_err(|error| error.kind())?,
        };
        Ok(json!({ "verifier": verifier.secret().expose(), "challenge": verifier.challenge() }))
    }

    fn state(input: &Value) -> State {
        State::new(secret(&input["state"])).unwrap()
    }

    fn authorization(input: &Value) -> Result<Value, Value> {
        let verifier = Verifier::new(secret(&input["verifier"])).unwrap();
        let mut authorization =
            Authorization::new(text(&input["client_id"]), &state(input), &verifier);
        if let Some(uri) = opt(input, "redirect_uri") {
            authorization = authorization.redirect_uri(&uri);
        }
        if let Some(scope) = opt(input, "scope") {
            authorization = authorization.scope(&scope);
        }
        for (name, value) in pairs(&input["with"]) {
            authorization = authorization.with(&name, &value);
        }
        if allowing_http(input) {
            authorization = authorization.allowing_http();
        }
        let url = authorization
            .url(text(&input["endpoint"]))
            .map_err(|error| refused(&error))?;
        Ok(json!(url.expose()))
    }

    fn returned(input: &Value) -> Result<Value, &'static str> {
        let code = callback(
            text(&input["url"]),
            &state(input),
            opt(input, "issuer").as_deref(),
        )
        .map_err(|error| error.kind())?;
        Ok(json!(code.expose()))
    }

    fn discovery_url(input: &Value) -> Result<Value, Value> {
        let well_known = match text(&input["well_known"]) {
            "openid-configuration" => WellKnown::OpenIdConfiguration,
            "oauth-authorization-server" => WellKnown::OAuthAuthorizationServer,
            other => panic!("no well-known {other}"),
        };
        let issuer = text(&input["issuer"]);
        let url = if allowing_http(input) {
            well_known.url_allowing_http(issuer)
        } else {
            well_known.url(issuer)
        };
        Ok(json!(url.map_err(|error| refused(&error))?))
    }

    const ENDPOINTS: [&str; 9] = [
        "authorization_endpoint",
        "token_endpoint",
        "userinfo_endpoint",
        "jwks_uri",
        "registration_endpoint",
        "revocation_endpoint",
        "introspection_endpoint",
        "device_authorization_endpoint",
        "end_session_endpoint",
    ];

    const LISTS: [&str; 9] = [
        "scopes_supported",
        "response_types_supported",
        "grant_types_supported",
        "code_challenge_methods_supported",
        "token_endpoint_auth_methods_supported",
        "token_endpoint_auth_signing_alg_values_supported",
        "id_token_signing_alg_values_supported",
        "subject_types_supported",
        "claims_supported",
    ];

    fn discovery_read(input: &Value) -> Result<Value, Value> {
        let response = response(&json!({
            "status": input["status"],
            "headers": [],
            "body": input["body"],
        }));
        let issuer = text(&input["issuer"]);
        let named: Option<Vec<&str>> = input
            .get("endpoints")
            .map(|named| named.as_array().unwrap().iter().map(text).collect());
        let read = match (&named, allowing_http(input)) {
            (None, false) => Metadata::read(&response, issuer),
            (None, true) => Metadata::read_allowing_http(&response, issuer),
            (Some(named), false) => Metadata::read_endpoints(&response, issuer, named),
            (Some(named), true) => Metadata::read_endpoints_allowing_http(&response, issuer, named),
        };
        let metadata = read.map_err(|error| refused(&error))?;
        let endpoints: serde_json::Map<String, Value> = named
            .unwrap_or_else(|| ENDPOINTS.to_vec())
            .iter()
            .filter_map(|name| Some(((*name).to_owned(), json!(metadata.endpoint(name)?))))
            .collect();
        let supported: serde_json::Map<String, Value> = LISTS
            .iter()
            .filter_map(|name| Some(((*name).to_owned(), json!(metadata.supported(name)?))))
            .collect();
        Ok(json!({
            "issuer": metadata.issuer(),
            "endpoints": endpoints,
            "supported": supported,
            "pkce": metadata.pkce(),
            "iss_parameter": metadata.iss_parameter(),
        }))
    }

    #[cfg(feature = "vendors")]
    fn vendors(case: &str, input: &Value) -> Result<Value, &'static str> {
        use lunarlight_oauth::vendors::{google, microsoft};

        let tenant =
            || microsoft::Tenant::new(text(&input["tenant"])).map_err(|error| error.kind());
        if case.starts_with("vendors/microsoft/endpoints/") {
            let cloud = microsoft::Cloud::ALL
                .into_iter()
                .find(|cloud| cloud.name() == text(&input["cloud"]))
                .unwrap();
            let tenant = tenant()?;
            Ok(json!({
                "login": cloud.login(),
                "graph": cloud.graph(),
                "federation_audience": cloud.federation_audience(),
                "token": cloud.token_url(&tenant),
                "authorize": cloud.authorize_url(&tenant),
                "openid_configuration": cloud.openid_configuration(&tenant),
                "issuer": cloud.issuer(&tenant),
            }))
        } else if case.starts_with("vendors/microsoft/tenant/") {
            let tenant = tenant()?;
            Ok(json!({ "kind": tenant.kind().name(), "one": tenant.is_one() }))
        } else if case.starts_with("vendors/microsoft/scope/") {
            Ok(json!(microsoft::default_scope(text(&input["resource"]))))
        } else if case.starts_with("vendors/google/table/") {
            Ok(json!({
                "token_url": google::TOKEN_URL,
                "issuer": google::ISSUER,
                "id_token_issuers": google::ID_TOKEN_ISSUERS,
                "lifetime": google::LIFETIME.as_secs(),
                "sts_token_url": google::STS_TOKEN_URL,
                "openid_configuration": WellKnown::OpenIdConfiguration
                    .url(google::ISSUER)
                    .map_err(|error| error.kind())?,
            }))
        } else if case.starts_with("vendors/google/audience/") {
            Ok(json!(google::workload_audience(text(&input["provider"]))))
        } else {
            panic!("no kind of case {case}")
        }
    }

    /// Where the forge `input` names is asked for a sign-in.
    #[cfg(feature = "vendors")]
    fn forge_endpoints(input: &Value) -> Result<Value, Value> {
        use lunarlight_gitconfig::Forge;
        use lunarlight_oauth::vendors::forge::Instance;

        let forge = Forge::named(text(&input["forge"])).unwrap();
        let instance = match opt(input, "base") {
            Some(base) => Instance::at(forge, &base).map_err(|error| refused(&error))?,
            None => Instance::public(forge),
        };
        Ok(json!({
            "base": instance.base(),
            "authorize": instance.authorize_url(),
            "token": instance.token_url(),
            "issuer": instance.issuer(),
            "device": instance.device_authorization_url(),
            "revocation": instance.revocation_url(),
            "token_info": instance.token_info_url(),
        }))
    }

    /// What GitLab is asked of a token, or what it says of one.
    #[cfg(feature = "vendors")]
    fn token_info(case: &str, input: &Value) -> Result<Value, Value> {
        use lunarlight_oauth::vendors::forge::TokenInfo;

        if case.starts_with("vendors/forge/info/request/") {
            let token = Secret::new(text(&input["token"]).to_owned());
            return TokenInfo::request(text(&input["endpoint"]), &token)
                .map(|request| sent(request, input))
                .map_err(|error| refused(&error));
        }
        Ok(match TokenInfo::read(&response(input)) {
            Ok(info) => json!({
                "owner": info.owner(), "scopes": info.scopes(),
                "expires_in": info.expires_in().map(|lasts| lasts.as_secs()),
                "application": info.application(),
                "created": info.created().map(|at| at.to_string()),
            }),
            Err(error) => failed(&error),
        })
    }

    fn answer(case: &str, input: &Value) -> Result<Value, Value> {
        if let Some(answered) = crate::guarding::answer(case, input) {
            return answered;
        }
        let kind = case.split('/').next().unwrap();
        let named = |kind: &str| json!({ "error": kind });
        match kind {
            "token" => token(input),
            "discovery" if case.starts_with("discovery/read/") => discovery_read(input),
            "discovery" if case.starts_with("discovery/url/") => discovery_url(input),
            "request" => request(input),
            "preview" => preview(input),
            "keys" => keys(input),
            #[cfg(feature = "vendors")]
            "vendors" if case.starts_with("vendors/forge/endpoints/") => forge_endpoints(input),
            #[cfg(feature = "vendors")]
            "vendors" if case.starts_with("vendors/forge/info/") => token_info(case, input),
            "authorization" => authorization(input),
            "device" | "revocation"
                if !case.starts_with("device/read/")
                    && !case.starts_with("device/poll/")
                    && !case.starts_with("revocation/read/") =>
            {
                posted(case, input)
            }
            other => answer_named(case, other, input).map_err(named),
        }
    }

    /// What a case of `kind` answers, its refusal named by its kind alone.
    fn answer_named(case: &str, kind: &str, input: &Value) -> Result<Value, &'static str> {
        match kind {
            "refusal" => Ok(refusal(input)),
            "held" => Ok(held(input)),
            "assertion" => assertion(input),
            "pkce" => pkce(input),
            "callback" => returned(input),
            "device" if case.starts_with("device/read/") => Ok(device_read(input)),
            "device" if case.starts_with("device/poll/") => Ok(poll(input)),
            "revocation" if case.starts_with("revocation/read/") => Ok(revocation_read(input)),
            #[cfg(feature = "vendors")]
            "vendors" => vendors(case, input),
            other => panic!("no kind of case {other}"),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors_with(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/oauth"),
            "oauth",
            |case, text| {
                let answered = cfg!(feature = "vendors") || !case.starts_with("vendors/");
                answered.then(|| without_seams(&text))
            },
            |vector: Vector| {
                let given = match answer(&vector.case, &vector.input) {
                    Ok(value) => json!({ "ok": value }),
                    Err(refused) => refused,
                };
                (vector.expect, given)
            },
        )
        .unwrap();
    }
}
