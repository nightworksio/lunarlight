use std::future::ready;
use std::sync::Mutex;

use super::*;
use crate::sql::{Answer, Dialect};
use crate::testing::now;

/// What a [`Migrated`] database holds.
#[derive(Default)]
struct Held {
    /// The rows of the table, or nothing where there is no table.
    rows: Option<Vec<Vec<Value>>>,
    /// The statements of every migration that ran, in order.
    ran: Vec<String>,
    /// Every transaction it was sent.
    sent: Vec<Vec<Statement>>,
    /// What it is to do before it answers a transaction that migrates.
    trouble: Option<Trouble>,
}

enum Trouble {
    /// Another program runs this migration first.
    Beaten(&'static str),
    /// The migration is kept, and the connection breaks before that is said.
    Broken,
    /// The connection breaks for good, with nothing kept.
    Gone,
}

/// A database that knows the statements this module sends and no others. It
/// keeps one migration at each place, as the primary key has it.
#[derive(Default)]
struct Migrated {
    held: Mutex<Held>,
    /// Whether the login may make tables.
    reading: bool,
}

impl Migrated {
    fn holding(rows: &[(i64, &str)]) -> Self {
        let sql = Self::default();
        sql.held.lock().unwrap().rows = Some(
            rows.iter()
                .map(|(number, name)| vec![(*number).into(), (*name).into()])
                .collect(),
        );
        sql
    }

    fn in_trouble(self, trouble: Trouble) -> Self {
        self.held.lock().unwrap().trouble = Some(trouble);
        self
    }

    fn ran(&self) -> Vec<String> {
        self.held.lock().unwrap().ran.clone()
    }

    fn answered(&self, statements: &[Statement]) -> Result<Vec<Answer>, StoreError> {
        let mut held = self.held.lock().unwrap();
        held.sent.push(statements.to_vec());
        let first = statements.first().map_or("", |first| &first.sql);
        if first.starts_with("CREATE TABLE IF NOT EXISTS lunarlight_migrations") {
            if self.reading {
                return Err(StoreError::refused("permission denied"));
            }
            held.rows.get_or_insert_default();
            return Ok(vec![Answer::changed(0)]);
        }
        let Some(mut rows) = held.rows.clone() else {
            return Err(StoreError::refused("no such table"));
        };
        if first.starts_with("SELECT") {
            return Ok(vec![Answer::rows(rows)]);
        }
        let broken = match held.trouble.take() {
            Some(Trouble::Beaten(name)) => {
                rows.push(vec![statements[0].params[1].clone(), name.into()]);
                held.rows = Some(rows.clone());
                false
            }
            Some(Trouble::Broken) => true,
            Some(Trouble::Gone) => {
                held.rows = None;
                return Err(StoreError::unavailable("the connection broke"));
            }
            None => false,
        };
        let [_, number, name] = <[Value; 3]>::try_from(statements[0].params.clone()).unwrap();
        if rows.iter().any(|row| row[0] == number) {
            return Err(StoreError::refused("UNIQUE constraint failed"));
        }
        if statements.iter().any(|statement| statement.sql == "FAIL") {
            return Err(StoreError::refused("near \"FAIL\": syntax error"));
        }
        rows.push(vec![number, name]);
        held.rows = Some(rows);
        held.ran
            .extend(statements[1..].iter().map(|ran| ran.sql.clone()));
        if broken {
            return Err(StoreError::unavailable("the connection broke"));
        }
        Ok(statements.iter().map(|_| Answer::changed(0)).collect())
    }
}

impl Sql for Migrated {
    fn dialect(&self) -> Dialect {
        Dialect::Postgres
    }

    fn transaction(
        &self,
        statements: Vec<Statement>,
    ) -> impl Future<Output = Result<Vec<Answer>, StoreError>> + Send {
        ready(self.answered(&statements))
    }
}

fn migrations() -> [Migration; 2] {
    [
        Migration::new("notes", ["CREATE TABLE notes", "CREATE INDEX notes"]),
        Migration::new("tags", ["CREATE TABLE tags"]),
    ]
}

const RAN: [&str; 3] = [
    "CREATE TABLE notes",
    "CREATE INDEX notes",
    "CREATE TABLE tags",
];

#[test]
fn every_migration_runs_once_and_in_order() {
    let sql = Migrated::default();
    assert_eq!(now(migrate(&sql, "acme", &migrations()[..1])), Ok(1));
    assert_eq!(sql.ran(), RAN[..2]);
    assert_eq!(now(migrate(&sql, "acme", &migrations())), Ok(1));
    assert_eq!(now(migrate(&sql, "acme", &migrations())), Ok(0));
    assert_eq!(sql.ran(), RAN);
}

/// The table is asked for first, so a login that may only read starts.
#[test]
fn a_migration_is_written_down_in_the_transaction_that_runs_it() {
    let sql = Migrated::default();
    assert_eq!(now(migrate(&sql, "acme", &migrations()[..1])), Ok(1));
    let read = Statement::query(
        "SELECT number, name FROM lunarlight_migrations WHERE history = $1 ORDER BY number",
        vec!["acme".into()],
    );
    let made = Statement::change(MADE, vec![]);
    let written = Statement::change(
        "INSERT INTO lunarlight_migrations (history, number, name) VALUES ($1, $2, $3)",
        vec!["acme".into(), 1.into(), "notes".into()],
    );
    let ran = RAN[..2].iter().map(|sql| Statement::change(*sql, vec![]));
    let ran = std::iter::once(written).chain(ran).collect();
    assert_eq!(
        sql.held.lock().unwrap().sent,
        [vec![read.clone()], vec![made], vec![read], ran]
    );
}

#[test]
fn a_login_that_may_make_no_table_starts_on_a_database_that_has_them() {
    let sql = Migrated {
        reading: true,
        ..Migrated::holding(&[(1, "notes"), (2, "tags")])
    };
    assert_eq!(now(migrate(&sql, "acme", &migrations())), Ok(0));
    let sql = Migrated {
        reading: true,
        ..Migrated::default()
    };
    assert_eq!(
        now(migrate(&sql, "acme", &migrations())),
        Err(MigrateError::Unread(StoreError::refused(
            "permission denied"
        ))),
        "why the table could not be made says more than that it is not there"
    );
}

#[test]
fn a_migration_another_program_ran_first_is_not_run_again() {
    let sql = Migrated::default().in_trouble(Trouble::Beaten("notes"));
    assert_eq!(now(migrate(&sql, "acme", &migrations())), Ok(1));
    assert_eq!(sql.ran(), RAN[2..]);
}

#[test]
fn a_migration_another_program_ran_first_in_its_place_is_told() {
    let sql = Migrated::default().in_trouble(Trouble::Beaten("drafts"));
    assert_eq!(
        now(migrate(&sql, "acme", &migrations())),
        Err(MigrateError::Replaced {
            number: 1,
            name: "notes".to_owned(),
            ran: "drafts".to_owned(),
        })
    );
    assert_eq!(sql.ran().len(), 0);
}

#[test]
fn a_migration_that_was_kept_before_the_connection_broke_is_not_run_again() {
    let sql = Migrated::default().in_trouble(Trouble::Broken);
    assert_eq!(now(migrate(&sql, "acme", &migrations())), Ok(1));
    assert_eq!(sql.ran(), RAN);
}

#[test]
fn a_migration_that_fails_is_named_and_those_before_it_stay() {
    let [notes, _] = migrations();
    let failing = [notes, Migration::new("tags", ["CREATE TABLE tags", "FAIL"])];
    let sql = Migrated::default();
    let failed = MigrateError::Failed {
        number: 2,
        name: "tags".to_owned(),
        error: StoreError::refused("near \"FAIL\": syntax error"),
    };
    assert_eq!(now(migrate(&sql, "acme", &failing)), Err(failed.clone()));
    assert_eq!(now(migrate(&sql, "acme", &failing)), Err(failed));
    assert_eq!(sql.ran(), RAN[..2]);
    assert_eq!(now(migrate(&sql, "acme", &migrations())), Ok(1));
    assert_eq!(sql.ran(), RAN);
}

#[test]
fn a_database_that_went_away_is_why_a_migration_failed() {
    let sql = Migrated::default().in_trouble(Trouble::Gone);
    assert_eq!(
        now(migrate(&sql, "acme", &migrations())),
        Err(MigrateError::Failed {
            number: 1,
            name: "notes".to_owned(),
            error: StoreError::unavailable("the connection broke"),
        })
    );
}

#[test]
fn a_database_laid_out_by_other_migrations_is_refused() {
    let refused = |rows: &[(i64, &str)]| {
        let sql = Migrated::holding(rows);
        let refused = now(migrate(&sql, "acme", &migrations())).unwrap_err();
        assert_eq!(sql.ran().len(), 0);
        refused
    };
    assert_eq!(
        refused(&[(1, "notes"), (2, "drafts")]),
        MigrateError::Replaced {
            number: 2,
            name: "tags".to_owned(),
            ran: "drafts".to_owned(),
        }
    );
    assert_eq!(
        refused(&[(1, "notes"), (2, "tags"), (3, "drafts")]),
        MigrateError::Newer { ran: 3, known: 2 }
    );
    assert_eq!(refused(&[(1, "notes"), (3, "tags")]), MigrateError::Foreign);
    let sql = Migrated::holding(&[]);
    sql.held.lock().unwrap().rows = Some(vec![vec![1.into(), 2.into()]]);
    assert_eq!(
        now(migrate(&sql, "acme", &migrations())),
        Err(MigrateError::Foreign)
    );
}

#[test]
fn each_error_has_a_kind_and_reads_as_a_sentence() {
    use std::error::Error as _;

    let error = || StoreError::refused("no");
    let name = || "tags".to_owned();
    for (error, kind, said, caused) in [
        (
            MigrateError::Unread(error()),
            "unread",
            "which migrations ran could not be read: the store refused: no",
            true,
        ),
        (
            MigrateError::Foreign,
            "foreign",
            "the table lunarlight_migrations does not hold a list of migrations that ran",
            false,
        ),
        (
            MigrateError::Replaced {
                number: 2,
                name: name(),
                ran: "drafts".to_owned(),
            },
            "replaced",
            "migration 2 is \"tags\" here, and \"drafts\" ran in its place",
            false,
        ),
        (
            MigrateError::Newer { ran: 3, known: 2 },
            "newer",
            "3 migrations ran and this program knows 2; run the newer program",
            false,
        ),
        (
            MigrateError::Newer { ran: 1, known: 0 },
            "newer",
            "1 migration ran and this program knows 0; run the newer program",
            false,
        ),
        (
            MigrateError::Failed {
                number: 2,
                name: name(),
                error: error(),
            },
            "failed",
            "migration 2, \"tags\", failed: the store refused: no",
            true,
        ),
    ] {
        assert_eq!(error.kind(), kind);
        assert_eq!(error.to_string(), said);
        assert_eq!(
            lunarlight_said::Says::said(&error).id(),
            format!("store.migrate.{kind}")
        );
        assert_eq!(error.source().is_some(), caused, "{said}");
    }
}
