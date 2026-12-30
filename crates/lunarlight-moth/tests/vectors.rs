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
//! - `hosts/…`: the shared suite every host is held to, which the test host
//!   answers here over a store and a clock in memory, and `tests/hosts.mjs`
//!   asks each real host over HTTP. `input` is `{ "exchanges", "needs" }`,
//!   the requests sent in turn to one application, that of
//!   `lunarlight_moth::conformance`, each `{ "method", "path", "headers",
//!   "body", "reads" }`: its headers as `[name, value]`, in order, with a
//!   `Host` of `localhost` where they name none, its body as text, and the
//!   names of the headers read of its answer beside the ones always read,
//!   each of the three left out where it is empty. `needs` is left out but
//!   for `unwinding`, a case asked only of a host whose process outlives a
//!   panic, `packing`, one asked only of a host whose platform does not pack
//!   answers itself, `streaming`, one asked only of a host that reads a body
//!   and sends an answer piece by piece, `files`, one asked only of a
//!   host whose application serves a directory below `/files`, which
//!   `lunarlight-moth-files` adds and whose own runner answers,
//!   `client`, one asked only of a host that is told the address a request
//!   came from, `no-client`, one asked only of a host that is not, and
//!   `leaving`, one asked only of a host that lets go of a client which
//!   takes nothing of its answer. A request of such a client is `"untaken":
//!   true`, and its answer is `"left": true` where the host let go of it at
//!   the time of `Limits::writing` and it was sent no whole body. The test
//!   host has no connection a client could leave full, so `tests/hosts.mjs`
//!   alone asks those of `hosts/untaken/`. `expect` is `{ "ok": [answer] }`, an answer for
//!   each request: `{ "status", "headers" }`, with each of its headers
//!   named `access-control-…`, `vary`, `allow` or `content-type`, and of
//!   those the request `reads`, by its name, the values of one name joined
//!   by `, `, and the nonce its `content-security-policy` names written
//!   `drawn` there and in its body; the `kind` of the problem document it
//!   holds or else its `body` as text, read out of gzip where it was
//!   packed; and `"waits": true` where it says how many whole seconds to
//!   wait in a `Retry-After`, which is left out where it says none. The
//!   client of each request is loopback's, and every request of one case
//!   comes from it. The test host answers every case but those of `client` a
//!   second time with no client beside its requests, as a host that is told
//!   none does, and a host of an application's own, `tests/own/`, answers each
//!   alike over plain values.
//!
//! - `audit/…`: `input` is `{ "actor", "action", "target", "at", "drawn"
//!   }`: what `Audit::record` is handed, the instant the clock reads, in
//!   RFC 3339, and the random bytes the key's suffix is drawn from, in
//!   hexadecimal. The log's prefix is `audit`. `expect` is `{ "ok": {
//!   "key", "value" } }`, the parts of the key the entry is kept under
//!   below the prefix, its instant and its suffix, and the bytes it is kept
//!   as, as text. An error is the kind of the entry that is not written:
//!   `empty`, `too_long` or `control`, each with the `field` it is about,
//!   and `clock`, an instant before the Unix epoch.
//!
//! An entry's instant is twenty decimal digits of nanoseconds since the
//! Unix epoch, and its suffix the drawn bytes in lowercase hexadecimal.
//! Its bytes are the JSON object `{"actor","action","target","at"}`, in
//! that order, each a string quoted as `JSON.stringify` quotes it, `at`
//! the instant, with no space.
//!
//! They run with the `socket` feature, which answers a handshake, and the
//! `audit` feature, which keeps the log, on as the crate's tests build
//! them.

#![cfg(all(
    feature = "audit",
    feature = "compression",
    feature = "idempotency",
    feature = "limit",
    feature = "socket"
))]

#[cfg(test)]
mod own;

#[cfg(test)]
mod runner {
    use std::collections::{BTreeMap, VecDeque};
    use std::net::{IpAddr, Ipv4Addr};
    use std::sync::Arc;
    use std::task::{Context, Poll};
    use std::time::Duration;

    use http::{HeaderName, Method, Request, Response};
    use lunarlight_clock::Timer;
    use lunarlight_moth::{
        App, Audit, BodySource, Cors, CorsError, Hold, Peer, RouteError, TestHost, Then, Unread,
        Upgrade, conformance,
    };
    use lunarlight_store::{Kv as _, Limiter, Once};
    use lunarlight_testkit::vectors::{Vector, unhex};
    use lunarlight_testkit::{FakeKv, FakeRandom, StoppedClock, answered as polled};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    use super::own;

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
        #[serde(default)]
        reads: Vec<String>,
    }

    /// The requests of a case of the shared suite.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Exchanges {
        exchanges: Vec<Exchange>,
        needs: Option<String>,
    }

    /// What the shared suite reads of an answer, as its runner in
    /// `tests/hosts.mjs` reads it of each real host's.
    fn read(response: &Response<Vec<u8>>, reads: &[String]) -> Json {
        let kept = |name: &str| {
            name.starts_with("access-control-")
                || matches!(name, "vary" | "allow" | "content-type")
                || reads.iter().any(|read| read == name)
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
            answer["body"] = json!(String::from_utf8(unpacked(response)).unwrap());
        }
        let waits = response
            .headers()
            .get("retry-after")
            .and_then(|wait| wait.to_str().ok());
        if let Some(wait) = waits {
            answer["waits"] = json!(wait.parse::<u64>().is_ok_and(|seconds| seconds > 0));
        }
        let policy = answer["headers"]["content-security-policy"].as_str();
        if let Some(nonce) = policy.and_then(nonce).map(str::to_owned) {
            return serde_json::from_str(&answer.to_string().replace(&nonce, "drawn")).unwrap();
        }
        answer
    }

    /// The bytes `response` holds, read out of gzip where they were packed. A
    /// `HEAD` is told how they are packed, and sent none.
    fn unpacked(response: &Response<Vec<u8>>) -> Vec<u8> {
        let body = response.body();
        if response.headers().contains_key("content-encoding") && !body.is_empty() {
            return lunarlight_gzip::read(body, lunarlight_gzip::Limits::new()).unwrap();
        }
        body.clone()
    }

    /// The nonce `policy` names, sixteen bytes in base64, where it names
    /// one.
    fn nonce(policy: &str) -> Option<&str> {
        let (_, named) = policy.split_once("'nonce-")?;
        let (nonce, _) = named.split_once('\'')?;
        (nonce.len() == 24).then_some(nonce)
    }

    /// What the test host answers a case of the shared suite, told where its
    /// requests come from or, where the case is of a host that is not, told
    /// nothing. A case that needs neither is answered alike by both.
    fn hosted(input: Json) -> Json {
        let exchanges: Exchanges = serde_json::from_value(input).unwrap();
        let here = Some(Peer::new(IpAddr::V4(Ipv4Addr::LOCALHOST)));
        match exchanges.needs.as_deref() {
            Some("client") => {
                let told = asked(&exchanges, here);
                assert_ne!(asked(&exchanges, None), told, "it needs no client");
                told
            }
            Some("no-client") => asked(&exchanges, None),
            needs => {
                // The test host unwinds and packs, so it is asked these too.
                let known = ["unwinding", "packing", "streaming"];
                assert!(
                    needs.is_none_or(|needs| known.contains(&needs)),
                    "{needs:?}"
                );
                let told = asked(&exchanges, here);
                assert_eq!(asked(&exchanges, None), told, "with no client's address");
                told
            }
        }
    }

    /// What the test host answers the requests of `exchanges`, each from
    /// `peer`, once a host of an application's own answered them alike.
    fn asked(exchanges: &Exchanges, peer: Option<Peer>) -> Json {
        let app = served().unwrap();
        let host = polled(TestHost::start(app)).unwrap().unwrap().peer(peer);
        let answers: Vec<Json> = exchanges
            .exchanges
            .iter()
            .map(|exchange| {
                let mut request = Request::builder()
                    .method(Method::from_bytes(exchange.method.as_bytes()).unwrap())
                    .uri(&exchange.path);
                for (name, value) in &exchange.sent() {
                    request = request.header(name, value);
                }
                let request = request.body(exchange.body.clone().into_bytes()).unwrap();
                read(&polled(host.answer(request)).unwrap(), &exchange.reads)
            })
            .collect();
        let owned = owned(exchanges, peer);
        assert_eq!(owned, answers, "a host of an application's own");
        json!({ "ok": answers })
    }

    impl Exchange {
        /// Its headers, a `Host` of `localhost` first where they name none.
        fn sent(&self) -> Vec<(String, String)> {
            let mut headers = self.headers.clone();
            let named = |(name, _): &(String, String)| name.eq_ignore_ascii_case("host");
            if !headers.iter().any(named) {
                headers.insert(0, ("host".to_owned(), "localhost".to_owned()));
            }
            headers
        }
    }

    /// The suite's application, over a store and a clock in memory.
    fn served() -> Result<App<()>, RouteError> {
        let limiter = Limiter::new(
            FakeKv::default(),
            StoppedClock::default(),
            vec!["limits".to_owned()],
        );
        let once = Once::new(
            FakeKv::default(),
            StoppedClock::default(),
            FakeRandom::seeded(2),
            vec!["receipts".to_owned()],
        );
        let app = conformance::streaming(conformance::application(limiter, once)?)?;
        let app = conformance::later(app)?;
        Ok(app.random(FakeRandom::seeded(1)))
    }

    /// What the host of `tests/own/` answers the requests of `exchanges`, each
    /// from the address of `peer`, handed over as Fetch hands one over.
    fn owned(exchanges: &Exchanges, peer: Option<Peer>) -> Vec<Json> {
        let app = polled(own::started(served())).unwrap().unwrap();
        exchanges
            .exchanges
            .iter()
            .map(|exchange| {
                let headers = exchange.sent();
                let host = headers
                    .iter()
                    .find(|(name, _)| name.eq_ignore_ascii_case("host"));
                let (_, host) = host.unwrap();
                let body = exchange.body.as_bytes().chunks(3).map(<[u8]>::to_vec);
                let asked = own::Asked {
                    method: exchange.method.clone(),
                    url: format!("http://{host}{}", exchange.path),
                    headers,
                    address: peer.map(Peer::address),
                    body: Box::new(Handed(body.collect())),
                };
                let (sent, pieces) = polled(own::answer(&app, asked, Unending)).unwrap();
                let mut body = Whole(sent.body.clone().unwrap_or_default());
                if let Some(pieces) = pieces {
                    let whole = own::written(pieces, Unending, &mut body);
                    assert!(polled(whole).unwrap(), "{} broke off", exchange.path);
                }
                if let Some(after) = app.afterwards(Then::Stops) {
                    polled(after).unwrap();
                }
                let mut response = Response::builder().status(sent.status);
                for (name, value) in sent.texts() {
                    response = response.header(name, value);
                }
                let response = response.body(body.0).unwrap();
                if exchange.method == "HEAD" {
                    let length = response.headers().get("content-length");
                    assert_eq!(length, None, "{}", exchange.path);
                }
                read(&response, &exchange.reads)
            })
            .collect()
    }

    /// The status and the kind the host of `tests/own/` answers a body of
    /// `body` with, within the time of `timer`.
    fn unread(body: impl BodySource, timer: impl Timer + Clone + Send + 'static) -> (u16, String) {
        let app = polled(own::started(served())).unwrap().unwrap();
        let asked = own::Asked {
            method: "POST".to_owned(),
            url: "http://localhost/echo".to_owned(),
            headers: Vec::new(),
            address: None,
            body: Box::new(body),
        };
        let (sent, _) = polled(own::answer(&app, asked, timer)).unwrap();
        let problem: Json = serde_json::from_slice(&sent.body.unwrap()).unwrap();
        (sent.status, problem["kind"].as_str().unwrap().to_owned())
    }

    #[test]
    fn a_host_of_one_s_own_hands_over_a_body_that_did_not_arrive_as_unread() {
        let broken = Unfinished(Some(Unread::Broken));
        assert_eq!(unread(broken, Unending), (400, "broken".to_owned()));
        let late = Unfinished(None);
        assert_eq!(unread(late, Ended), (408, "late".to_owned()));
    }

    #[test]
    fn a_host_of_one_s_own_says_an_answer_its_client_did_not_take_is_not_whole() {
        let app = polled(own::started(served())).unwrap().unwrap();
        let asked = own::Asked {
            method: "GET".to_owned(),
            url: "http://localhost/numbers".to_owned(),
            headers: Vec::new(),
            address: None,
            body: Box::new(Handed(VecDeque::new())),
        };
        let (_, pieces) = polled(own::answer(&app, asked, Unending)).unwrap();
        let mut gone = Gone;
        let sent = own::written(pieces.unwrap(), Unending, &mut gone);
        assert!(!polled(sent).unwrap());
    }

    /// A body that breaks off as it says, or that sends nothing.
    struct Unfinished(Option<Unread>);

    impl BodySource for Unfinished {
        fn poll_piece(&mut self, _: &mut Context<'_>) -> Poll<Option<Result<Vec<u8>, Unread>>> {
            self.0
                .map_or(Poll::Pending, |unread| Poll::Ready(Some(Err(unread))))
        }
    }

    /// A client that went.
    struct Gone;

    impl own::Client for Gone {
        fn write(&mut self, _: Vec<u8>) -> impl Future<Output = bool> {
            std::future::ready(false)
        }
    }

    /// A timer whose every wait is over.
    #[derive(Clone)]
    struct Ended;

    impl Timer for Ended {
        fn sleep(&self, _: Duration) -> impl Future<Output = ()> + Send {
            std::future::ready(())
        }
    }

    /// A body handed over a piece at a time.
    struct Handed(VecDeque<Vec<u8>>);

    impl BodySource for Handed {
        fn poll_piece(&mut self, _: &mut Context<'_>) -> Poll<Option<Result<Vec<u8>, Unread>>> {
            Poll::Ready(self.0.pop_front().map(Ok))
        }
    }

    /// A client that takes all it is sent.
    struct Whole(Vec<u8>);

    impl own::Client for Whole {
        fn write(&mut self, piece: Vec<u8>) -> impl Future<Output = bool> {
            self.0.extend(piece);
            std::future::ready(true)
        }
    }

    /// A timer no wait of which ends.
    #[derive(Clone)]
    struct Unending;

    impl Timer for Unending {
        fn sleep(&self, _: Duration) -> impl Future<Output = ()> + Send {
            std::future::pending()
        }
    }

    /// An entry as a case writes it.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Recorded {
        actor: String,
        action: String,
        target: String,
        at: String,
        drawn: String,
    }

    fn audited(input: Json) -> Json {
        let recorded: Recorded = serde_json::from_value(input).unwrap();
        let drawn = unhex(&recorded.drawn).unwrap();
        let kv = Arc::new(FakeKv::default());
        let clock = StoppedClock::at(recorded.at.parse().unwrap());
        let audit = Audit::new("audit", Arc::clone(&kv), clock, FakeRandom::of(drawn));
        let entry = audit.record(&recorded.actor, &recorded.action, &recorded.target);
        match polled(entry).unwrap() {
            Ok(_) => {
                let pairs = polled(kv.list(&[])).unwrap().unwrap();
                let [pair] = pairs.as_slice() else {
                    panic!("one entry is kept, and {} are", pairs.len());
                };
                json!({ "ok": {
                    "key": pair.key[1..],
                    "value": String::from_utf8(pair.value.clone()).unwrap(),
                } })
            }
            Err(error) => match error.field() {
                Some(field) => json!({ "error": error.kind(), "field": field.name() }),
                None => json!({ "error": error.kind() }),
            },
        }
    }

    fn answer(case: &str, input: Json) -> Json {
        match case.split('/').next() {
            Some("audit") => audited(input),
            Some("cors") => crossed(input),
            Some("hosts") => hosted(input),
            Some("upgrade") => upgraded(input),
            _ => panic!("{case}: no such kind of case"),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        // The directory of `hosts/files/` is a feature crate's, which answers
        // its cases itself, and a client of `hosts/untaken/` needs a connection
        // to take nothing from, which a real host has.
        let elsewhere = ["hosts/files/", "hosts/untaken/"];
        lunarlight_testkit::vectors::answer_vectors_with(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/moth"),
            "moth",
            |case, text| {
                let here = !elsewhere.iter().any(|cases| case.starts_with(cases));
                here.then_some(text)
            },
            |vector: Vector| {
                let answer = answer(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
