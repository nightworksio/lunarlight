//! What every SQL database does.

use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};

use lunarlight_store::{
    Answer, Dialect, EXACT_INTEGER, FailedKind, Migration, Said, Sql, Statement, StoreError,
    Unreadable, Value, migrate,
};

use super::{Failure, ensure, together};

crate::suite! {
    /// What every [`Sql`] does: it binds each kind of value and reads it back,
    /// names the column it would not read, answers each statement as it was
    /// asked, names the columns of the rows it answers with, keeps all of a
    /// transaction or none of it, lets one of several
    /// writers win, holds a read that a write depends on in the write's own
    /// statement, lets no statement end its transaction early, quotes no
    /// value in an error, and is migrated once by programs that start
    /// together.
    ///
    /// An integer is a `bigint` and a text a `text` to every one, so a
    /// statement that casts a parameter to that, and then to the type it
    /// needs, runs on each. One without the cast runs where the database
    /// decides what a parameter is, and is refused where the host does.
    ///
    /// The suite makes the table `lunarlight_conformance`, drops it before each
    /// case, and leaves the last one behind. Run it over a [`Spread`] as well where
    /// a database has more than one connection: a race between two of them is
    /// another race than one between two callers of the same.
    pub fn sql_conformance<S: Sql>:
        of_programs_migrating_at_once_one_runs_each_migration,
        a_migration_that_fails_leaves_nothing,
        a_value_is_read_back_as_it_was_bound,
        a_column_no_value_holds_is_refused_and_named,
        a_parameter_is_the_one_its_number_names,
        a_value_cast_as_what_it_is_goes_where_another_type_is,
        a_statement_answers_what_it_was_asked,
        an_answer_names_its_columns_in_their_order,
        two_columns_of_one_name_are_named_as_the_database_gives_them,
        an_expression_is_named_by_as_or_by_the_database,
        a_row_a_foreign_key_deleted_is_not_counted,
        a_transaction_that_is_refused_keeps_nothing,
        a_transaction_that_is_refused_as_it_ends_keeps_nothing,
        a_text_of_two_statements_is_refused,
        a_statement_that_ends_the_transaction_is_refused,
        a_statement_with_too_few_or_too_many_values_is_refused,
        an_error_quotes_no_value,
        of_writers_replacing_one_version_one_wins,
        no_write_of_a_race_is_lost,
        of_racers_taking_from_one_count_none_takes_what_is_not_there,
}

/// How many callers race for one row.
const RACERS: usize = 4;

/// What a count holds that each of them takes one from: fewer than they are.
const TAKERS: i64 = 2;

/// Text past ASCII, so a database that keeps another encoding fails, with what
/// ends a statement whose values are part of it.
const TEXT: &str = "h\u{e9}llo \u{2713} ?1 $1 '); DROP TABLE lunarlight_conformance; --";

fn change(sql: &str) -> Statement {
    Statement::change(sql, vec![])
}

fn query(sql: &str) -> Statement {
    Statement::query(sql, vec![])
}

/// Makes the suite's table anew, with `columns`.
async fn made<S: Sql>(sql: &S, columns: &str) -> Result<(), StoreError> {
    let made = format!("CREATE TABLE lunarlight_conformance ({columns})");
    let dropped = change("DROP TABLE IF EXISTS lunarlight_conformance");
    sql.transaction(vec![dropped, change(&made)]).await?;
    Ok(())
}

/// The one integer that `statement` answers with.
async fn integer<S: Sql>(sql: &S, statement: &str) -> Result<Option<i64>, StoreError> {
    let answers = sql.transaction(vec![query(statement)]).await?;
    let mut values = answers.into_iter().flat_map(|answer| answer.rows).flatten();
    Ok(match (values.next(), values.next()) {
        (Some(Value::Integer(integer)), None) => Some(integer),
        _ => None,
    })
}

/// Whether the database refuses `statements`, as it does what can never work.
async fn refused<S: Sql>(sql: &S, statements: Vec<Statement>) -> Result<StoreError, Failure> {
    match sql.transaction(statements).await {
        Err(error) if error.failed() == FailedKind::Refused => Ok(error),
        Err(error) => Err(error.into()),
        Ok(_) => Err(Failure::new("it was not refused")),
    }
}

/// The first migration makes a table, and the second writes a row to it, which a
/// second run of it would write again.
fn migrations(second: &[&str]) -> [Migration; 2] {
    let made = "CREATE TABLE lunarlight_conformance (id BIGINT)";
    [
        Migration::new("make the table", [made]),
        Migration::new("write a row", second.iter().copied()),
    ]
}

const ROW: &str = "INSERT INTO lunarlight_conformance (id) VALUES (1)";

/// The history the suite's migrations are written down in.
const HISTORY: &str = "lunarlight-conformance";

/// Puts the database where no migration of the suite's ran.
async fn unmigrated<S: Sql>(sql: &S) -> Result<(), StoreError> {
    sql.transaction(vec![change("DROP TABLE IF EXISTS lunarlight_conformance")])
        .await?;
    let forget = format!(
        "DELETE FROM lunarlight_migrations WHERE history = {}",
        sql.dialect().at(1)
    );
    // Whoever migrates first makes that table, and several may at once. So it is
    // not made here, and where there is none there is nothing to forget.
    drop(
        sql.transaction(vec![Statement::change(forget, vec![HISTORY.into()])])
            .await,
    );
    Ok(())
}

async fn of_programs_migrating_at_once_one_runs_each_migration<S: Sql>(
    sql: &S,
) -> Result<(), Failure> {
    unmigrated(sql).await?;
    let migrations = migrations(&[ROW]);
    let racers = (0..RACERS).map(|_| migrate(sql, HISTORY, &migrations));
    let ran = together(racers).await;
    let ran: usize = ran.into_iter().sum::<Result<_, _>>()?;
    ensure(
        ran == migrations.len(),
        "a migration was run more than once, or not at all",
    )?;
    ensure(
        integer(sql, "SELECT count(*) FROM lunarlight_conformance").await? == Some(1),
        "a migration that ran once wrote other than one row",
    )?;
    ensure(
        migrate(sql, HISTORY, &migrations).await? == 0,
        "a migration that ran was run again",
    )
}

async fn a_migration_that_fails_leaves_nothing<S: Sql>(sql: &S) -> Result<(), Failure> {
    unmigrated(sql).await?;
    let failing = [ROW, "CREATE TABLE lunarlight_conformance (id BIGINT)"];
    ensure(
        migrate(sql, HISTORY, &migrations(&failing)).await.is_err(),
        "a migration that makes a table twice did not fail",
    )?;
    ensure(
        integer(sql, "SELECT count(*) FROM lunarlight_conformance").await? == Some(0),
        "a migration that failed kept a statement it ran before that",
    )?;
    ensure(
        migrate(sql, HISTORY, &migrations(&[ROW])).await? == 1,
        "a migration that was put right did not run, or not alone",
    )
}

async fn a_value_is_read_back_as_it_was_bound<S: Sql>(sql: &S) -> Result<(), Failure> {
    let dialect = sql.dialect();
    let bytes = match dialect {
        Dialect::Sqlite => "BLOB",
        Dialect::Postgres => "BYTEA",
    };
    made(
        sql,
        &format!("id BIGINT PRIMARY KEY, n BIGINT, t TEXT, b {bytes}"),
    )
    .await?;
    let rows: Vec<Vec<Value>> = vec![
        vec![
            1.into(),
            EXACT_INTEGER.into(),
            TEXT.into(),
            vec![0, 0xff, b'\n', 0x80].into(),
        ],
        vec![2.into(), (-EXACT_INTEGER).into(), "".into(), vec![].into()],
        vec![3.into(), Value::Null, Value::Null, Value::Null],
    ];
    let insert = format!(
        "INSERT INTO lunarlight_conformance (id, n, t, b) VALUES ({}, {}, {}, {})",
        dialect.at(1),
        dialect.at(2),
        dialect.at(3),
        dialect.at(4)
    );
    let inserts = rows
        .iter()
        .map(|row| Statement::change(&insert, row.clone()));
    sql.transaction(inserts.collect()).await?;
    let read = query("SELECT id, n, t, b FROM lunarlight_conformance ORDER BY id");
    let read = Answer::first(sql.transaction(vec![read]).await?);
    ensure(read.rows == rows, "a row has another value than was bound")
}

/// A fraction is no [`Value`], so a column of one is refused, and what was
/// said of the refusal names the column by its place and its name, and
/// what it held as a fraction or by its type: a caller words the refusal
/// from it, where the reason names the statement alone.
async fn a_column_no_value_holds_is_refused_and_named<S: Sql>(sql: &S) -> Result<(), Failure> {
    let error = refused(sql, vec![query("SELECT 1 AS id, 1.5 AS price")]).await?;
    let column = error.said().and_then(Said::column);
    ensure(
        column.is_some_and(|column| (column.index, column.name.as_str()) == (1, "price")),
        "the column that was not read is not named by its place and its name",
    )?;
    ensure(
        column.is_some_and(|column| {
            matches!(column.held, Unreadable::Fraction | Unreadable::Type(_))
        }),
        "a column of a fraction is said to hold another kind",
    )
}

async fn a_parameter_is_the_one_its_number_names<S: Sql>(sql: &S) -> Result<(), Failure> {
    made(sql, "id BIGINT PRIMARY KEY, n BIGINT, m BIGINT").await?;
    let (one, two) = (sql.dialect().at(1), sql.dialect().at(2));
    let insert =
        format!("INSERT INTO lunarlight_conformance (id, n, m) VALUES ({two}, {one}, {two})");
    let read = query("SELECT id, n, m FROM lunarlight_conformance");
    let answers = sql
        .transaction(vec![
            Statement::change(insert, vec![7.into(), 9.into()]),
            read,
        ])
        .await?;
    let read = answers.get(1).map(|answer| answer.rows.as_slice());
    let bound: [Vec<Value>; 1] = [vec![9.into(), 7.into(), 9.into()]];
    ensure(
        read == Some(bound.as_slice()),
        "a parameter took another value than the one at its number",
    )
}

/// A host binds a value as the one type it has, and a database reads it as the
/// one the statement needs: what both take is the value cast to its own type
/// first.
async fn a_value_cast_as_what_it_is_goes_where_another_type_is<S: Sql>(
    sql: &S,
) -> Result<(), Failure> {
    made(sql, "id INTEGER PRIMARY KEY, n INTEGER").await?;
    let insert = format!(
        "INSERT INTO lunarlight_conformance (id, n) \
         VALUES (CAST(CAST({} AS BIGINT) AS INTEGER), CAST(CAST({} AS TEXT) AS INTEGER))",
        sql.dialect().at(1),
        sql.dialect().at(2)
    );
    let answers = sql
        .transaction(vec![
            Statement::change(insert, vec![7.into(), "41".into()]),
            query("SELECT id, n FROM lunarlight_conformance"),
        ])
        .await?;
    let read = answers.get(1).map(|answer| answer.rows.as_slice());
    let bound: [Vec<Value>; 1] = [vec![7.into(), 41.into()]];
    ensure(
        read == Some(bound.as_slice()),
        "a value cast to its own type and then to another was written as another",
    )
}

async fn a_statement_answers_what_it_was_asked<S: Sql>(sql: &S) -> Result<(), Failure> {
    made(sql, "id BIGINT PRIMARY KEY, t TEXT").await?;
    let statements = vec![
        change("INSERT INTO lunarlight_conformance (id, t) VALUES (1, 'a'), (2, 'b')"),
        change("CREATE INDEX lunarlight_conformance_t ON lunarlight_conformance (t)"),
        change("UPDATE lunarlight_conformance SET t = 'c' WHERE id > 8"),
        change("UPDATE lunarlight_conformance SET t = 'c' WHERE id = 2"),
        query("INSERT INTO lunarlight_conformance (id, t) VALUES (3, 'd') RETURNING id"),
        change("INSERT INTO lunarlight_conformance (id, t) VALUES (4, 'e') RETURNING id"),
        change("DELETE FROM lunarlight_conformance WHERE id > 2"),
        query("SELECT id, t FROM lunarlight_conformance ORDER BY id"),
        query("SELECT id FROM lunarlight_conformance WHERE id > 8"),
    ];
    let answers = [
        Answer::changed(2),
        Answer::changed(0),
        Answer::changed(0),
        Answer::changed(1),
        Answer::rows(vec![vec![3.into()]]),
        Answer::changed(1),
        Answer::changed(2),
        Answer::rows(vec![vec![1.into(), "a".into()], vec![2.into(), "c".into()]]),
        Answer::rows(vec![]),
    ];
    let answered = sql.transaction(statements).await?;
    // Its rows and its count: what it names its columns is a case of its
    // own.
    let wrong = (1..)
        .zip(answered.iter().zip(&answers))
        .find(|(_, (answered, answer))| {
            answered.rows != answer.rows || answered.changed != answer.changed
        });
    if let Some((place, _)) = wrong {
        let why = format!("statement {place} did not answer its rows alone or its count alone");
        return Err(Failure::new(why));
    }
    ensure(
        answered.len() == answers.len(),
        "a statement was not answered",
    )
}

/// Whether `answer` is the one `row` under `names`: a value under the name of
/// the one beside it is as wrong as another name.
fn one_row(answer: &Answer, names: &[&str], row: Vec<Value>) -> bool {
    answer.names == names && answer.rows == [row]
}

/// The rows come under the names the statement gives their columns, which a
/// caller reads them by: in the order it lists them, in the table's for a
/// `*`, and under the name `AS` gave.
async fn an_answer_names_its_columns_in_their_order<S: Sql>(sql: &S) -> Result<(), Failure> {
    made(sql, "id BIGINT PRIMARY KEY, t TEXT").await?;
    let answers = sql
        .transaction(vec![
            change("INSERT INTO lunarlight_conformance (id, t) VALUES (1, 'a') RETURNING t"),
            query("SELECT t, id FROM lunarlight_conformance"),
            query("SELECT * FROM lunarlight_conformance"),
            query("UPDATE lunarlight_conformance SET t = 'b' RETURNING t AS said"),
            query("SELECT t, id FROM lunarlight_conformance WHERE id > 8"),
        ])
        .await?;
    let [counted, listed, every, returned, none] = answers.as_slice() else {
        return Err(Failure::new("a statement was not answered"));
    };
    ensure(
        counted.names.is_empty(),
        "a statement asked what it changed named a column",
    )?;
    ensure(
        one_row(listed, &["t", "id"], vec!["a".into(), 1.into()]),
        "columns are not named in the order the statement lists them",
    )?;
    ensure(
        one_row(every, &["id", "t"], vec![1.into(), "a".into()]),
        "the columns of a * are not named in the order of the table",
    )?;
    ensure(
        one_row(returned, &["said"], vec!["b".into()]),
        "a column is not named as AS named it",
    )?;
    // A database that hands a row over by its names has none to tell where
    // no row was returned.
    ensure(
        none.rows.is_empty() && (none.names.is_empty() || none.names == ["t", "id"]),
        "a statement that returned no row named other columns than its own",
    )
}

/// Each value of a row has a name, so a caller that reads by name never
/// reads the value beside the one it asked for. A database that hands a row
/// over by its names hands over one column of each, with one name.
async fn two_columns_of_one_name_are_named_as_the_database_gives_them<S: Sql>(
    sql: &S,
) -> Result<(), Failure> {
    made(sql, "id BIGINT PRIMARY KEY").await?;
    let answers = sql
        .transaction(vec![
            change("INSERT INTO lunarlight_conformance (id) VALUES (1)"),
            query("SELECT id, id FROM lunarlight_conformance"),
        ])
        .await?;
    let answer = answers.get(1).cloned().unwrap_or_default();
    let (names, rows) = (answer.names, answer.rows);
    ensure(
        matches!(names.len(), 1 | 2) && names.iter().all(|name| name == "id"),
        "two columns of one name are not each named by it",
    )?;
    let row: Vec<Value> = names.iter().map(|_| 1.into()).collect();
    ensure(
        rows == [row],
        "a row has another count of values than its answer has names",
    )
}

/// What `AS` calls an expression is its name everywhere. Without one a
/// database calls it what it likes, which differs between them: a name, and
/// not that of the column beside it.
async fn an_expression_is_named_by_as_or_by_the_database<S: Sql>(sql: &S) -> Result<(), Failure> {
    made(sql, "id BIGINT PRIMARY KEY").await?;
    let answers = sql
        .transaction(vec![
            change("INSERT INTO lunarlight_conformance (id) VALUES (1)"),
            query("SELECT id + 1 AS next, id + 2 FROM lunarlight_conformance"),
        ])
        .await?;
    let answer = answers.get(1).cloned().unwrap_or_default();
    ensure(
        answer.rows == [vec![Value::from(2), 3.into()]],
        "an expression has another value than it works out to",
    )?;
    let [next, other] = answer.names.as_slice() else {
        return Err(Failure::new("an expression was given no name"));
    };
    ensure(next == "next", "an expression is not named as AS named it")?;
    ensure(
        !other.is_empty() && other != next,
        "an expression without a name of its own took another's or none",
    )
}

async fn a_row_a_foreign_key_deleted_is_not_counted<S: Sql>(sql: &S) -> Result<(), Failure> {
    made(
        sql,
        "id BIGINT PRIMARY KEY, parent BIGINT REFERENCES lunarlight_conformance (id) ON DELETE CASCADE",
    )
    .await?;
    let answers = sql
        .transaction(vec![
            change(
                "INSERT INTO lunarlight_conformance (id, parent) VALUES (1, NULL), (2, 1), (3, 1)",
            ),
            change("DELETE FROM lunarlight_conformance WHERE id = 1"),
        ])
        .await?;
    ensure(
        answers.get(1) == Some(&Answer::changed(1)),
        "the count is not of the rows the statement deleted itself",
    )?;
    ensure(
        integer(sql, "SELECT count(*) FROM lunarlight_conformance").await? == Some(0),
        "a foreign key was not kept",
    )
}

/// Whether the table still has the one row it was given.
async fn untouched<S: Sql>(sql: &S) -> Result<(), Failure> {
    ensure(
        integer(sql, "SELECT id FROM lunarlight_conformance").await? == Some(1),
        "a transaction that was refused kept a statement",
    )
}

async fn a_transaction_that_is_refused_keeps_nothing<S: Sql>(sql: &S) -> Result<(), Failure> {
    made(sql, "id BIGINT PRIMARY KEY").await?;
    sql.transaction(vec![change(ROW)]).await?;
    let another = change("INSERT INTO lunarlight_conformance (id) VALUES (2)");
    refused(sql, vec![another.clone(), change(ROW)]).await?;
    refused(sql, vec![another, change("NOT A STATEMENT")]).await?;
    untouched(sql).await
}

/// A constraint may wait for the end of a transaction, when every statement has
/// been answered.
async fn a_transaction_that_is_refused_as_it_ends_keeps_nothing<S: Sql>(
    sql: &S,
) -> Result<(), Failure> {
    made(
        sql,
        "id BIGINT PRIMARY KEY, parent BIGINT REFERENCES lunarlight_conformance (id) DEFERRABLE INITIALLY DEFERRED",
    )
    .await?;
    sql.transaction(vec![change(ROW)]).await?;
    let orphan = "INSERT INTO lunarlight_conformance (id, parent) VALUES (2, 9)";
    refused(sql, vec![change(orphan)]).await?;
    untouched(sql).await
}

/// A second statement in a text is how a value that was spliced into the first
/// does its harm, so a database that takes none is one harm less.
async fn a_text_of_two_statements_is_refused<S: Sql>(sql: &S) -> Result<(), Failure> {
    made(sql, "id BIGINT PRIMARY KEY").await?;
    sql.transaction(vec![change(ROW)]).await?;
    let two = "DELETE FROM lunarlight_conformance; DELETE FROM lunarlight_conformance";
    refused(sql, vec![change(two)]).await?;
    untouched(sql).await
}

/// A statement that ends the transaction it is run in keeps what came before
/// it, however the rest goes, and leaves what follows in no transaction. The
/// store begins and ends its transactions itself, so it refuses one.
async fn a_statement_that_ends_the_transaction_is_refused<S: Sql>(sql: &S) -> Result<(), Failure> {
    made(sql, "id BIGINT PRIMARY KEY").await?;
    sql.transaction(vec![change(ROW)]).await?;
    let another = change("INSERT INTO lunarlight_conformance (id) VALUES (2)");
    refused(sql, vec![another, change("COMMIT"), change(ROW)]).await?;
    untouched(sql).await
}

async fn a_statement_with_too_few_or_too_many_values_is_refused<S: Sql>(
    sql: &S,
) -> Result<(), Failure> {
    made(sql, "id BIGINT PRIMARY KEY").await?;
    sql.transaction(vec![change(ROW)]).await?;
    let insert = format!(
        "INSERT INTO lunarlight_conformance (id) VALUES ({})",
        sql.dialect().at(1)
    );
    for params in [vec![], vec![2.into(), 3.into()]] {
        refused(sql, vec![Statement::change(&insert, params)]).await?;
    }
    untouched(sql).await
}

/// A database quotes what it could not read, and that was bound because it is
/// nobody else's to read.
async fn an_error_quotes_no_value<S: Sql>(sql: &S) -> Result<(), Failure> {
    let fails = match sql.dialect() {
        Dialect::Sqlite => "SELECT json_extract('{}', ?1)",
        Dialect::Postgres => "SELECT CAST(CAST($1 AS TEXT) AS BIGINT)",
    };
    let value = "correct horse battery staple";
    let error = refused(sql, vec![Statement::query(fails, vec![value.into()])]).await?;
    ensure(
        !format!("{error} {error:?}").contains(value),
        "it has the value in it",
    )
}

async fn of_writers_replacing_one_version_one_wins<S: Sql>(sql: &S) -> Result<(), Failure> {
    made(sql, "id BIGINT PRIMARY KEY, version BIGINT").await?;
    let first = change("INSERT INTO lunarlight_conformance (id, version) VALUES (1, 1)");
    sql.transaction(vec![first]).await?;
    let replace = "UPDATE lunarlight_conformance SET version = 2 WHERE id = 1 AND version = 1";
    let racers = (0..RACERS).map(|_| sql.transaction(vec![change(replace)]));
    let answers = together(racers).await;
    let answers = answers.into_iter().collect::<Result<Vec<_>, _>>()?;
    let won: u64 = answers.iter().flatten().map(|answer| answer.changed).sum();
    ensure(won == 1, "other than one of them won")
}

async fn no_write_of_a_race_is_lost<S: Sql>(sql: &S) -> Result<(), Failure> {
    made(sql, "id BIGINT PRIMARY KEY, n BIGINT").await?;
    let first = change("INSERT INTO lunarlight_conformance (id, n) VALUES (1, 0)");
    sql.transaction(vec![first]).await?;
    let counted = "UPDATE lunarlight_conformance SET n = n + 1 WHERE id = 1";
    let racers = (0..RACERS).map(|_| sql.transaction(vec![change(counted), change(counted)]));
    for answer in together(racers).await {
        answer?;
    }
    let expected = i64::try_from(2 * RACERS)?;
    ensure(
        integer(sql, "SELECT n FROM lunarlight_conformance").await? == Some(expected),
        "a write was lost",
    )
}

/// What [`Sql`] promises of a race: a read that a write depends on, in the
/// write's own `WHERE`, is read again under the row's lock. So of racers that
/// each take one from a count of fewer than them, as many win as the count
/// held, and it ends at nought.
async fn of_racers_taking_from_one_count_none_takes_what_is_not_there<S: Sql>(
    sql: &S,
) -> Result<(), Failure> {
    made(sql, "id BIGINT PRIMARY KEY, n BIGINT").await?;
    let first = format!("INSERT INTO lunarlight_conformance (id, n) VALUES (1, {TAKERS})");
    sql.transaction(vec![change(&first)]).await?;
    let taken = "UPDATE lunarlight_conformance SET n = n - 1 WHERE id = 1 AND n > 0";
    let racers = (0..RACERS).map(|_| sql.transaction(vec![change(taken)]));
    let answers = together(racers).await;
    let answers = answers.into_iter().collect::<Result<Vec<_>, _>>()?;
    let won: u64 = answers.iter().flatten().map(|answer| answer.changed).sum();
    ensure(
        integer(sql, "SELECT n FROM lunarlight_conformance").await? == Some(0),
        "the count was taken past nought",
    )?;
    ensure(
        won == u64::try_from(TAKERS)?,
        "other than the count's racers won",
    )
}

/// Two connections to one database as one [`Sql`], whose transactions take turns
/// on them.
#[derive(Debug)]
pub struct Spread<S> {
    one: S,
    other: S,
    turn: AtomicBool,
}

impl<S: Sql> Spread<S> {
    /// The database that `one` and `other` both reach.
    #[must_use]
    pub const fn new(one: S, other: S) -> Self {
        Self {
            one,
            other,
            turn: AtomicBool::new(false),
        }
    }
}

impl<S: Sql> Sql for Spread<S> {
    fn dialect(&self) -> Dialect {
        self.one.dialect()
    }

    fn transaction(
        &self,
        statements: Vec<Statement>,
    ) -> impl Future<Output = Result<Vec<Answer>, StoreError>> + Send {
        let turn = self.turn.fetch_xor(true, Ordering::Relaxed);
        let connection = if turn { &self.other } else { &self.one };
        connection.transaction(statements)
    }
}
