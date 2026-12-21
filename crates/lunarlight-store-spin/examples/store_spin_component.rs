//! The suites of every key-value store and of every SQL database, with
//! those of a lease, of limits on requests coming in and of a key-value
//! store kept in a table, as a component that serves them over Spin's
//! stores, its SQLite and a Postgres server, which `component.rs` runs in
//! Spin.

#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod component {
    use std::time::Duration;

    use lunarlight_rand::SystemRandom;
    use lunarlight_secret::Secret;
    use lunarlight_store::{
        Answer, FailedKind, Kv, Said, Sql, Stamped, Statement, StoreError, Value, Versionstamp,
    };
    use lunarlight_store_spin::{
        Bucket, Spin, SpinKv, SpinPostgres, SpinPostgresSql, SpinSql, SpinSqlite,
    };
    use lunarlight_testkit::conformance::{
        kv_conformance, lease_conformance, limit_conformance, sql_conformance, sql_kv_conformance,
    };
    use lunarlight_testkit::hosted;
    use wasip2::exports::http::incoming_handler::{Guest, IncomingRequest, ResponseOutparam};

    struct Component;

    impl Guest for Component {
        /// Does what the query asks of the store `default`, and answers what came
        /// of it.
        fn handle(request: IncomingRequest, out: ResponseOutparam) {
            let path = request.path_with_query().unwrap_or_default();
            let (_, asked) = path.split_once('?').unwrap_or_default();
            let answered = async { said(asked).await.unwrap_or_else(|error| error.to_string()) };
            hosted::serve(out, answered);
        }
    }

    /// Without a query, the suite. Otherwise what one of the writers that `spin.mjs`
    /// sends at once does to the key `<name>`, and whether this one won:
    /// `make=<name>`, `replace=<name>=<versionstamp>` and
    /// `delete=<name>=<versionstamp>`. `read=<name>` answers the versionstamp the
    /// key is at. `sql` and `postgres` ask the same of a SQL database.
    async fn said(asked: &str) -> Result<String, StoreError> {
        if let Some(asked) = asked.strip_prefix("sql") {
            return sql(asked).await;
        }
        if let Some(asked) = asked.strip_prefix("postgres") {
            return postgres(asked).await;
        }
        let kv = SpinKv::new(Spin::open("default")?, SystemRandom);
        let mut asked = asked.split('=');
        let (what, name, stamp) = (asked.next(), asked.next(), asked.next());
        let key = [
            "lunarlight-race".to_owned(),
            name.unwrap_or_default().to_owned(),
        ];
        let stamp = stamp.map(|stamp| Versionstamp(stamp.to_owned()));
        let won = match (what, stamp) {
            (Some("make"), None) => kv.set_if(&key, b"made".to_vec(), None).await?,
            (Some("replace"), Some(stamp)) => {
                kv.set_if(&key, b"replaced".to_vec(), Some(stamp)).await?
            }
            (Some("delete"), Some(stamp)) => {
                let deleted = kv.delete_if(&key, stamp.clone()).await?;
                deleted.then_some(stamp)
            }
            (Some("read"), None) => {
                let there = kv.get(&key).await?;
                let at = |there: Stamped| format!("at {}", there.versionstamp.0);
                return Ok(there.map_or_else(|| "absent".to_owned(), at));
            }
            _ => return suite(&kv).await,
        };
        Ok(won.map_or_else(|| "lost".to_owned(), |stamp| format!("won {}", stamp.0)))
    }

    /// What failed of the suites of every key-value store, of a lease and of
    /// limits on requests coming in, of a key whose row something else wrote,
    /// and of opening a store the manifest does not name.
    async fn suite(kv: &SpinKv<Spin, SystemRandom>) -> Result<String, StoreError> {
        let suites = [
            kv_conformance().run(kv).await,
            lease_conformance().run(kv).await,
            limit_conformance().run(kv).await,
        ]
        .map(|ran| ran.map_err(|failures| failures.to_string()));
        // The host stops where it is asked to count at such a row, so the row is
        // refused before it is, and the store answers afterwards.
        let key = ["lunarlight-of-another".to_owned()];
        let store = Spin::open("default")?;
        store.set("lunarlight-of-another~", b"not a count")?;
        let mut another = Ok(());
        for _ in 0..2 {
            match kv.set_if(&key, b"made".to_vec(), None).await {
                Err(refused) if refused.failed() == FailedKind::Refused => {}
                other => another = Err(format!("a row of another was not refused: {other:?}")),
            }
        }
        // The row is the store's to delete, and the store shows nothing of
        // itself but its kind.
        store.delete("lunarlight-of-another~")?;
        let deleted = match store.get("lunarlight-of-another~")? {
            None => Ok(()),
            Some(_) => Err("a row deleted from the store is still there".to_owned()),
        };
        let shown = hosted::kind_alone(&store, "Spin");
        let not_given = match Spin::open("lunarlight-not-given") {
            Err(refused) if refused.failed() == FailedKind::Refused => Ok(()),
            other => Err(format!(
                "a store the component is not given was not refused: {other:?}"
            )),
        };
        Ok(hosted::said(
            suites
                .into_iter()
                .chain([another, not_given, deleted, shown]),
        ))
    }

    /// How long a transaction waits for the others that `spin.mjs` sends at
    /// once.
    const BUSY: Duration = Duration::from_secs(30);

    /// What names the address of the Postgres server in the component's
    /// environment, which `spin.mjs` sets.
    const POSTGRES: &str = "LUNARLIGHT_TEST_POSTGRES";

    /// Of the database `default`: without more, the suites, and otherwise what
    /// one of the requests that `spin.mjs` sends at once does.
    async fn sql(asked: &str) -> Result<String, StoreError> {
        let sql = SpinSql::new(SpinSqlite::new("default"), BUSY);
        if let Some(raced) = raced(&sql, asked).await? {
            return Ok(raced);
        }
        let not_given = SpinSql::new(SpinSqlite::new("lunarlight-not-given"), BUSY);
        let refused = refused(&not_given, "a database the component is not given").await;
        // The label names the application's database, and is not shown.
        let shown = hosted::kind_alone(&SpinSqlite::new("default"), "SpinSqlite");
        sql_suites(&sql, [refused, shown]).await
    }

    /// Of the Postgres server at the address the environment holds: without
    /// more, the suites, and otherwise what one of the requests that
    /// `spin.mjs` sends at once does.
    async fn postgres(asked: &str) -> Result<String, StoreError> {
        let address = std::env::var(POSTGRES)
            .map_err(|_| StoreError::unaddressed(format_args!("{POSTGRES} is not set")))?;
        let address = Secret::named(POSTGRES, address);
        let sql = SpinPostgresSql::new(SpinPostgres::new(&address));
        if let Some(raced) = raced(&sql, asked).await? {
            return Ok(raced);
        }
        // The manifest names the one server alone.
        let elsewhere = Secret::new("postgres://lunarlight-not-given.invalid/postgres".to_owned());
        let not_given = SpinPostgresSql::new(SpinPostgres::new(&elsewhere));
        let refused = refused(&not_given, "an address the component is not given").await;
        let read = read_as_given(&sql).await;
        let reported = reported_by_name(&sql).await;
        sql_suites(&sql, [refused, read, reported]).await
    }

    /// Whether a `smallint` is read as an integer, and a `name`, which the
    /// host hands over as its bytes alone, as text.
    async fn read_as_given<S: Sql>(sql: &S) -> Result<(), String> {
        let read = Statement::query("SELECT 7::smallint, 'lunarlight'::name", vec![]);
        let answers = sql
            .transaction(vec![read])
            .await
            .map_err(|error| format!("a smallint and a name were not read: {error}"))?;
        let values: Vec<Value> = answers
            .into_iter()
            .flat_map(|answer| answer.rows)
            .flatten()
            .collect();
        if values == [Value::Integer(7), Value::Text("lunarlight".to_owned())] {
            Ok(())
        } else {
            Err(format!("a smallint and a name were read as {values:?}"))
        }
    }

    /// Whether the constraint and the hint a server's error names are each
    /// kept by its own name, of the rest the host hands over.
    async fn reported_by_name<S: Sql>(sql: &S) -> Result<(), String> {
        let made = "CREATE TEMPORARY TABLE lunarlight_once \
            (id BIGINT CONSTRAINT lunarlight_once_id UNIQUE)";
        let twice = "INSERT INTO lunarlight_once (id) VALUES (1), (1)";
        let ran = sql
            .transaction(vec![
                Statement::change(made, vec![]),
                Statement::change(twice, vec![]),
            ])
            .await;
        let constraint = ran
            .as_ref()
            .err()
            .and_then(StoreError::said)
            .and_then(Said::constraint);
        if constraint != Some("lunarlight_once_id") {
            return Err(format!(
                "a row twice was not told by its constraint: {ran:?}"
            ));
        }
        let unknown = Statement::query("SELECT lunarlight_none(1)", vec![]);
        let ran = sql.transaction(vec![unknown]).await;
        let hint = ran
            .as_ref()
            .err()
            .and_then(StoreError::said)
            .and_then(Said::hint);
        if !hint.is_some_and(|hint| hint.expose().contains("explicit type casts")) {
            return Err(format!(
                "a function that is not there was not told its hint: {ran:?}"
            ));
        }
        Ok(())
    }

    /// What one of the requests that `spin.mjs` sends at once does to `sql`:
    /// `=made` makes a row that counts, `=counted` counts one more in a
    /// transaction of its own, and `=read` answers the count. Anything else
    /// is none of them.
    async fn raced<S: Sql>(sql: &S, asked: &str) -> Result<Option<String>, StoreError> {
        let one = |sql: &str| vec![Statement::change(sql, vec![])];
        match asked {
            "=made" => {
                let dropped = "DROP TABLE IF EXISTS lunarlight_race";
                let made = "CREATE TABLE lunarlight_race (id BIGINT PRIMARY KEY, n BIGINT)";
                let first = "INSERT INTO lunarlight_race (id, n) VALUES (1, 0)";
                sql.transaction([one(dropped), one(made), one(first)].concat())
                    .await?;
                Ok(Some("made".to_owned()))
            }
            "=counted" => {
                let counted = "UPDATE lunarlight_race SET n = n + 1 WHERE id = 1";
                let answers = sql.transaction(one(counted)).await?;
                Ok(Some(if answers == [Answer::changed(1)] {
                    "counted".to_owned()
                } else {
                    format!("a count changed other than one row: {answers:?}")
                }))
            }
            "=read" => {
                let read = Statement::query("SELECT n FROM lunarlight_race", vec![]);
                let answers = sql.transaction(vec![read]).await?;
                let values: Vec<Value> = answers
                    .into_iter()
                    .flat_map(|answer| answer.rows)
                    .flatten()
                    .collect();
                Ok(Some(match values.as_slice() {
                    [Value::Integer(n)] => n.to_string(),
                    _ => format!("the count is not one integer: {values:?}"),
                }))
            }
            _ => Ok(None),
        }
    }

    /// Whether `sql`, `what` the manifest does not name, is refused.
    async fn refused<S: Sql>(sql: &S, what: &str) -> Result<(), String> {
        let read = Statement::query("SELECT 1", vec![]);
        match sql.transaction(vec![read]).await {
            Err(refused) if refused.failed() == FailedKind::Refused => Ok(()),
            other => Err(format!("{what} was not refused: {other:?}")),
        }
    }

    /// What failed of the suites of every SQL database and of a key-value
    /// store kept in a table of one, and of `checked`.
    async fn sql_suites<S: Sql, const N: usize>(
        sql: &S,
        checked: [Result<(), String>; N],
    ) -> Result<String, StoreError> {
        let suites = [
            sql_conformance().run(sql).await,
            sql_kv_conformance().run(sql).await,
        ]
        .map(|ran| ran.map_err(|failures| failures.to_string()));
        Ok(hosted::said(suites.into_iter().chain(checked)))
    }

    wasip2::http::proxy::export!(Component);
}
