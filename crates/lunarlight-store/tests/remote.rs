//! A database reached over HTTP: the client half asking the server half
//! in this process, through an `Http` that hands each request to the
//! server's `answer`, over a database that answers what each test scripted.
//!
//! What a request and an answer are written as is held by the unit tests of
//! `remote`; here each half is held to the other, and to a stranger.

#![cfg(feature = "remote")]

#[cfg(test)]
mod remote {
    use std::future::Future;
    use std::sync::Mutex;
    use std::time::Duration;

    use jiff::Timestamp;
    use lunarlight_crypto_rustcrypto::RustCrypto;
    use lunarlight_encoding::encode_base64;
    use lunarlight_http::{Headers, Http, HttpError, Method, Request, Response, UnansweredKind};
    use lunarlight_secret::{Secret, SecretText};
    use lunarlight_store::remote::{Bounds, Catalog, Client, Server, Shared, Terms};
    use lunarlight_store::{Answer, Dialect, FailedKind, Said, Sql, Statement, StoreError, Value};
    use lunarlight_testkit::{
        FakeClock, FakeRandom, FakeSeen, ScriptedHttp, ScriptedSql, answered,
    };
    use lunarlight_webhook::vendors::STANDARD_WEBHOOKS;
    use lunarlight_webhook::{Key, Outgoing, SeenError, SendingKey, sign};

    const URL: &str = "https://db.example/sql";
    const ADD: &str = "INSERT INTO notes (id, body) VALUES (?1, ?2)";
    const ALL: &str = "SELECT id, body FROM notes";
    const DROP: &str = "DROP TABLE notes";

    type Remote<'d> = Server<&'d ScriptedSql, RustCrypto<()>, FakeClock, &'d FakeSeen>;
    type Asking<H> = Client<H, RustCrypto<()>, FakeRandom, FakeClock>;

    fn done<F: Future>(future: F) -> F::Output {
        answered(future).unwrap()
    }

    /// The key drawn as `seed`, made here so that no key is written out in
    /// this source.
    fn key(seed: u8) -> Secret<String> {
        Secret::new(format!("whsec_{}", encode_base64(&[seed; 32])))
    }

    fn catalog() -> Catalog {
        Catalog::new(Dialect::Sqlite)
            .change("notes.add", ADD)
            .unwrap()
            .query("notes.all", ALL)
            .unwrap()
    }

    fn terms(seed: u8) -> Terms {
        Terms::new(catalog(), Shared::new(key(seed)).unwrap())
    }

    fn clock() -> FakeClock {
        FakeClock::at(Timestamp::from_second(1_800_000_000).unwrap())
    }

    fn server<'d>(
        sql: &'d ScriptedSql,
        seen: &'d FakeSeen,
        terms: Terms,
        clock: &FakeClock,
    ) -> Remote<'d> {
        let verifier = RustCrypto::verifying();
        Server::new(sql, terms, verifier, clock.clone(), seen).unwrap()
    }

    fn client<H: Http>(http: H, terms: Terms, clock: &FakeClock) -> Asking<H> {
        let (verifier, random) = (RustCrypto::verifying(), FakeRandom::seeded(7));
        Client::new(URL, terms, http, verifier, random, clock.clone()).unwrap()
    }

    /// An `Http` that hands each request to `server`, keeps each request and
    /// the status it was answered with, and reads each answer within what
    /// the request reads, as a client does.
    struct Loop<'s, 'd> {
        server: &'s Remote<'d>,
        sent: Mutex<Vec<(Request, u16)>>,
    }

    impl<'s, 'd> Loop<'s, 'd> {
        fn to(server: &'s Remote<'d>) -> Self {
            Self {
                server,
                sent: Mutex::new(Vec::new()),
            }
        }

        fn statuses(&self) -> Vec<u16> {
            let sent = self.sent.lock().unwrap();
            sent.iter().map(|(_, status)| *status).collect()
        }

        fn requests(&self) -> Vec<Request> {
            let sent = self.sent.lock().unwrap();
            sent.iter().map(|(request, _)| request.clone()).collect()
        }
    }

    impl Http for Loop<'_, '_> {
        async fn send(&self, request: Request) -> Result<Response, HttpError> {
            let (method, headers, body) = (request.method, &request.headers, &request.body);
            let response = self.server.answer(method, headers, body).await;
            let response = response.within(request.reads());
            self.sent.lock().unwrap().push((request, response.status));
            Ok(response)
        }
    }

    /// An `Http` that answers each request with what `answer` makes of it.
    struct Answering<F>(F);

    impl<F: Fn(&Request) -> Response + Sync> Http for Answering<F> {
        async fn send(&self, request: Request) -> Result<Response, HttpError> {
            Ok((self.0)(&request))
        }
    }

    /// `body`, answered with `status` and signed under `key` for the
    /// request `request` as the server signs an answer.
    fn signed(request: &Request, status: u16, body: &str, key: &Secret<String>) -> Response {
        let id = request.headers.get("webhook-id").unwrap().expose();
        let at = Timestamp::from_second(1_800_000_000).unwrap();
        let outgoing = Outgoing::new(body.as_bytes(), at).id(&id);
        let key = Key::new(key.clone());
        let shared = SendingKey::Shared(&key);
        // A shared key is signed with by the HMAC of the scheme's own crate,
        // and the signer is not asked.
        let signer = RustCrypto::new(FakeRandom::seeded(0));
        let signed = done(sign(&signer, &STANDARD_WEBHOOKS, shared, &outgoing));
        let headers = Headers::received(signed.unwrap().headers().iter().cloned());
        Response::new(status, headers, body)
    }

    fn add(id: i64, body: &str) -> Statement {
        Statement::change(ADD, vec![Value::Integer(id), Value::from(body)])
    }

    fn all() -> Statement {
        Statement::query(ALL, vec![])
    }

    fn reason(error: &StoreError, failed: FailedKind) -> String {
        assert_eq!(error.failed(), failed, "{error:?}");
        error.reason().to_owned()
    }

    #[test]
    fn a_transaction_is_run_by_the_host_that_holds_the_database() {
        let clock = clock();
        let row = vec![Value::Integer(1), Value::from("hi")];
        let sql = ScriptedSql::new(Dialect::Sqlite).answering([
            (ADD, Answer::changed(1)),
            (ALL, Answer::named(["id", "body"], vec![row.clone()])),
        ]);
        let seen = FakeSeen::new(&clock);
        let server = server(&sql, &seen, terms(1), &clock);
        assert_eq!(server.terms().catalog(), &catalog());
        let http = Loop::to(&server);
        let client = client(&http, terms(1), &clock);
        assert_eq!(client.dialect(), Dialect::Sqlite);
        assert_eq!(client.terms().most(), Bounds::new());
        let answers = done(client.transaction(vec![add(1, "hi"), all()])).unwrap();
        let rows = Answer::named(["id", "body"], vec![row]);
        assert_eq!(answers, [Answer::changed(1), rows]);
        assert_eq!(http.statuses(), [200]);
        // The host ran its own texts, with the values the client bound.
        assert_eq!(sql.sent(), [vec![add(1, "hi"), all()]]);
        sql.finish().unwrap();
        // No SQL crossed, and the values went sealed.
        let request = &http.requests()[0];
        assert!(!String::from_utf8_lossy(&request.body).contains("INSERT"));
        assert!(request.sealed);
        assert_eq!(request.method, Method::Post);
        let names: Vec<&str> = request
            .headers
            .iter()
            .map(|(name, _)| name.as_str())
            .collect();
        let signature = ["webhook-id", "webhook-timestamp", "webhook-signature"];
        assert_eq!(names[0], "content-type");
        for name in signature {
            assert!(names.contains(&name), "{names:?}");
        }
        // Nothing is asked of no statement.
        assert_eq!(done(client.transaction(Vec::new())), Ok(Vec::new()));
        assert_eq!(http.statuses().len(), 1);
    }

    #[test]
    fn what_the_catalog_does_not_hold_is_refused_before_anything_is_sent() {
        let clock = clock();
        let http = ScriptedHttp::default();
        let narrow = terms(1).bounds(Bounds::new().statements(2).values(1).request_bytes(200));
        let client = client(&http, narrow, &clock);
        let ask = |statements| done(client.transaction(statements)).unwrap_err();
        let dropped = ask(vec![all(), Statement::change(DROP, vec![])]);
        let why = "statement 2: the remote database's catalog allows no statement written so";
        assert_eq!(reason(&dropped, FailedKind::Refused), why);
        // A text the catalog holds, asked for what it changes, is another.
        let changed = ask(vec![Statement::change(ALL, vec![])]);
        assert!(reason(&changed, FailedKind::Refused).starts_with("statement 1: "));
        let more = ask(vec![add(1, "two values")]);
        assert!(reason(&more, FailedKind::Refused).contains("more values"));
        let one = terms(1).bounds(Bounds::new().request_bytes(200));
        let client = Client::new(
            URL,
            one,
            &http,
            RustCrypto::verifying(),
            FakeRandom::seeded(1),
            clock.clone(),
        )
        .unwrap();
        let few = done(client.transaction(vec![Statement::change(ADD, vec![Value::Null])]));
        let why = "statement 1: it is handed 1 values for its 2 parameters";
        assert_eq!(reason(&few.unwrap_err(), FailedKind::Refused), why);
        let long = done(client.transaction(vec![add(1, &"a".repeat(200))]));
        assert!(reason(&long.unwrap_err(), FailedKind::Refused).contains("longer"));
        let many = ask(vec![all(), all(), all()]);
        assert!(reason(&many, FailedKind::Refused).contains("more statements"));
        http.finish().unwrap();
    }

    #[test]
    fn the_databases_refusal_crosses_with_its_kind_and_its_codes() {
        let clock = clock();
        let said = Said::new("UNIQUE constraint failed: notes.id, which held 1")
            .with_sqlite_code(1555)
            .with_constraint("notes.id");
        let failed = StoreError::refused("statement 1: a note of that id is kept").with_said(said);
        let sql = ScriptedSql::new(Dialect::Sqlite).failing([ADD], failed);
        let seen = FakeSeen::new(&clock);
        let server = server(&sql, &seen, terms(1), &clock);
        let http = Loop::to(&server);
        let client = client(&http, terms(1), &clock);
        let error = done(client.transaction(vec![add(1, "hi")])).unwrap_err();
        let why = "statement 1: a note of that id is kept";
        assert_eq!(reason(&error, FailedKind::Refused), why);
        let said = error.said().unwrap();
        assert_eq!(
            (said.sqlite_code(), said.constraint()),
            (Some(1555), Some("notes.id"))
        );
        assert!(!said.message().expose().contains("held 1"));
        assert_eq!(http.statuses(), [422]);
    }

    #[test]
    fn each_kind_of_failure_is_answered_with_a_status_of_its_own() {
        let clock = clock();
        let failures = [
            (StoreError::refused("r"), 422),
            (StoreError::foreign("f"), 422),
            (StoreError::unavailable("u"), 503),
            (StoreError::standby("s"), 503),
            (StoreError::unaddressed("a"), 500),
        ];
        for (failed, status) in failures {
            let sql = ScriptedSql::new(Dialect::Sqlite).failing([ALL], failed.clone());
            let seen = FakeSeen::new(&clock);
            let server = server(&sql, &seen, terms(1), &clock);
            let http = Loop::to(&server);
            let error = done(client(&http, terms(1), &clock).transaction(vec![all()]));
            assert_eq!(error.unwrap_err(), failed);
            assert_eq!(http.statuses(), [status]);
        }
    }

    #[test]
    fn a_request_under_another_key_runs_nothing_and_is_told_so() {
        let clock = clock();
        let sql = ScriptedSql::new(Dialect::Sqlite);
        let seen = FakeSeen::new(&clock);
        let server = server(&sql, &seen, terms(1), &clock);
        let http = Loop::to(&server);
        let error = done(client(&http, terms(2), &clock).transaction(vec![all()])).unwrap_err();
        assert!(reason(&error, FailedKind::Refused).contains("status 401"));
        assert_eq!(http.statuses(), [401]);
        sql.finish().unwrap();
    }

    #[test]
    fn a_key_is_replaced_with_no_request_refused() {
        let clock = clock();
        let sql = ScriptedSql::new(Dialect::Sqlite)
            .answering([(ALL, Answer::rows(vec![]))])
            .answering([(ALL, Answer::rows(vec![]))]);
        let seen = FakeSeen::new(&clock);
        // The server takes the new key and still signs with the old; the
        // client signs with the new and still takes the old.
        let both = |signing, also| {
            let shared = Shared::new(key(signing)).unwrap().also(key(also)).unwrap();
            Terms::new(catalog(), shared)
        };
        let server = server(&sql, &seen, both(1, 2), &clock);
        let http = Loop::to(&server);
        let client = client(&http, both(2, 1), &clock);
        assert!(done(client.transaction(vec![all()])).is_ok());
        assert!(done(client.transaction(vec![all()])).is_ok());
        assert_eq!(http.statuses(), [200, 200]);
    }

    #[test]
    fn a_request_is_taken_once_and_within_a_minute() {
        let clock = clock();
        let sql = ScriptedSql::new(Dialect::Sqlite).answering([(ALL, Answer::rows(vec![]))]);
        let seen = FakeSeen::new(&clock);
        let server = server(&sql, &seen, terms(1), &clock);
        let http = Loop::to(&server);
        assert!(done(client(&http, terms(1), &clock).transaction(vec![all()])).is_ok());
        let request = &http.requests()[0];
        let again = |server: &Remote<'_>| {
            let (method, headers, body) = (request.method, &request.headers, &request.body);
            done(server.answer(method, headers, body)).status
        };
        assert_eq!(again(&server), 401);
        // A server that took none, as another process does that shares no
        // store of what it took, takes it within a minute and not after.
        let fresh = ScriptedSql::new(Dialect::Sqlite).answering([(ALL, Answer::rows(vec![]))]);
        let other = FakeSeen::new(&clock);
        clock.advance(Duration::from_secs(60));
        assert_eq!(again(&server_of(&fresh, &other, &clock)), 200);
        clock.advance(Duration::from_secs(1));
        let late = ScriptedSql::new(Dialect::Sqlite);
        let unseen = FakeSeen::new(&clock);
        assert_eq!(again(&server_of(&late, &unseen, &clock)), 401);
        late.finish().unwrap();
        sql.finish().unwrap();
        fresh.finish().unwrap();
    }

    fn server_of<'d>(sql: &'d ScriptedSql, seen: &'d FakeSeen, clock: &FakeClock) -> Remote<'d> {
        server(sql, seen, terms(1), clock)
    }

    #[test]
    fn a_request_the_server_does_not_read_is_answered_before_its_signature() {
        let clock = clock();
        let sql = ScriptedSql::new(Dialect::Sqlite);
        let seen = FakeSeen::new(&clock);
        let narrow = terms(1).bounds(Bounds::new().request_bytes(10));
        let server = server(&sql, &seen, narrow, &clock);
        let got = done(server.answer(Method::Get, &Headers::new(), b""));
        assert_eq!(got.status, 405);
        assert_eq!(
            got.headers
                .get("allow")
                .map(|allow| allow.expose().to_string()),
            Some("POST".to_owned())
        );
        let long = done(server.answer(Method::Post, &Headers::new(), &[b'{'; 11]));
        assert_eq!(long.status, 413);
        let unsigned = done(server.answer(Method::Post, &Headers::new(), b"{}"));
        assert_eq!(unsigned.status, 401);
        sql.finish().unwrap();
    }

    #[test]
    fn what_the_server_answers_before_it_reads_a_request_is_a_refusal() {
        let clock = clock();
        let sql = ScriptedSql::new(Dialect::Sqlite);
        let seen = FakeSeen::new(&clock);
        let narrow = terms(1).bounds(Bounds::new().request_bytes(50));
        let server = server(&sql, &seen, narrow, &clock);
        let http = Loop::to(&server);
        let long = vec![add(1, &"a".repeat(50))];
        let error = done(client(&http, terms(1), &clock).transaction(long)).unwrap_err();
        assert!(reason(&error, FailedKind::Refused).contains("status 413"));
        assert_eq!(http.statuses(), [413]);
        sql.finish().unwrap();
        for status in [401, 405] {
            let refusing = Answering(move |_: &Request| Response::new(status, Headers::new(), ""));
            let error = done(client(&refusing, terms(1), &clock).transaction(vec![all()]));
            let why = reason(&error.unwrap_err(), FailedKind::Refused);
            assert!(why.contains(&format!("status {status}")), "{why}");
        }
    }

    #[test]
    fn a_request_signed_for_an_id_no_client_draws_is_not_taken() {
        let clock = clock();
        let sql = ScriptedSql::new(Dialect::Sqlite).answering([(ALL, Answer::rows(vec![]))]);
        let seen = FakeSeen::new(&clock);
        let server = server(&sql, &seen, terms(1), &clock);
        let body = br#"{"statements":[{"name":"notes.all","values":[]}]}"#;
        let at = Timestamp::from_second(1_800_000_000).unwrap();
        let key = Key::new(key(1));
        let signer = RustCrypto::new(FakeRandom::seeded(0));
        let long = "a".repeat(65);
        let ids = [("a b", 401), (long.as_str(), 401), ("sql_A-z_09", 200)];
        for (id, status) in ids {
            let outgoing = Outgoing::new(body, at).id(id);
            let shared = SendingKey::Shared(&key);
            let signed = done(sign(&signer, &STANDARD_WEBHOOKS, shared, &outgoing)).unwrap();
            let headers = Headers::received(signed.headers().iter().cloned());
            let answer = done(server.answer(Method::Post, &headers, body));
            assert_eq!(answer.status, status, "{id}");
        }
        sql.finish().unwrap();
    }

    #[test]
    fn a_request_naming_what_the_server_does_not_hold_is_refused_signed() {
        let clock = clock();
        let sql = ScriptedSql::new(Dialect::Sqlite);
        let seen = FakeSeen::new(&clock);
        let server = server(&sql, &seen, terms(1), &clock);
        let http = Loop::to(&server);
        // A client of a later release, whose catalog holds one more.
        let later = catalog().change("notes.drop", DROP).unwrap();
        let shared = Shared::new(key(1)).unwrap();
        let client = client(&http, Terms::new(later, shared), &clock);
        let error = done(client.transaction(vec![Statement::change(DROP, vec![])])).unwrap_err();
        let why = "statement 1: no statement of its name is allowed";
        assert_eq!(reason(&error, FailedKind::Refused), why);
        assert_eq!(http.statuses(), [400]);
        sql.finish().unwrap();
    }

    #[test]
    fn an_answer_the_client_cannot_take_leaves_the_transaction_perhaps_kept() {
        let clock = clock();
        let unsigned =
            Answering(|_: &Request| Response::new(200, Headers::new(), "{\"answers\":[]}"));
        let error = done(client(&unsigned, terms(1), &clock).transaction(vec![all()])).unwrap_err();
        let why = reason(&error, FailedKind::Unavailable);
        assert!(
            why.starts_with("the answer is not signed by the host"),
            "{why}"
        );
        assert!(why.ends_with("may have been kept"), "{why}");
        // Signed under another key.
        let other =
            Answering(|request: &Request| signed(request, 200, "{\"answers\":[]}", &key(2)));
        let error = done(client(&other, terms(1), &clock).transaction(vec![all()])).unwrap_err();
        assert!(reason(&error, FailedKind::Unavailable).contains("not signed"));
        // Signed, and no answer to what was asked.
        let empty =
            Answering(|request: &Request| signed(request, 200, "{\"answers\":[]}", &key(1)));
        let error = done(client(&empty, terms(1), &clock).transaction(vec![all()])).unwrap_err();
        assert!(
            reason(&error, FailedKind::Unavailable).contains("not one the remote database writes")
        );
        // Signed, a failure, and no error the host writes.
        let blank = Answering(|request: &Request| signed(request, 500, "{}", &key(1)));
        let error = done(client(&blank, terms(1), &clock).transaction(vec![all()])).unwrap_err();
        assert!(reason(&error, FailedKind::Unavailable).contains("status 500 and no error"));
        // Signed for the request before.
        let first: Mutex<Option<Response>> = Mutex::new(None);
        let stale = Answering(|request: &Request| {
            let mut kept = first.lock().unwrap();
            kept.get_or_insert_with(|| signed(request, 200, "{\"answers\":[]}", &key(1)))
                .clone()
        });
        let client = client(&stale, terms(1), &clock);
        let _ = done(client.transaction(vec![all()]));
        let error = done(client.transaction(vec![all()])).unwrap_err();
        assert!(reason(&error, FailedKind::Unavailable).contains("another request"));
    }

    #[test]
    fn an_answer_too_long_for_either_half_leaves_the_transaction_perhaps_kept() {
        let clock = clock();
        let rows = Answer::rows(vec![vec![Value::from("a".repeat(100))]]);
        let sql = ScriptedSql::new(Dialect::Sqlite)
            .answering([(ALL, rows.clone())])
            .answering([(ALL, rows)]);
        let seen = FakeSeen::new(&clock);
        let narrow = terms(1).bounds(Bounds::new().answer_bytes(100));
        // The server sends no longer an answer than its bounds hold.
        let server = server(&sql, &seen, narrow.clone(), &clock);
        let http = Loop::to(&server);
        let error = done(client(&http, terms(1), &clock).transaction(vec![all()])).unwrap_err();
        assert!(reason(&error, FailedKind::Unavailable).contains("was kept"));
        assert_eq!(http.statuses(), [500]);
        // And the client reads none longer than its own. Its first id is
        // the first client's, so it is sent to a server that took none.
        let unseen = FakeSeen::new(&clock);
        let wide = server_of(&sql, &unseen, &clock);
        let http = Loop::to(&wide);
        let error = done(client(&http, narrow, &clock).transaction(vec![all()])).unwrap_err();
        assert!(reason(&error, FailedKind::Unavailable).contains("longer than the client reads"));
        sql.finish().unwrap();
    }

    #[test]
    fn a_host_out_of_reach_leaves_the_transaction_perhaps_kept() {
        let clock = clock();
        let http = ScriptedHttp::default().failing(Method::Post, URL, UnansweredKind::TimedOut);
        let error = done(client(&http, terms(1), &clock).transaction(vec![all()])).unwrap_err();
        assert!(reason(&error, FailedKind::Unavailable).contains("was not reached"));
        http.finish().unwrap();
        // A store of what was taken that does not answer runs nothing.
        let sql = ScriptedSql::new(Dialect::Sqlite);
        let seen = FakeSeen::new(&clock);
        seen.fail_next(SeenError::new("the table is locked"));
        let server = server(&sql, &seen, terms(1), &clock);
        let http = Loop::to(&server);
        let error = done(client(&http, terms(1), &clock).transaction(vec![all()])).unwrap_err();
        assert!(reason(&error, FailedKind::Unavailable).contains("could not tell"));
        assert_eq!(http.statuses(), [503]);
        sql.finish().unwrap();
        // Nor is anything sent without an id.
        let http = ScriptedHttp::default();
        let none = FakeRandom::of([]);
        let client = Client::new(
            URL,
            terms(1),
            &http,
            RustCrypto::verifying(),
            none,
            clock.clone(),
        )
        .unwrap();
        let error = done(client.transaction(vec![all()])).unwrap_err();
        assert!(reason(&error, FailedKind::Unavailable).contains("no id"));
        http.finish().unwrap();
    }

    #[test]
    fn each_half_refuses_what_it_cannot_keep_to_its_terms() {
        let clock = clock();
        let http = ScriptedHttp::default();
        for url in ["http://db.example/sql", "db.example"] {
            let made = Client::new(
                url,
                terms(1),
                &http,
                RustCrypto::verifying(),
                FakeRandom::seeded(1),
                clock.clone(),
            );
            let error = made.unwrap_err();
            assert_eq!(error.failed(), FailedKind::Unaddressed);
            assert!(!error.reason().contains("db.example"));
        }
        let local = SecretText::plain("http://127.0.0.1:8787/sql");
        assert!(
            Client::new(
                local,
                terms(1),
                &http,
                RustCrypto::verifying(),
                FakeRandom::seeded(1),
                clock.clone()
            )
            .is_ok()
        );
        let postgres = ScriptedSql::new(Dialect::Postgres);
        let seen = FakeSeen::new(&clock);
        let made = Server::new(
            &postgres,
            terms(1),
            RustCrypto::verifying(),
            clock.clone(),
            &seen,
        );
        assert!(reason(&made.unwrap_err(), FailedKind::Refused).contains("dialect"));
    }

    #[test]
    fn neither_half_prints_its_key_or_its_address() {
        let clock = clock();
        let http = ScriptedHttp::default();
        let token = SecretText::plain("https://db.example/sql?token=")
            .and_secret(Secret::new("a-ticket".to_owned()));
        let client = Client::new(
            token,
            terms(1),
            &http,
            RustCrypto::verifying(),
            FakeRandom::seeded(1),
            clock.clone(),
        )
        .unwrap();
        let shown = format!("{client:?}");
        let written = encode_base64(&[1; 32]);
        assert!(
            !shown.contains(&written) && !shown.contains("a-ticket"),
            "{shown}"
        );
        let sql = ScriptedSql::new(Dialect::Sqlite);
        let seen = FakeSeen::new(&clock);
        let shown = format!("{:?}", server(&sql, &seen, terms(1), &clock));
        assert!(!shown.contains(&written), "{shown}");
        assert!(shown.starts_with("Server"), "{shown}");
    }
}
