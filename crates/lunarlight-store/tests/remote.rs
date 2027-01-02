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
    use lunarlight_store::remote::{Bounds, Catalog, Client, KvSeen, Server, Shared, Terms, wire};
    use lunarlight_store::{
        Answer, Dialect, FailedKind, Kv, MemoryKv, PageSize, Pair, Said, Sql, Stamped, Statement,
        StoreError, Value, Versionstamp,
    };
    use lunarlight_testkit::{
        FakeRandom, FakeSeen, ScriptedHttp, ScriptedSql, StoppedClock, answered,
    };
    use lunarlight_webhook::vendors::STANDARD_WEBHOOKS;
    use lunarlight_webhook::{Key, Outgoing, Seen, SeenError, SendingKey, sign};

    const URL: &str = "https://db.example/sql";
    const ADD: &str = "INSERT INTO notes (id, body) VALUES (?1, ?2)";
    const ALL: &str = "SELECT id, body FROM notes";
    const DROP: &str = "DROP TABLE notes";

    type Remote<'d> = Server<&'d ScriptedSql, RustCrypto<()>, StoppedClock, &'d FakeSeen>;
    type Asking<H> = Client<H, RustCrypto<()>, FakeRandom, StoppedClock>;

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

    fn clock() -> StoppedClock {
        StoppedClock::at(Timestamp::from_second(1_800_000_000).unwrap())
    }

    fn server<'d>(
        sql: &'d ScriptedSql,
        seen: &'d FakeSeen,
        terms: Terms,
        clock: &StoppedClock,
    ) -> Remote<'d> {
        let verifier = RustCrypto::verifying();
        Server::new(sql, terms, verifier, clock.clone(), seen).unwrap()
    }

    fn client<H: Http>(http: H, terms: Terms, clock: &StoppedClock) -> Asking<H> {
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
        fn send(
            &self,
            request: Request,
        ) -> impl Future<Output = Result<Response, HttpError>> + Send {
            std::future::ready(Ok((self.0)(&request)))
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
        let written = done(sign(&signer, &STANDARD_WEBHOOKS, shared, &outgoing));
        let headers = Headers::received(written.unwrap().headers().iter().cloned());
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
    fn a_transaction_at_every_bound_is_taken_by_both_halves() {
        let clock = clock();
        let values = [Value::Integer(1), Value::from("hi")];
        let request = wire::request([("notes.add", &values[..])]);
        let answer = wire::answers(&[Answer::changed(1)]);
        let bounds = Bounds::new()
            .request_bytes(request.len())
            .answer_bytes(answer.len())
            .statements(1)
            .values(2);
        let sql = ScriptedSql::new(Dialect::Sqlite).answering([(ADD, Answer::changed(1))]);
        let seen = FakeSeen::new(&clock);
        let server = server(&sql, &seen, terms(1).bounds(bounds), &clock);
        let http = Loop::to(&server);
        let client = client(&http, terms(1).bounds(bounds), &clock);
        let answers = done(client.transaction(vec![add(1, "hi")])).unwrap();
        assert_eq!(answers, [Answer::changed(1)]);
        assert_eq!(http.statuses(), [200]);
        assert_eq!(http.requests()[0].body, request.as_bytes());
        sql.finish().unwrap();
    }

    #[test]
    fn a_request_is_not_sent_where_the_clock_cannot_sign_it() {
        let clock = StoppedClock::at(Timestamp::from_second(-1).unwrap());
        let http = ScriptedHttp::default();
        let client = client(&http, terms(1), &clock);
        let unsigned = done(client.transaction(vec![all()])).unwrap_err();
        let why = reason(&unsigned, FailedKind::Refused);
        assert!(why.starts_with("the request cannot be signed: "), "{why}");
        http.finish().unwrap();
    }

    /// A database that runs each transaction as the clock of its host is set
    /// back before 1970, and answers it changed nothing.
    struct Rewound(StoppedClock);

    impl Sql for Rewound {
        fn dialect(&self) -> Dialect {
            Dialect::Sqlite
        }

        fn transaction(
            &self,
            _statements: Vec<Statement>,
        ) -> impl Future<Output = Result<Vec<Answer>, StoreError>> + Send {
            self.0.set(Timestamp::from_second(-1).unwrap());
            std::future::ready(Ok(vec![Answer::changed(0)]))
        }
    }

    #[test]
    fn an_answer_the_host_cannot_sign_is_an_error_the_client_takes_as_perhaps_kept() {
        let clock = clock();
        let (sql, seen) = (Rewound(clock.clone()), FakeSeen::new(&clock));
        let server = Server::new(
            &sql,
            terms(1),
            RustCrypto::verifying(),
            clock.clone(),
            &seen,
        );
        let server = server.unwrap();
        let statuses = Mutex::new(Vec::new());
        let http = Answering(|request: &Request| {
            let (headers, body) = (&request.headers, &request.body);
            let answered = done(server.answer(request.method, headers, body));
            statuses.lock().unwrap().push(answered.status);
            answered
        });
        let client = client(&http, terms(1), &clock);
        let perhaps = done(client.transaction(vec![add(1, "hi")])).unwrap_err();
        assert!(reason(&perhaps, FailedKind::Unavailable).contains("may have been kept"));
        assert_eq!(*statuses.lock().unwrap(), [500]);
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
        sql.finish().unwrap();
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
            sql.finish().unwrap();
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
        sql.finish().unwrap();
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

    fn server_of<'d>(sql: &'d ScriptedSql, seen: &'d FakeSeen, clock: &StoppedClock) -> Remote<'d> {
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
            let written = done(sign(&signer, &STANDARD_WEBHOOKS, shared, &outgoing)).unwrap();
            let headers = Headers::received(written.headers().iter().cloned());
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
        http.finish().unwrap();
        postgres.finish().unwrap();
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
        assert!(shown.starts_with("Client { url: "), "{shown}");
        let sql = ScriptedSql::new(Dialect::Sqlite);
        let seen = FakeSeen::new(&clock);
        let shown = format!("{:?}", server(&sql, &seen, terms(1), &clock));
        assert!(!shown.contains(&written), "{shown}");
        assert!(shown.starts_with("Server"), "{shown}");
        http.finish().unwrap();
        sql.finish().unwrap();
    }

    /// The ids a `KvSeen` keeps, at `seconds` past the clock's start.
    fn after(seconds: i64) -> Timestamp {
        Timestamp::from_second(1_800_000_000_i64.saturating_add(seconds)).unwrap()
    }

    fn seen_over<K: Kv>(kv: K, clock: &StoppedClock) -> KvSeen<K, StoppedClock> {
        KvSeen::new(kv, clock.clone(), vec!["seen".to_owned()]).unwrap()
    }

    #[test]
    fn an_id_is_taken_once_until_its_end_and_again_after_it() {
        let (clock, kv) = (clock(), MemoryKv::new());
        let seen = seen_over(&kv, &clock);
        assert_eq!(done(seen.insert("msg_1", after(60))), Ok(true));
        assert_eq!(done(seen.insert("msg_1", after(600))), Ok(false));
        assert_eq!(done(seen.insert("msg_2", after(60))), Ok(true));
        // Kept up to and including its end, and not past it.
        clock.advance(Duration::from_secs(60));
        assert_eq!(done(seen.insert("msg_1", after(120))), Ok(false));
        clock.advance(Duration::from_secs(1));
        assert_eq!(done(seen.insert("msg_1", after(120))), Ok(true));
        // One forgotten is new again, and one never kept is forgotten too.
        assert_eq!(done(seen.release("msg_1")), Ok(()));
        assert_eq!(done(seen.release("msg_9")), Ok(()));
        assert_eq!(done(seen.insert("msg_1", after(120))), Ok(true));
        // No id is a key as it was sent, so none is kept in the sender's words.
        let keys = done(kv.keys(&["seen".to_owned()])).unwrap();
        assert_eq!(keys.len(), 2);
        assert!(keys.iter().all(|key| key.len() == 2 && key[1].len() == 64));
        assert_eq!(format!("{seen:?}"), "KvSeen { .. }");
    }

    #[test]
    fn a_sweep_takes_away_the_ids_past_their_end_alone() {
        let (clock, kv) = (clock(), MemoryKv::new());
        let seen = seen_over(&kv, &clock);
        for (id, end) in [("a", 10), ("b", 20), ("c", 30)] {
            assert_eq!(done(seen.insert(id, after(end))), Ok(true));
        }
        let prefix = ["seen".to_owned()];
        let foreign = [prefix[0].clone(), "foreign".to_owned()];
        assert!(
            done(kv.set_if(&foreign, b"no id".to_vec(), None))
                .unwrap()
                .is_some()
        );
        clock.advance(Duration::from_secs(20));
        let one = PageSize::new(1).unwrap();
        let (mut removed, mut foreign, mut after_page, mut pages) = (0, 0, None, 0);
        loop {
            let swept = done(seen.sweep(after_page, one)).unwrap();
            removed = swept.removed.saturating_add(removed);
            foreign = swept.foreign.saturating_add(foreign);
            pages = 1_usize.saturating_add(pages);
            match swept.next {
                Some(next) => after_page = Some(next),
                None => break,
            }
        }
        // `a` is past its end; `b` ends now, and is kept.
        assert_eq!((removed, foreign), (1, 1));
        assert!(pages >= 4, "{pages}");
        assert_eq!(done(kv.keys(&prefix)).unwrap().len(), 3);
        assert_eq!(done(seen.insert("a", after(60))), Ok(true));
        assert_eq!(done(seen.insert("b", after(60))), Ok(false));
        assert_eq!(done(seen.insert("c", after(60))), Ok(false));
    }

    /// The store in memory, whose every key is gone by the time it is read,
    /// as where another host swept it between a page and its reading.
    struct Gone<'k>(&'k MemoryKv);

    impl Kv for Gone<'_> {
        fn get(
            &self,
            _key: &[String],
        ) -> impl Future<Output = Result<Option<Stamped>, StoreError>> + Send {
            std::future::ready(Ok(None))
        }

        async fn set_if(
            &self,
            key: &[String],
            value: Vec<u8>,
            expected: Option<Versionstamp>,
        ) -> Result<Option<Versionstamp>, StoreError> {
            self.0.set_if(key, value, expected).await
        }

        async fn delete_if(
            &self,
            key: &[String],
            expected: Versionstamp,
        ) -> Result<bool, StoreError> {
            self.0.delete_if(key, expected).await
        }

        async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
            self.0.list(prefix).await
        }

        fn one_wins(&self) -> bool {
            true
        }
    }

    #[test]
    fn a_sweep_passes_over_an_id_gone_before_it_is_read() {
        let (clock, kv) = (clock(), MemoryKv::new());
        assert_eq!(
            done(seen_over(&kv, &clock).insert("a", after(10))),
            Ok(true)
        );
        clock.advance(Duration::from_secs(20));
        let seen = seen_over(Gone(&kv), &clock);
        let swept = done(seen.sweep(None, PageSize::new(10).unwrap())).unwrap();
        assert_eq!((swept.removed, swept.foreign, swept.next), (0, 0, None));
        assert_eq!(done(kv.keys(&["seen".to_owned()])).unwrap().len(), 1);
    }

    #[test]
    fn a_value_at_an_ids_key_that_is_no_ids_is_not_taken_over() {
        let (clock, kv) = (clock(), MemoryKv::new());
        let seen = seen_over(&kv, &clock);
        assert_eq!(done(seen.insert("msg_1", after(60))), Ok(true));
        let at = done(kv.keys(&["seen".to_owned()])).unwrap().remove(0);
        let stamped = done(kv.get(&at)).unwrap().unwrap();
        let written = done(kv.set_if(&at, b"no id".to_vec(), Some(stamped.versionstamp)));
        assert!(written.unwrap().is_some());
        clock.advance(Duration::from_secs(600));
        let refused = done(seen.insert("msg_1", after(660))).unwrap_err();
        assert_eq!(refused.kind(), "unkept");
        let swept = done(seen.sweep(None, PageSize::new(10).unwrap())).unwrap();
        assert_eq!((swept.removed, swept.foreign), (0, 1));
        assert!(done(kv.get(&at)).unwrap().is_some());
    }

    /// A store whose answers are those of `MemoryKv`, but that it promises
    /// no writer wins where `one_wins` is false, and reads nothing where
    /// `down` is true.
    struct Kept<'k> {
        kv: &'k MemoryKv,
        one_wins: bool,
        down: bool,
    }

    impl Kv for Kept<'_> {
        async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
            if self.down {
                return Err(StoreError::unavailable("the store is down"));
            }
            self.kv.get(key).await
        }

        async fn set_if(
            &self,
            key: &[String],
            value: Vec<u8>,
            expected: Option<Versionstamp>,
        ) -> Result<Option<Versionstamp>, StoreError> {
            self.kv.set_if(key, value, expected).await
        }

        async fn delete_if(
            &self,
            key: &[String],
            expected: Versionstamp,
        ) -> Result<bool, StoreError> {
            self.kv.delete_if(key, expected).await
        }

        async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
            self.kv.list(prefix).await
        }

        fn one_wins(&self) -> bool {
            self.one_wins
        }
    }

    #[test]
    fn a_store_that_cannot_keep_an_id_once_or_at_all_takes_none() {
        let (clock, kv) = (clock(), MemoryKv::new());
        let lagging = Kept {
            kv: &kv,
            one_wins: false,
            down: false,
        };
        let refused = KvSeen::new(lagging, clock.clone(), vec!["seen".to_owned()]);
        assert_eq!(refused.unwrap_err().failed(), FailedKind::Refused);
        let down = seen_over(
            Kept {
                kv: &kv,
                one_wins: true,
                down: true,
            },
            &clock,
        );
        let unkept = done(down.insert("msg_1", after(60))).unwrap_err();
        assert_eq!(unkept.kind(), "unkept");
        assert!(unkept.to_string().contains("the store is down"), "{unkept}");
        assert!(done(down.release("msg_1")).is_err());
    }

    #[test]
    fn a_replay_sent_to_another_host_is_refused_through_the_store_they_share() {
        let clock = clock();
        let sql = ScriptedSql::new(Dialect::Sqlite).answering([(ALL, Answer::rows(vec![]))]);
        let first = FakeSeen::new(&clock);
        let server = server(&sql, &first, terms(1), &clock);
        let http = Loop::to(&server);
        assert!(done(client(&http, terms(1), &clock).transaction(vec![all()])).is_ok());
        let request = &http.requests()[0];
        let kv = MemoryKv::new();
        let (here, there) = (seen_over(&kv, &clock), seen_over(&kv, &clock));
        let one = ScriptedSql::new(Dialect::Sqlite).answering([(ALL, Answer::rows(vec![]))]);
        let other = ScriptedSql::new(Dialect::Sqlite);
        let verifier = RustCrypto::verifying;
        let near = Server::new(&one, terms(1), verifier(), clock.clone(), &here).unwrap();
        let far = Server::new(&other, terms(1), verifier(), clock.clone(), &there).unwrap();
        let (method, headers, body) = (request.method, &request.headers, &request.body);
        assert_eq!(done(near.answer(method, headers, body)).status, 200);
        assert_eq!(done(far.answer(method, headers, body)).status, 401);
        for scripted in [&sql, &one, &other] {
            scripted.finish().unwrap();
        }
    }
}
