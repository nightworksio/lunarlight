//! A key-value store kept in a table, through a database that answers what
//! each test scripted: the statements it sends, the values it binds, and
//! what it makes of each answer. That a real database keeps what they say is
//! the suites' to prove, which each SQL backend runs over this store.

#[cfg(test)]
mod sql_kv {
    use std::future::Future;

    use lunarlight_store::{
        Answer, Cursor, Dialect, FailedKind, Kv, Page, PageSize, Pair, SqlKv, Stamped, Statement,
        StoreError, Value, Versionstamp,
    };
    use lunarlight_testkit::{ScriptedSql, answered};

    const READ: &str =
        "SELECT value, epoch, version FROM lunarlight_kv WHERE store = ?1 AND name = ?2";
    const MADE: &str = "INSERT INTO lunarlight_kv (store, name, value, epoch, version) VALUES (?1, ?2, ?3, lower(hex(randomblob(16))), 1) ON CONFLICT (store, name) DO NOTHING RETURNING epoch";
    const MADE_POSTGRES: &str = "INSERT INTO lunarlight_kv (store, name, value, epoch, version) VALUES ($1, $2, $3, replace(gen_random_uuid()::text, '-', ''), 1) ON CONFLICT (store, name) DO NOTHING RETURNING epoch";
    const REPLACED: &str = "UPDATE lunarlight_kv SET value = $3, version = $4 WHERE store = $1 AND name = $2 AND epoch = $5 AND version = $6";
    const DELETED: &str =
        "DELETE FROM lunarlight_kv WHERE store = ?1 AND name = ?2 AND epoch = ?3 AND version = ?4";
    const LISTED: &str = "SELECT name, value FROM lunarlight_kv WHERE store = ?1 AND name > ?2 AND name < ?3 ORDER BY name";
    const KEYS: &str =
        "SELECT name FROM lunarlight_kv WHERE store = $1 AND name > $2 AND name < $3 ORDER BY name";
    const PAGED: &str = "SELECT name FROM lunarlight_kv WHERE store = ?1 AND name > ?2 AND name < ?3 ORDER BY name LIMIT ?4";
    const PAGED_POSTGRES: &str = "SELECT name FROM lunarlight_kv WHERE store = $1 AND name > $2 AND name < $3 ORDER BY name LIMIT $4";

    fn done<F: Future>(future: F) -> F::Output {
        answered(future).unwrap()
    }

    fn key() -> Vec<String> {
        vec!["jobs".to_owned(), "a/b".to_owned()]
    }

    /// The name `key` is kept under.
    const NAME: &str = "jobs~a_2fb~";

    fn stamp(text: &str) -> Versionstamp {
        Versionstamp(text.to_owned())
    }

    fn rows(rows: Vec<Vec<Value>>) -> Answer {
        Answer::rows(rows)
    }

    /// The values bound to the one statement of each transaction `sql` was sent.
    fn bound(sql: &ScriptedSql) -> Vec<Vec<Value>> {
        sql.sent()
            .into_iter()
            .map(|statements| {
                let [statement]: [Statement; 1] = statements.try_into().unwrap();
                statement.params
            })
            .collect()
    }

    fn text(text: &str) -> Value {
        text.into()
    }

    #[test]
    fn a_key_is_read_from_the_row_of_its_store_and_its_name() {
        let sql = ScriptedSql::new(Dialect::Sqlite)
            .answering([(
                READ,
                rows(vec![vec![
                    vec![0, 0xff].into(),
                    text("0f1e"),
                    Value::Integer(3),
                ]]),
            )])
            .answering([(READ, rows(vec![]))]);
        let kv = SqlKv::new(&sql, "sessions");
        assert_eq!(
            done(kv.get(&key())).unwrap(),
            Some(Stamped {
                value: vec![0, 0xff],
                versionstamp: stamp("0f1e.3"),
            })
        );
        assert_eq!(done(kv.get(&key())).unwrap(), None);
        sql.finish().unwrap();
        assert_eq!(bound(&sql), vec![vec![text("sessions"), text(NAME)]; 2]);
    }

    #[test]
    fn a_row_another_program_wrote_is_refused() {
        let one = vec![vec![text("value"), text("0f1e"), Value::Integer(3)]];
        let two = vec![vec![vec![].into(), text("0f1e"), Value::Integer(3)]; 2];
        let epochless = vec![vec![vec![].into(), Value::Null, Value::Integer(3)]];
        let sql = ScriptedSql::new(Dialect::Sqlite)
            .answering([(READ, rows(one))])
            .answering([(READ, rows(two))])
            .answering([(READ, rows(epochless))]);
        let kv = SqlKv::new(&sql, "sessions");
        for why in [
            "a row of lunarlight_kv is not a value, an epoch and a version",
            "lunarlight_kv answered more than one row for a key",
            "a row of lunarlight_kv is not a value, an epoch and a version",
        ] {
            let refused = done(kv.get(&key())).unwrap_err();
            assert_eq!(refused.failed(), FailedKind::Refused);
            assert_eq!(refused.reason(), why);
        }
        sql.finish().unwrap();
    }

    #[test]
    fn a_key_is_made_where_there_is_none_at_the_epoch_the_database_drew() {
        let sql = ScriptedSql::new(Dialect::Sqlite)
            .answering([(MADE, rows(vec![vec![text("9a8b")]]))])
            .answering([(MADE, rows(vec![]))]);
        let kv = SqlKv::new(&sql, "sessions");
        assert_eq!(
            done(kv.set_if(&key(), b"v".to_vec(), None)).unwrap(),
            Some(stamp("9a8b.1"))
        );
        assert_eq!(done(kv.set_if(&key(), vec![], None)).unwrap(), None);
        sql.finish().unwrap();
        assert_eq!(
            bound(&sql),
            [
                vec![text("sessions"), text(NAME), b"v".to_vec().into()],
                vec![text("sessions"), text(NAME), vec![].into()],
            ]
        );
    }

    #[test]
    fn a_making_answered_with_other_than_an_epoch_is_refused() {
        let sql = ScriptedSql::new(Dialect::Postgres)
            .answering([(MADE_POSTGRES, rows(vec![vec![Value::Integer(1)]]))])
            .answering([(MADE_POSTGRES, rows(vec![vec![text("9a8b")]; 2]))])
            .answering([(MADE_POSTGRES, rows(vec![vec![text("9a8b"), text("x")]]))]);
        let kv = SqlKv::new(&sql, "sessions");
        for why in [
            "a row of lunarlight_kv is not an epoch",
            "lunarlight_kv answered more than one row for a key",
            "a row of lunarlight_kv is not an epoch",
        ] {
            let refused = done(kv.set_if(&key(), vec![], None)).unwrap_err();
            assert_eq!(refused.failed(), FailedKind::Refused);
            assert_eq!(refused.reason(), why);
        }
        sql.finish().unwrap();
    }

    #[test]
    fn a_value_is_replaced_at_its_epoch_and_version_and_counts_one_up() {
        let sql = ScriptedSql::new(Dialect::Postgres)
            .answering([(REPLACED, Answer::changed(1))])
            .answering([(REPLACED, Answer::changed(0))]);
        let kv = SqlKv::new(&sql, "sessions");
        assert_eq!(
            done(kv.set_if(&key(), b"v".to_vec(), Some(stamp("9a8b.7")))).unwrap(),
            Some(stamp("9a8b.8"))
        );
        assert_eq!(
            done(kv.set_if(&key(), b"w".to_vec(), Some(stamp("9a8b.7")))).unwrap(),
            None
        );
        sql.finish().unwrap();
        let at = |value: &[u8]| {
            vec![
                text("sessions"),
                text(NAME),
                value.to_vec().into(),
                Value::Integer(8),
                text("9a8b"),
                Value::Integer(7),
            ]
        };
        assert_eq!(bound(&sql), [at(b"v"), at(b"w")]);
    }

    #[test]
    fn a_versionstamp_this_store_never_gave_is_no_value_s_and_asks_nothing() {
        let sql = ScriptedSql::new(Dialect::Sqlite);
        let kv = SqlKv::new(&sql, "sessions");
        for odd in ["", "9a8b", "9a8b.x", "9a8b.+7"] {
            assert_eq!(
                done(kv.set_if(&key(), vec![], Some(stamp(odd)))).unwrap(),
                None
            );
            assert!(!done(kv.delete_if(&key(), stamp(odd))).unwrap());
        }
        let most = format!("9a8b.{}", i64::MAX);
        let refused = done(kv.set_if(&key(), vec![], Some(stamp(&most)))).unwrap_err();
        assert_eq!(refused.failed(), FailedKind::Refused);
        assert_eq!(
            refused.reason(),
            "a value was replaced as often as its version counts"
        );
        sql.finish().unwrap();
        assert_eq!(sql.sent(), Vec::<Vec<Statement>>::new());
    }

    #[test]
    fn a_key_is_deleted_at_its_epoch_and_version_alone() {
        let sql = ScriptedSql::new(Dialect::Sqlite)
            .answering([(DELETED, Answer::changed(1))])
            .answering([(DELETED, Answer::changed(0))]);
        let kv = SqlKv::new(&sql, "sessions");
        assert!(done(kv.delete_if(&key(), stamp("9a8b.2"))).unwrap());
        assert!(!done(kv.delete_if(&key(), stamp("9a8b.2"))).unwrap());
        sql.finish().unwrap();
        let at = vec![
            text("sessions"),
            text(NAME),
            text("9a8b"),
            Value::Integer(2),
        ];
        assert_eq!(bound(&sql), [at.clone(), at]);
    }

    #[test]
    fn a_prefix_lists_the_names_between_its_own_and_its_end() {
        let sql = ScriptedSql::new(Dialect::Sqlite).answering([(
            LISTED,
            rows(vec![
                vec![text("jobs~a_2fb~"), b"one".to_vec().into()],
                vec![text("jobs~_41~"), b"another's".to_vec().into()],
                vec![text("jobs~x~y~"), vec![].into()],
            ]),
        )]);
        let kv = SqlKv::new(&sql, "sessions");
        let mut listed = done(kv.list(&["jobs".to_owned()])).unwrap();
        listed.sort_by(|one, other| one.key.cmp(&other.key));
        assert_eq!(
            listed,
            [
                Pair {
                    key: key(),
                    value: b"one".to_vec(),
                },
                Pair {
                    key: vec!["jobs".to_owned(), "x".to_owned(), "y".to_owned()],
                    value: vec![],
                },
            ]
        );
        sql.finish().unwrap();
        assert_eq!(
            bound(&sql),
            [vec![text("sessions"), text("jobs~"), text("jobs~\u{7f}")]]
        );
    }

    #[test]
    fn the_keys_are_read_as_names_alone_in_their_order() {
        let sql = ScriptedSql::new(Dialect::Postgres)
            .answering([(
                KEYS,
                rows(vec![
                    vec![text("jobs~_41~")],
                    vec![text("jobs~a_2fb~")],
                    vec![text("jobs~x~y~")],
                ]),
            )])
            .answering([(KEYS, rows(vec![vec![text("a~"), b"v".to_vec().into()]]))])
            .failing([KEYS], StoreError::unavailable("no answer in 5s"));
        let kv = SqlKv::new(&sql, "sessions");
        let keys = done(kv.keys(&["jobs".to_owned()])).unwrap();
        let other = vec!["jobs".to_owned(), "x".to_owned(), "y".to_owned()];
        assert_eq!(keys, [key(), other]);
        let refused = done(kv.keys(&[])).unwrap_err();
        assert_eq!(refused.reason(), "a row of lunarlight_kv is not a name");
        let failed = done(kv.keys(&[])).unwrap_err();
        assert_eq!(failed.failed(), FailedKind::Unavailable);
        sql.finish().unwrap();
        assert_eq!(
            bound(&sql),
            [
                vec![text("sessions"), text("jobs~"), text("jobs~\u{7f}")],
                vec![text("sessions"), text(""), text("\u{7f}")],
                vec![text("sessions"), text(""), text("\u{7f}")],
            ]
        );
    }

    fn size(keys: usize) -> PageSize {
        PageSize::new(keys).unwrap()
    }

    fn job(name: &str) -> Vec<String> {
        vec!["jobs".to_owned(), name.to_owned()]
    }

    /// Rows of a name each.
    fn named(names: &[&str]) -> Answer {
        rows(names.iter().map(|name| vec![text(name)]).collect())
    }

    #[test]
    fn a_page_reads_the_names_after_its_cursor_and_one_more_than_it_holds() {
        let sql = ScriptedSql::new(Dialect::Sqlite)
            .answering([(
                PAGED,
                named(&["jobs~_41~", "jobs~a_2fb~", "jobs~b~", "jobs~c~"]),
            )])
            .answering([(PAGED, named(&["jobs~c~"]))]);
        let kv = SqlKv::new(&sql, "sessions");
        let jobs = ["jobs".to_owned()];
        let first = done(kv.page(&jobs, None, size(3))).unwrap();
        // The first name is another program's, and the fourth is past the page.
        assert_eq!(first.keys, [key(), job("b")]);
        assert_eq!(first.next, Cursor::after(&jobs, &job("b")).ok());
        assert!(first.next.is_some());
        let last = done(kv.page(&jobs, first.next, size(3))).unwrap();
        assert_eq!(
            last,
            Page {
                keys: vec![job("c")],
                next: None,
            }
        );
        sql.finish().unwrap();
        let end = text("jobs~\u{7f}");
        assert_eq!(
            bound(&sql),
            [
                vec![
                    text("sessions"),
                    text("jobs~"),
                    end.clone(),
                    Value::Integer(4)
                ],
                vec![text("sessions"), text("jobs~b~"), end, Value::Integer(4)],
            ]
        );
    }

    #[test]
    fn a_page_has_a_next_one_only_where_a_row_is_past_it() {
        let sql = ScriptedSql::new(Dialect::Postgres)
            .answering([(PAGED_POSTGRES, named(&["a~", "b~"]))])
            .answering([(PAGED_POSTGRES, named(&["a~", "b~"]))])
            .answering([(PAGED_POSTGRES, named(&[]))]);
        let kv = SqlKv::new(&sql, "");
        let whole = done(kv.page(&[], None, size(2))).unwrap();
        assert_eq!(whole.keys, [vec!["a".to_owned()], vec!["b".to_owned()]]);
        assert_eq!(whole.next, None);
        let one = done(kv.page(&[], None, size(1))).unwrap();
        assert_eq!(one.keys, [vec!["a".to_owned()]]);
        assert_eq!(one.next, Cursor::after(&[], &["a".to_owned()]).ok());
        assert!(one.next.is_some());
        let most = size(PageSize::MOST);
        let none = done(kv.page(&[], one.next, most)).unwrap();
        assert_eq!(none.keys, Vec::<Vec<String>>::new());
        assert_eq!(none.next, None);
        sql.finish().unwrap();
        assert_eq!(
            bound(&sql),
            [
                vec![text(""), text(""), text("\u{7f}"), Value::Integer(3)],
                vec![text(""), text(""), text("\u{7f}"), Value::Integer(2)],
                vec![text(""), text("a~"), text("\u{7f}"), Value::Integer(1001)],
            ]
        );
    }

    #[test]
    fn a_page_of_rows_that_are_no_key_s_goes_on_only_where_none_is_left() {
        let sql = ScriptedSql::new(Dialect::Sqlite)
            .answering([(PAGED, named(&["jobs~_41~"]))])
            .answering([(PAGED, named(&["jobs~_41~", "jobs~b~"]))]);
        let kv = SqlKv::new(&sql, "sessions");
        let jobs = ["jobs".to_owned()];
        let empty = done(kv.page(&jobs, None, size(1))).unwrap();
        assert_eq!(empty.keys, Vec::<Vec<String>>::new());
        assert_eq!(empty.next, None);
        let refused = done(kv.page(&jobs, None, size(1))).unwrap_err();
        assert_eq!(refused.failed(), FailedKind::Refused);
        assert_eq!(
            refused.reason(),
            "a page of lunarlight_kv holds no key to go on after"
        );
        sql.finish().unwrap();
    }

    #[test]
    fn a_paged_row_that_is_not_a_name_is_refused() {
        let sql = ScriptedSql::new(Dialect::Sqlite)
            .answering([(PAGED, rows(vec![vec![Value::Integer(1)]]))])
            .answering([(PAGED, rows(vec![vec![text("a~"), text("v")]]))]);
        let kv = SqlKv::new(&sql, "sessions");
        for _ in 0..2 {
            let refused = done(kv.page(&[], None, size(2))).unwrap_err();
            assert_eq!(refused.failed(), FailedKind::Refused);
            assert_eq!(refused.reason(), "a row of lunarlight_kv is not a name");
        }
        sql.finish().unwrap();
    }

    #[test]
    fn a_cursor_of_another_prefix_is_refused_before_anything_is_asked() {
        let sql = ScriptedSql::new(Dialect::Sqlite);
        let kv = SqlKv::new(&sql, "sessions");
        let cursor = Cursor::after(&["jobs".to_owned()], &job("b")).unwrap();
        let refused = done(kv.page(&["job".to_owned()], Some(cursor), size(2))).unwrap_err();
        assert_eq!(refused.failed(), FailedKind::Refused);
        assert_eq!(
            refused.reason(),
            "a cursor is asked of the prefix it was answered for"
        );
        assert_eq!(sql.sent(), Vec::<Vec<Statement>>::new());
        sql.finish().unwrap();
    }

    #[test]
    fn a_database_that_fails_fails_the_page() {
        let away = StoreError::unavailable("no answer in 5s");
        let sql = ScriptedSql::new(Dialect::Sqlite).failing([PAGED], away.clone());
        let kv = SqlKv::new(&sql, "sessions");
        assert_eq!(done(kv.page(&[], None, size(2))).unwrap_err(), away);
        sql.finish().unwrap();
    }

    #[test]
    fn the_whole_store_is_listed_under_no_prefix() {
        let sql = ScriptedSql::new(Dialect::Sqlite).answering([(LISTED, rows(vec![]))]);
        let kv = SqlKv::new(&sql, "");
        assert_eq!(done(kv.list(&[])).unwrap(), []);
        assert_eq!(bound(&sql), [vec![text(""), text(""), text("\u{7f}")]]);
        sql.finish().unwrap();
    }

    #[test]
    fn a_listed_row_that_is_not_a_name_and_a_value_is_refused() {
        let sql = ScriptedSql::new(Dialect::Sqlite)
            .answering([(LISTED, rows(vec![vec![text("a~"), text("v")]]))])
            .answering([(LISTED, rows(vec![vec![text("a~")]]))]);
        let kv = SqlKv::new(&sql, "sessions");
        for _ in 0..2 {
            let refused = done(kv.list(&[])).unwrap_err();
            assert_eq!(refused.failed(), FailedKind::Refused);
            assert_eq!(
                refused.reason(),
                "a row of lunarlight_kv is not a name and a value"
            );
        }
        sql.finish().unwrap();
    }

    #[test]
    fn a_key_of_no_parts_is_refused_before_anything_is_asked() {
        let sql = ScriptedSql::new(Dialect::Sqlite);
        let kv = SqlKv::new(&sql, "sessions");
        let failed = [
            done(kv.get(&[])).unwrap_err(),
            done(kv.set_if(&[], vec![], None)).unwrap_err(),
            done(kv.delete_if(&[], stamp("9a8b.1"))).unwrap_err(),
        ];
        for refused in failed {
            assert_eq!(refused.failed(), FailedKind::Refused);
        }
        assert_eq!(sql.sent(), Vec::<Vec<Statement>>::new());
        sql.finish().unwrap();
    }

    #[test]
    fn a_database_that_fails_fails_the_store() {
        let away = StoreError::unavailable("no answer in 5s");
        let sql = ScriptedSql::new(Dialect::Sqlite)
            .failing([READ], away.clone())
            .failing([MADE], away.clone())
            .failing([DELETED], away.clone())
            .failing([LISTED], away.clone());
        let kv = SqlKv::new(&sql, "sessions");
        assert_eq!(done(kv.get(&key())).unwrap_err(), away);
        assert_eq!(done(kv.set_if(&key(), vec![], None)).unwrap_err(), away);
        assert_eq!(
            done(kv.delete_if(&key(), stamp("9a8b.1"))).unwrap_err(),
            away
        );
        assert_eq!(done(kv.list(&[])).unwrap_err(), away);
        sql.finish().unwrap();
        let replacing = ScriptedSql::new(Dialect::Postgres).failing([REPLACED], away.clone());
        let kv = SqlKv::new(&replacing, "sessions");
        assert_eq!(
            done(kv.set_if(&key(), vec![], Some(stamp("9a8b.1")))).unwrap_err(),
            away
        );
        replacing.finish().unwrap();
    }

    #[test]
    fn the_table_is_laid_out_once_by_a_migration_of_its_own() {
        let ran =
            "SELECT number, name FROM lunarlight_migrations WHERE history = ?1 ORDER BY number";
        let ran_postgres =
            "SELECT number, name FROM lunarlight_migrations WHERE history = $1 ORDER BY number";
        let written =
            "INSERT INTO lunarlight_migrations (history, number, name) VALUES (?1, ?2, ?3)";
        let written_postgres =
            "INSERT INTO lunarlight_migrations (history, number, name) VALUES ($1, $2, $3)";
        let sqlite = "CREATE TABLE lunarlight_kv (store TEXT NOT NULL, name TEXT NOT NULL, value BLOB NOT NULL, epoch TEXT NOT NULL, version BIGINT NOT NULL, PRIMARY KEY (store, name))";
        let postgres = "CREATE TABLE lunarlight_kv (store TEXT COLLATE \"C\" NOT NULL, name TEXT COLLATE \"C\" NOT NULL, value BYTEA NOT NULL, epoch TEXT NOT NULL, version BIGINT NOT NULL, PRIMARY KEY (store, name))";
        let name = "a key-value store's table";
        for (dialect, ran, written, table) in [
            (Dialect::Sqlite, ran, written, sqlite),
            (Dialect::Postgres, ran_postgres, written_postgres, postgres),
        ] {
            let sql = ScriptedSql::new(dialect)
                .answering([(ran, rows(vec![]))])
                .answering([(written, Answer::changed(1)), (table, Answer::changed(0))])
                .answering([(ran, rows(vec![vec![Value::Integer(1), text(name)]]))]);
            let kv = SqlKv::new(&sql, "sessions");
            assert_eq!(done(kv.lay_out()), Ok(1));
            assert_eq!(done(kv.lay_out()), Ok(0));
            sql.finish().unwrap();
            let sent = sql.sent();
            assert_eq!(sent[0][0].params, [text("lunarlight-kv")]);
            assert_eq!(
                sent[1][0].params,
                [text("lunarlight-kv"), Value::Integer(1), text(name)]
            );
        }
    }

    #[test]
    fn a_store_shows_its_name_and_not_its_database() {
        let sql = ScriptedSql::new(Dialect::Sqlite);
        let shown = format!("{:?}", SqlKv::new(&sql, "sessions"));
        assert_eq!(shown, "SqlKv { store: \"sessions\", .. }");
        sql.finish().unwrap();
    }
}
