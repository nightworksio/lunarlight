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
//!   `actor_token_type` where there is an actor) and `extension` (with
//!   `grant_type`). `params` lists what is added, in order, each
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
//!   that are read, where `within` is given.
//! - `preview/…`: `input` as in `request/`, with any token, secret and
//!   assertion empty or not. `expect` is `{ "ok": { "method", "url",
//!   "headers", "body" } }` as in `request/`, the request written with
//!   every credential left empty, or the error it is refused with, which is
//!   never one for an empty credential.
//! - `token/…`: `input` is `{ "status", "headers", "body" }`, the body as
//!   text or `null` where it was dropped for its length. `expect` is
//!   `{ "ok": { "access_token", "token_type", "expires_in",
//!   "refresh_token", "id_token", "scope", "issued_token_type" } }`, each
//!   `null` where there is none and `expires_in` in seconds.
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
//! - `discovery/read/…`: `input` is `{ "issuer", "status", "body" }`.
//!   `expect` is `{ "ok": { "issuer", "endpoints", "supported", "pkce",
//!   "iss_parameter" } }`, the endpoints and lists named as the metadata
//!   names them.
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
//!
//! A published token a secret scanner would read as a credential, and
//! every JWT, has a seam in it, `<>`, which is removed from every string
//! before the case is run.
//!
//! In `request/`, `preview/`, `authorization/` and `discovery/`,
//! `allowing_http`, where it is `true`, allows an endpoint or an issuer
//! that is plain `http` to any host, and not to this machine's alone.
//!
//! A time is RFC 3339. An error is its kind's name. The keys are those of
//! RFC 7515's appendices A.1 and A.2 and of RFC 8037's appendix A.1; each
//! signature a vector expects was made by OpenSSL or Python's `hmac`, so no
//! vector expects what the library under test made itself.

#[cfg(test)]
mod runner {
    use std::future::Future;
    use std::time::Duration;

    use jiff::Timestamp;
    use lunarlight_crypto::{Algorithm, Jwk};
    use lunarlight_crypto_rustcrypto::RustCrypto;
    use lunarlight_http::{Headers, Response};
    use lunarlight_oauth::{
        Assertion, Authorization, Client, Encoding, Exchange, Grant, Held, Metadata, State, Token,
        Verifier, WellKnown, callback,
    };
    use lunarlight_secret::Secret;
    use lunarlight_testkit::vectors::{Vector, without_seams};
    use lunarlight_testkit::{FakeClock, FakeRandom};
    use serde_json::{Value, json};

    fn text(value: &Value) -> &str {
        value.as_str().unwrap()
    }

    fn secret(value: &Value) -> Secret<String> {
        Secret::new(text(value).to_owned())
    }

    fn opt(value: &Value, key: &str) -> Option<String> {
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

    fn names(value: &Value) -> Vec<&str> {
        value.as_array().unwrap().iter().map(text).collect()
    }

    fn time(value: &Value) -> Timestamp {
        text(value).parse().unwrap()
    }

    fn now<F: Future>(future: F) -> F::Output {
        lunarlight_testkit::answered(future).unwrap()
    }

    fn client(value: &Value) -> Client {
        match text(&value["proof"]) {
            "public" => Client::public(text(&value["id"])),
            "unnamed" => Client::unnamed(),
            "basic" => Client::basic(text(&value["id"]), secret(&value["secret"])),
            "post" => Client::post(text(&value["id"]), secret(&value["secret"])),
            "assertion" => {
                Client::assertion(opt(value, "id").as_deref(), secret(&value["assertion"]))
            }
            other => panic!("no proof {other}"),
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
            "extension" => Grant::extension(text(&value["grant_type"])),
            other => panic!("no grant {other}"),
        }
    }

    fn allowing_http(input: &Value) -> bool {
        input
            .get("allowing_http")
            .is_some_and(|allowing| allowing.as_bool().unwrap())
    }

    /// The grant `input` gives, with its parameters and its settings.
    fn given(input: &Value) -> Grant {
        let mut grant = grant(&input["grant"]);
        if allowing_http(input) {
            grant = grant.allowing_http();
        }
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
        grant = settings(grant, input);
        if let Some(again) = input.get("again") {
            grant = settings(grant, again);
        }
        grant
    }

    fn request(input: &Value) -> Result<Value, &'static str> {
        let request = given(input)
            .request(text(&input["endpoint"]), &client(&input["client"]))
            .map_err(|error| error.kind())?;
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
        Ok(answer)
    }

    fn preview(input: &Value) -> Result<Value, &'static str> {
        let preview = given(input)
            .preview(text(&input["endpoint"]), &client(&input["client"]))
            .map_err(|error| error.kind())?;
        Ok(json!({
            "method": preview.method().to_string(),
            "url": preview.url(),
            "headers": preview.headers(),
            "body": preview.body(),
        }))
    }

    /// `grant` with the order, the encoding, the bound and the agent
    /// `input` gives, each where it gives one.
    fn settings(mut grant: Grant, input: &Value) -> Grant {
        if let Some(order) = input.get("order") {
            grant = grant.order(&names(order));
        }
        if let Some(encoding) = input.get("encoding") {
            grant = grant.encoding(match text(encoding) {
                "form" => Encoding::Form,
                "unreserved" => Encoding::Unreserved,
                other => panic!("no encoding {other}"),
            });
        }
        if let Some(within) = input.get("within") {
            grant = grant.within(usize::try_from(within.as_u64().unwrap()).unwrap());
        }
        if let Some(agent) = input.get("agent") {
            grant = grant.identified(text(agent));
        }
        grant
    }

    fn response(input: &Value) -> Response {
        let headers = Headers::received(pairs(&input["headers"]));
        let status = u16::try_from(input["status"].as_u64().unwrap()).unwrap();
        match input["body"].as_str() {
            Some(body) => Response::new(status, headers, body),
            None => Response {
                status,
                headers,
                body: None,
            },
        }
    }

    fn token(input: &Value) -> Result<Value, &'static str> {
        let token = Token::read(response(input)).map_err(|error| error.kind())?;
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
        let signed = now(assertion.sign(
            &RustCrypto::new(FakeRandom::seeded(7)),
            algorithm,
            key.signing().unwrap(),
        ))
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

    fn authorization(input: &Value) -> Result<Value, &'static str> {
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
            .map_err(|error| error.kind())?;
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

    fn discovery_url(input: &Value) -> Result<Value, &'static str> {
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
        Ok(json!(url.map_err(|error| error.kind())?))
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

    fn discovery_read(input: &Value) -> Result<Value, &'static str> {
        let response = response(&json!({
            "status": input["status"],
            "headers": [],
            "body": input["body"],
        }));
        let read = if allowing_http(input) {
            Metadata::read_allowing_http
        } else {
            Metadata::read
        };
        let metadata = read(&response, text(&input["issuer"])).map_err(|error| error.kind())?;
        let endpoints: serde_json::Map<String, Value> = ENDPOINTS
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

    fn answer(case: &str, input: &Value) -> Result<Value, &'static str> {
        let kind = case.split('/').next().unwrap();
        match kind {
            "request" => request(input),
            "preview" => preview(input),
            "token" => token(input),
            "refusal" => Ok(refusal(input)),
            "held" => Ok(held(input)),
            "assertion" => assertion(input),
            "pkce" => pkce(input),
            "authorization" => authorization(input),
            "callback" => returned(input),
            "discovery" if case.starts_with("discovery/url/") => discovery_url(input),
            "discovery" if case.starts_with("discovery/read/") => discovery_read(input),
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
                    Err(kind) => json!({ "error": kind }),
                };
                (vector.expect, given)
            },
        )
        .unwrap();
    }
}
