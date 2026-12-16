//! The shared vectors of `vectors/moth/`, run through this crate.
//!
//! # The shape of a vector
//!
//! - `cors/…`: `input` is `{ "cors", "method", "headers" }`: the policy,
//!   the request's method and its headers, each as `[name, value]`, in
//!   order. The policy is `{ "origins", "methods", "headers", "exposed",
//!   "credentials", "max_age" }`, each but `origins` left out where it is
//!   empty, false or none: `origins` is `"*"` for every origin or a list
//!   of them, `methods` the methods let in besides `GET`, `HEAD` and
//!   `POST`, `headers` the headers a page may send besides those every
//!   page may, `exposed` the headers of an answer a page may read besides
//!   those every page may, `credentials` whether a page may send its
//!   cookies, and `max_age` how many seconds a browser may keep an answer
//!   to a preflight. The request is sent to `/`, which answers `GET`,
//!   `POST`, `PUT` and `DELETE` with `200`. `expect` is `{ "ok": {
//!   "status", "headers" } }`, the answer's status and each of its headers
//!   named `access-control-…` or `vary`, by its name, the values of one
//!   name joined by `, `.
//!
//! An error is the kind of the policy that cannot be made: `origin`, an
//! origin that is not one alone, and `credentials`, credentials let in
//! from every origin.
//!
//! Each case holds to the CORS protocol of the Fetch standard: a
//! preflight is an `OPTIONS` with an `Origin` and an
//! `Access-Control-Request-Method`, answered `204` with what is let in and
//! `403` where its origin, its method or a header it asks for is not; any
//! other answer lets a page of an origin let in read it, and varies by
//! `Origin` where the origins are listed.
//!
//! - `upgrade/…`: `input` is `{ "method", "headers", "speaks" }`: the
//!   request's method and its headers, each as `[name, value]`, in order,
//!   and the sub-protocols the route speaks, left out where it speaks none.
//!   The request is sent to `/`, a route of `App::socket` whose handler
//!   answers as speaking the first sub-protocol the client offered that it
//!   speaks, and none where it speaks none of them. `expect` is `{ "ok": {
//!   "status", "kind", "headers" } }`, the answer's status, the kind of
//!   the problem document it holds, left out where it holds none, and each
//!   of its headers named `upgrade`, `connection` or `sec-websocket-…`, by
//!   its name, the values of one name joined by `, `.
//!
//! Each case holds to the handshake of RFC 6455 §4.2: a `GET` whose
//! `Upgrade` names `websocket`, with one `Sec-WebSocket-Version` of `13`,
//! is answered `101` with the `Sec-WebSocket-Accept` its key's digest
//! gives, and `426` with what to ask for where it is none; one whose
//! `Connection` does not name the upgrade, or whose key is not one of
//! sixteen bytes in base64, is answered `400`.
//!
//! - `hosts/…`: the shared suite every host is held to, which the test
//!   host answers here over a store and a clock in memory, and
//!   `tests/hosts.mjs` asks each real host over HTTP. `input` is `{
//!   "exchanges" }`, the requests sent in turn to one application, that of
//!   `lunarlight_moth::conformance`, each `{ "method", "path", "headers",
//!   "body" }`: its headers as `[name, value]`, in order, with a `Host` of
//!   `localhost` where they name none, and its body as text, each of the
//!   two left out where it is empty. `expect` is `{ "ok": [answer] }`, an
//!   answer for each request: `{ "status", "headers" }`, with each of its
//!   headers named `access-control-…`, `vary`, `allow` or `content-type`,
//!   by its name, the values of one name joined by `, `; the `kind` of the
//!   problem document it holds or else its `body` as text; and `"waits":
//!   true` where it says how many whole seconds to wait in a
//!   `Retry-After`, which is left out where it says none. The client of
//!   each request is loopback's, and every request of one case comes from
//!   it.
//!
//! They run with the `socket` feature, which answers a handshake, on as
//! the crate's tests build it.

#![cfg(all(feature = "socket", feature = "limit"))]

#[cfg(test)]
mod runner {
    use std::collections::BTreeMap;
    use std::task::Poll;
    use std::time::Duration;

    use http::{HeaderName, Method, Request, Response};
    use lunarlight_moth::{App, Cors, CorsError, Hold, TestHost, Upgrade, conformance};
    use lunarlight_store::Limiter;
    use lunarlight_testkit::vectors::Vector;
    use lunarlight_testkit::{FakeClock, FakeKv, answered as polled};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    /// A policy as a case writes it.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Policy {
        origins: Json,
        #[serde(default)]
        methods: Vec<String>,
        #[serde(default)]
        headers: Vec<String>,
        #[serde(default)]
        exposed: Vec<String>,
        #[serde(default)]
        credentials: bool,
        max_age: Option<u64>,
    }

    /// A request as a case writes it.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Crossed {
        cors: Policy,
        method: String,
        headers: Vec<(String, String)>,
    }

    /// Each of `names` as a header's name.
    fn names(names: &[String]) -> Vec<HeaderName> {
        names
            .iter()
            .map(|name| HeaderName::from_bytes(name.as_bytes()).unwrap())
            .collect()
    }

    /// The policy `policy` writes.
    fn policy(policy: &Policy) -> Result<Cors, CorsError> {
        let cors = match &policy.origins {
            Json::String(any) if any == "*" => Cors::any(),
            Json::Array(origins) => {
                Cors::origins(origins.iter().map(|origin| origin.as_str().unwrap()))?
            }
            other => panic!("no origins: {other}"),
        };
        let methods = policy
            .methods
            .iter()
            .map(|method| Method::from_bytes(method.as_bytes()).unwrap());
        let mut cors = cors
            .methods(methods)
            .headers(names(&policy.headers))
            .exposed(names(&policy.exposed));
        if policy.credentials {
            cors = cors.credentials()?;
        }
        if let Some(seconds) = policy.max_age {
            cors = cors.max_age(Duration::from_secs(seconds));
        }
        Ok(cors)
    }

    /// A handshake as a case writes it.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Shaken {
        method: String,
        headers: Vec<(String, String)>,
        #[serde(default)]
        speaks: Vec<String>,
    }

    /// The answer of `app` to a request of `method` for `/` with `headers`.
    fn answered<K: Hold>(
        app: &App<(), K>,
        method: &str,
        headers: &[(String, String)],
    ) -> Response<Vec<u8>> {
        let mut request = Request::builder()
            .method(Method::from_bytes(method.as_bytes()).unwrap())
            .uri("/");
        for (name, value) in headers {
            request = request.header(name, value);
        }
        let request = request.body(Vec::new()).unwrap();
        let Poll::Ready(response) = lunarlight_port::poll_once(app.answer(request)) else {
            panic!("an application whose handlers answer at once answers when first polled");
        };
        response
    }

    /// The headers of `response` that `kept` keeps, by name, the values of
    /// one name joined by `, `.
    fn headers(response: &Response<Vec<u8>>, kept: impl Fn(&str) -> bool) -> Json {
        let mut headers: BTreeMap<String, Vec<&str>> = BTreeMap::new();
        for (name, value) in response.headers() {
            if kept(name.as_str()) {
                headers
                    .entry(name.as_str().to_owned())
                    .or_default()
                    .push(value.to_str().unwrap());
            }
        }
        let headers: BTreeMap<String, String> = headers
            .into_iter()
            .map(|(name, values)| (name, values.join(", ")))
            .collect();
        json!(headers)
    }

    fn upgraded(input: Json) -> Json {
        let shaken: Shaken = serde_json::from_value(input).unwrap();
        let speaks = shaken.speaks;
        let app = App::new(())
            .socket("/", move |upgrade: Upgrade| {
                let spoken: Vec<&str> = speaks.iter().map(String::as_str).collect();
                let upgraded = upgrade.speaking(&spoken).on(|_| async {});
                async move { upgraded }
            })
            .unwrap();
        let response = answered(&app, &shaken.method, &shaken.headers);
        let kept = |name: &str| {
            name == "upgrade" || name == "connection" || name.starts_with("sec-websocket-")
        };
        let mut answer = json!({
            "status": response.status().as_u16(),
            "headers": headers(&response, kept),
        });
        if let Ok(document) = serde_json::from_slice::<Json>(response.body()) {
            answer["kind"] = document["kind"].clone();
        }
        json!({ "ok": answer })
    }

    fn crossed(input: Json) -> Json {
        let crossed: Crossed = serde_json::from_value(input).unwrap();
        let cors = match policy(&crossed.cors) {
            Ok(cors) => cors,
            Err(error) => return json!({ "error": error.kind() }),
        };
        let ok = || async { "ok" };
        let app = App::new(())
            .cors(cors)
            .get("/", ok)
            .and_then(|app| app.post("/", ok))
            .and_then(|app| app.put("/", ok))
            .and_then(|app| app.delete("/", ok))
            .unwrap();
        let response = answered(&app, &crossed.method, &crossed.headers);
        let kept = |name: &str| name.starts_with("access-control-") || name == "vary";
        json!({ "ok": { "status": response.status().as_u16(), "headers": headers(&response, kept) } })
    }

    /// A request of the shared suite as a case writes it.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Exchange {
        method: String,
        path: String,
        #[serde(default)]
        headers: Vec<(String, String)>,
        #[serde(default)]
        body: String,
    }

    /// The requests of a case of the shared suite.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Exchanges {
        exchanges: Vec<Exchange>,
    }

    /// What the shared suite reads of an answer, as its runner in
    /// `tests/hosts.mjs` reads it of each real host's.
    fn read(response: &Response<Vec<u8>>) -> Json {
        let kept = |name: &str| {
            name.starts_with("access-control-") || matches!(name, "vary" | "allow" | "content-type")
        };
        let mut answer = json!({
            "status": response.status().as_u16(),
            "headers": headers(response, kept),
        });
        let problem = response
            .headers()
            .get("content-type")
            .is_some_and(|kind| kind == "application/problem+json");
        if problem {
            let document: Json = serde_json::from_slice(response.body()).unwrap();
            answer["kind"] = document["kind"].clone();
        } else {
            answer["body"] = json!(String::from_utf8(response.body().clone()).unwrap());
        }
        let waits = response
            .headers()
            .get("retry-after")
            .and_then(|wait| wait.to_str().ok());
        if let Some(wait) = waits {
            answer["waits"] = json!(wait.parse::<u64>().is_ok_and(|seconds| seconds > 0));
        }
        answer
    }

    fn hosted(input: Json) -> Json {
        let exchanges: Exchanges = serde_json::from_value(input).unwrap();
        let limiter = Limiter::new(
            FakeKv::default(),
            FakeClock::default(),
            vec!["limits".to_owned()],
        );
        let app = conformance::application(limiter).unwrap();
        let host = polled(TestHost::start(app)).unwrap().unwrap();
        let answers: Vec<Json> = exchanges
            .exchanges
            .into_iter()
            .map(|exchange| {
                let mut request = Request::builder()
                    .method(Method::from_bytes(exchange.method.as_bytes()).unwrap())
                    .uri(exchange.path);
                if !exchange
                    .headers
                    .iter()
                    .any(|(name, _)| name.eq_ignore_ascii_case("host"))
                {
                    request = request.header("host", "localhost");
                }
                for (name, value) in &exchange.headers {
                    request = request.header(name, value);
                }
                let request = request.body(exchange.body.into_bytes()).unwrap();
                read(&polled(host.answer(request)).unwrap())
            })
            .collect();
        json!({ "ok": answers })
    }

    fn answer(case: &str, input: Json) -> Json {
        match case.split('/').next() {
            Some("cors") => crossed(input),
            Some("hosts") => hosted(input),
            Some("upgrade") => upgraded(input),
            _ => panic!("{case}: no such kind of case"),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/moth"),
            "moth",
            |vector: Vector| {
                let answer = answer(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
