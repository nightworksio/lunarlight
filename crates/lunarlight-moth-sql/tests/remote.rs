//! An application's database answered over HTTP: a remote client's
//! transactions sent to the route of the host that holds it, which runs
//! them over SQLite in memory.

#![cfg(feature = "remote")]

#[cfg(test)]
mod remote {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use http::HeaderMap;
    use http::header::{ACCEPT_ENCODING, CACHE_CONTROL, CONTENT_ENCODING};

    use lunarlight_crypto_rustcrypto::RustCrypto;
    use lunarlight_http::{Http, HttpError, Request, Response};
    use lunarlight_moth::{App, TestHost};
    use lunarlight_moth_sql::AppRemoteSql;
    use lunarlight_secret::Secret;
    use lunarlight_store::remote::{Catalog, Client, KvSeen, Server, Shared, Terms};
    use lunarlight_store::{Answer, Dialect, MemoryKv, Sql, Statement, Value};
    use lunarlight_store_sqlite::SqliteSql;
    use lunarlight_testkit::{FakeRandom, StoppedClock};

    const ADD: &str = "INSERT INTO notes (id, body) VALUES (?1, ?2)";
    const ALL: &str = "SELECT id, body FROM notes";

    fn terms() -> Terms {
        let catalog = Catalog::new(Dialect::Sqlite)
            .change("notes.add", ADD)
            .unwrap()
            .query("notes.all", ALL)
            .unwrap();
        // A key of 32 bytes of zero, made here so that no key is written out
        // in this source.
        let key = Secret::new(format!("whsec_{}=", "A".repeat(43)));
        Terms::new(catalog, Shared::new(key).unwrap())
    }

    /// An `Http` that hands each request to the application `host` runs, as
    /// a host's network would.
    struct Through<'h>(&'h TestHost<()>);

    impl Http for Through<'_> {
        async fn send(&self, request: Request) -> Result<Response, HttpError> {
            let asked = request.expose_http().unwrap();
            Ok(Response::from(Box::pin(self.0.answer(asked)).await))
        }
    }

    /// An `Http` that asks the application `host` runs as a client that
    /// takes gzip does, and keeps the headers of each answer.
    struct Packing<'h> {
        host: &'h TestHost<()>,
        answered: Mutex<Vec<HeaderMap>>,
    }

    impl Http for Packing<'_> {
        async fn send(&self, request: Request) -> Result<Response, HttpError> {
            let mut asked = request.expose_http().unwrap();
            let takes = http::HeaderValue::from_static("gzip");
            asked.headers_mut().insert(ACCEPT_ENCODING, takes);
            let answer = Box::pin(self.host.answer(asked)).await;
            self.answered.lock().unwrap().push(answer.headers().clone());
            Ok(Response::from(answer))
        }
    }

    /// The application that answers its database at `/sql`, over `sqlite`,
    /// at the time `clock` tells.
    async fn host(sqlite: &Arc<SqliteSql>, clock: &StoppedClock) -> TestHost<()> {
        let prefix = vec!["sql".to_owned()];
        let seen = KvSeen::new(MemoryKv::new(), clock.clone(), prefix).unwrap();
        let (sql, verifier) = (Arc::clone(sqlite), RustCrypto::verifying());
        let server = Server::new(sql, terms(), verifier, clock.clone(), seen).unwrap();
        let app = App::new(()).answer_remote_sql("/sql", server).unwrap();
        // A page long enough that the application packs it, beside the
        // route.
        let app = app.get("/page", || async { "a".repeat(4096) }).unwrap();
        TestHost::start(app).await.unwrap()
    }

    fn clock() -> StoppedClock {
        let clock = StoppedClock::default();
        clock.advance(Duration::from_hours(500_000));
        clock
    }

    #[tokio::test]
    async fn a_transaction_is_run_by_the_route_of_the_host_that_holds_the_database() {
        let (sqlite, clock) = (Arc::new(SqliteSql::in_memory().unwrap()), clock());
        let table = "CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT)";
        let laid = sqlite.transaction(vec![Statement::change(table, vec![])]);
        laid.await.unwrap();
        let host = host(&sqlite, &clock).await;
        let (verifier, random) = (RustCrypto::verifying(), FakeRandom::seeded(1));
        let through = Through(&host);
        let url = "https://db.example/sql";
        let client = Client::new(url, terms(), through, verifier, random, clock.clone()).unwrap();
        let note = vec![Value::Integer(7), Value::Text("hi".to_owned())];
        let added = client.transaction(vec![Statement::change(ADD, note.clone())]);
        assert_eq!(Box::pin(added).await.unwrap(), [Answer::changed(1)]);
        let all = client.transaction(vec![Statement::query(ALL, vec![])]);
        assert_eq!(Box::pin(all).await.unwrap()[0].rows, [note]);
        // What the application's catalog does not hold is never sent.
        let other = client.transaction(vec![Statement::query("SELECT 1", vec![])]);
        assert!(Box::pin(other).await.is_err());
    }

    #[tokio::test]
    async fn the_route_takes_a_signed_post_alone() {
        let (sqlite, clock) = (Arc::new(SqliteSql::in_memory().unwrap()), clock());
        let host = host(&sqlite, &clock).await;
        host.get("/sql").answer().unwrap().status(405).unwrap();
        let body = r#"{"statements":[{"name":"notes.all","values":[]}]}"#;
        let unsigned = host.post("/sql").body("application/json", body);
        unsigned.answer().unwrap().status(401).unwrap();
    }

    #[tokio::test]
    async fn an_answer_of_the_route_is_never_packed_where_the_application_packs_the_rest() {
        let (sqlite, clock) = (Arc::new(SqliteSql::in_memory().unwrap()), clock());
        let table = "CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT)";
        let laid = sqlite.transaction(vec![Statement::change(table, vec![])]);
        laid.await.unwrap();
        let host = host(&sqlite, &clock).await;
        let page = http::Request::get("/page").header(ACCEPT_ENCODING, "gzip");
        let packed = Box::pin(host.answer(page.body(Vec::new()).unwrap())).await;
        assert_eq!(packed.headers()[CONTENT_ENCODING], "gzip");
        let packing = Packing {
            host: &host,
            answered: Mutex::new(Vec::new()),
        };
        let (verifier, random) = (RustCrypto::verifying(), FakeRandom::seeded(1));
        let url = "https://db.example/sql";
        let client = Client::new(url, terms(), &packing, verifier, random, clock.clone()).unwrap();
        let note = vec![Value::Integer(7), Value::Text("a".repeat(4096))];
        let added = client.transaction(vec![Statement::change(ADD, note.clone())]);
        assert_eq!(Box::pin(added).await.unwrap(), [Answer::changed(1)]);
        let all = client.transaction(vec![Statement::query(ALL, vec![])]);
        assert_eq!(Box::pin(all).await.unwrap()[0].rows, [note]);
        let answered = packing.answered.lock().unwrap().clone();
        assert_eq!(answered.len(), 2);
        for headers in answered {
            assert!(!headers.contains_key(CONTENT_ENCODING), "{headers:?}");
            assert_eq!(headers[CACHE_CONTROL], "no-store, no-transform");
        }
    }
}
