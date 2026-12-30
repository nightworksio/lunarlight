//! An application's database answered over HTTP: a remote client's
//! transactions sent to the route of the host that holds it, which runs
//! them over SQLite in memory.

#![cfg(feature = "remote")]

#[cfg(test)]
mod remote {
    use std::sync::Arc;
    use std::time::Duration;

    use lunarlight_crypto_rustcrypto::RustCrypto;
    use lunarlight_http::{Http, HttpError, Request, Response};
    use lunarlight_moth::{App, TestHost};
    use lunarlight_moth_sql::AppRemoteSql;
    use lunarlight_secret::Secret;
    use lunarlight_store::remote::{Catalog, Client, KvSeen, Server, Shared, Terms};
    use lunarlight_store::{Answer, Dialect, MemoryKv, Sql, Statement, Value};
    use lunarlight_store_sqlite::Sqlite;
    use lunarlight_testkit::{FakeClock, FakeRandom};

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
            Ok(Response::from(self.0.answer(asked).await))
        }
    }

    /// The application that answers its database at `/sql`, over `sqlite`,
    /// at the time `clock` tells.
    async fn host(sqlite: &Arc<Sqlite>, clock: &FakeClock) -> TestHost<()> {
        let prefix = vec!["sql".to_owned()];
        let seen = KvSeen::new(MemoryKv::new(), clock.clone(), prefix).unwrap();
        let (sql, verifier) = (Arc::clone(sqlite), RustCrypto::verifying());
        let server = Server::new(sql, terms(), verifier, clock.clone(), seen).unwrap();
        let app = App::new(()).answer_remote_sql("/sql", server).unwrap();
        TestHost::start(app).await.unwrap()
    }

    fn clock() -> FakeClock {
        let clock = FakeClock::default();
        clock.advance(Duration::from_secs(1_800_000_000));
        clock
    }

    #[tokio::test]
    async fn a_transaction_is_run_by_the_route_of_the_host_that_holds_the_database() {
        let (sqlite, clock) = (Arc::new(Sqlite::in_memory().unwrap()), clock());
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
        assert_eq!(added.await.unwrap(), [Answer::changed(1)]);
        let all = client.transaction(vec![Statement::query(ALL, vec![])]);
        assert_eq!(all.await.unwrap()[0].rows, [note]);
        // What the application's catalog does not hold is never sent.
        let other = client.transaction(vec![Statement::query("SELECT 1", vec![])]);
        assert!(other.await.is_err());
    }

    #[tokio::test]
    async fn the_route_takes_a_signed_post_alone() {
        let (sqlite, clock) = (Arc::new(Sqlite::in_memory().unwrap()), clock());
        let host = host(&sqlite, &clock).await;
        host.get("/sql").answer().unwrap().status(405).unwrap();
        let body = r#"{"statements":[{"name":"notes.all","values":[]}]}"#;
        let unsigned = host.post("/sql").body("application/json", body);
        unsigned.answer().unwrap().status(401).unwrap();
    }
}
