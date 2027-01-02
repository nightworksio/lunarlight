//! The suite every SQL database passes, proved on one that does and on the same
//! one with one flaw at a time.

use lunarlight_store::{Answer, Answers, Dialect, Sql, Statement, StoreError, Value};
use lunarlight_store_sqlite::SqliteSql;
use lunarlight_testkit::conformance::{Spread, sql_conformance};

/// The write some flaws are about.
const ROW: &str = "INSERT INTO lunarlight_conformance (id) VALUES (1)";

/// One way a database is written wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flaw {
    /// It says it speaks another SQL than it does.
    MistakesItself,
    /// It answers that what it refused was done.
    HidesRefusals,
    /// It runs a write again when nobody asked.
    WritesTwice,
    /// It keeps a write of a transaction it refused.
    KeepsAWrite,
    /// It writes down no migration that ran.
    ForgetsMigrations,
    /// It runs each statement in a transaction of its own.
    KeepsHalf,
    /// It reads bytes back as text.
    ReadsText,
    /// It binds the last value to the first parameter.
    BindsBackwards,
    /// It counts the rows it answers with as changed.
    CountsRows,
    /// It answers every statement but the last.
    LeavesTheLast,
    /// It counts what a foreign key deleted.
    CountsCascades,
    /// It keeps no foreign key.
    KeepsNoForeignKey,
    /// It runs every statement of a text.
    RunsScripts,
    /// It lets a `COMMIT` end its transaction, and runs the rest in another.
    EndsEarly,
    /// It makes do with the values it is given.
    MakesDo,
    /// It says which value it could not read.
    QuotesValues,
    /// It says it could not be reached when it refused.
    BlamesTheNetwork,
    /// It looks whether a row is there and answers that it changed it.
    LooksFirst,
    /// It loses the second of two writes.
    LosesWrites,
    /// It reads a write's condition before the write, and so takes from a
    /// count past nought.
    TakesPastNought,
    /// It keeps nothing of what was said of a refusal.
    SaysNothing,
    /// It names no column.
    NamesNothing,
    /// It names its columns in the order of the alphabet.
    SortsNames,
    /// It names two columns of one name once, and keeps both values.
    NamesOnce,
    /// It names a column of a statement asked what it changed.
    NamesACount,
    /// It names its columns the shortest name first, so those of a `*` come
    /// in another order than the table's.
    NamesShortestFirst,
    /// It names a column `t` that `AS` called `said`.
    ForgetsAs,
    /// It hands the values of a row over the last first, under names in
    /// their order.
    TurnsRows,
    /// It names the columns of a statement that returned no row the last
    /// first.
    TurnsTheNamesOfNoRow,
    /// It reads every row where a statement asked for those past the eighth.
    ReadsPastWhere,
    /// It tells two columns of one name apart by a name of its own.
    TellsTwinsApart,
    /// It gives no name to an expression that `AS` named nothing.
    NamesNoExpression,
    /// It names an expression that `AS` named nothing as the first column.
    BorrowsAName,
}

/// SQLite with one flaw.
struct Flawed(SqliteSql, Flaw);

impl Flawed {
    fn is(&self, flaw: Flaw) -> bool {
        self.1 == flaw
    }

    /// `statement` as the flawed database runs it, which may be as several or not
    /// at all.
    fn bent(&self, mut statement: Statement) -> Vec<Statement> {
        let sql = &statement.sql;
        match self.1 {
            Flaw::ForgetsMigrations if sql.starts_with("INSERT INTO lunarlight_migrations") => {
                statement.sql = sql.replace(
                    "INSERT INTO lunarlight_migrations (history, number, name) VALUES",
                    "SELECT",
                );
            }
            Flaw::WritesTwice if sql == ROW => return vec![statement.clone(), statement],
            Flaw::BindsBackwards => statement.params.reverse(),
            Flaw::KeepsNoForeignKey => {
                statement.sql = sql.replace(
                    "REFERENCES lunarlight_conformance (id) ON DELETE CASCADE",
                    "",
                );
            }
            Flaw::RunsScripts if statement.params.is_empty() => {
                let parts = sql.split(';');
                return parts
                    .map(|part| Statement {
                        sql: part.to_owned(),
                        ..statement.clone()
                    })
                    .collect();
            }
            Flaw::MakesDo => {
                let expected = (1..9).take_while(|place| sql.contains(&Dialect::Sqlite.at(*place)));
                statement.params.resize(expected.count(), Value::Null);
            }
            Flaw::LosesWrites if sql.contains("n + 1") => {
                statement.sql = sql.replace("n + 1", "max(n, 1)");
            }
            Flaw::ReadsPastWhere => statement.sql = sql.replace(" WHERE id > 8", ""),
            Flaw::TakesPastNought => statement.sql = sql.replace(" AND n > 0", ""),
            _ => {}
        }
        vec![statement]
    }

    fn answer(&self, mut answer: Answer, asked: Answers) -> Answer {
        match self.1 {
            Flaw::ReadsText => {
                for value in answer.rows.iter_mut().flatten() {
                    if let Value::Bytes(bytes) = value {
                        *value = String::from_utf8_lossy(bytes).into_owned().into();
                    }
                }
            }
            Flaw::CountsRows => answer.changed += u64::try_from(answer.rows.len()).unwrap(),
            Flaw::CountsCascades => answer.changed *= 3,
            Flaw::LooksFirst if asked == Answers::Changes => answer.changed = 1,
            Flaw::NamesNothing => answer.names.clear(),
            Flaw::SortsNames => answer.names.sort(),
            Flaw::NamesOnce => answer.names.dedup(),
            Flaw::NamesACount if asked == Answers::Changes => answer.names = vec!["t".to_owned()],
            Flaw::NamesShortestFirst => answer.names.sort_by_key(String::len),
            Flaw::ForgetsAs if answer.names == ["said"] => answer.names = vec!["t".to_owned()],
            Flaw::TurnsRows => {
                for row in &mut answer.rows {
                    row.reverse();
                }
            }
            Flaw::TurnsTheNamesOfNoRow if answer.rows.is_empty() => answer.names.reverse(),
            Flaw::TellsTwinsApart if answer.names == ["id", "id"] => {
                answer.names = vec!["id".to_owned(), "id:1".to_owned()];
            }
            Flaw::NamesNoExpression => {
                let unnamed = answer.names.iter_mut().filter(|name| name.contains('+'));
                unnamed.for_each(String::clear);
            }
            Flaw::BorrowsAName => {
                let first = answer.names.first().cloned().unwrap_or_default();
                let unnamed = answer.names.iter_mut().filter(|name| name.contains('+'));
                unnamed.for_each(|name| name.clone_from(&first));
            }
            _ => {}
        }
        answer
    }
}

impl Sql for Flawed {
    fn dialect(&self) -> Dialect {
        if self.is(Flaw::MistakesItself) {
            return Dialect::Postgres;
        }
        self.0.dialect()
    }

    async fn transaction(&self, statements: Vec<Statement>) -> Result<Vec<Answer>, StoreError> {
        let quoted = statements.iter().flat_map(|statement| &statement.params);
        let quoted: Vec<String> = quoted
            .filter_map(|value| match value {
                Value::Text(text) => Some(text.clone()),
                _ => None,
            })
            .collect();
        let asked: Vec<Answers> = statements
            .iter()
            .map(|statement| statement.answers)
            .collect();
        let bent: Vec<Statement> = statements
            .into_iter()
            .flat_map(|one| self.bent(one))
            .collect();
        let transactions = if self.is(Flaw::KeepsHalf) {
            bent.into_iter().map(|statement| vec![statement]).collect()
        } else if self.is(Flaw::EndsEarly) {
            let ends = |statement: &Statement| statement.sql == "COMMIT";
            bent.split(ends).map(<[Statement]>::to_vec).collect()
        } else {
            vec![bent]
        };
        let mut answers = Vec::new();
        for transaction in transactions {
            let writes = transaction.iter().any(|statement| statement.sql == ROW);
            match self.0.transaction(transaction).await {
                Ok(answered) => answers.extend(answered),
                Err(_) if self.is(Flaw::HidesRefusals) => {}
                Err(error) => {
                    if writes && self.is(Flaw::KeepsAWrite) {
                        self.0
                            .transaction(vec![Statement::change(ROW, vec![])])
                            .await?;
                    }
                    return Err(match self.1 {
                        Flaw::QuotesValues => {
                            StoreError::refused(format!("{error}: {}", quoted.join(" ")))
                        }
                        Flaw::BlamesTheNetwork => StoreError::unavailable(error),
                        Flaw::SaysNothing => StoreError::new(error.failed(), error.reason()),
                        _ => error,
                    });
                }
            }
        }
        if self.is(Flaw::LeavesTheLast) {
            answers.pop();
        }
        Ok(answers
            .into_iter()
            .zip(asked)
            .map(|(answer, asked)| self.answer(answer, asked))
            .collect())
    }
}

/// A database that outlives the run is run again as it is, and keeps the
/// migrations that are not the suite's.
#[tokio::test]
async fn a_database_passes_again_and_again_and_keeps_what_else_it_holds() {
    let sql = SqliteSql::in_memory().unwrap();
    sql_conformance().run(&sql).await.unwrap();
    let another = [lunarlight_store::Migration::new(
        "notes",
        ["CREATE TABLE notes (id BIGINT)"],
    )];
    assert_eq!(
        lunarlight_store::migrate(&sql, "acme", &another).await,
        Ok(1)
    );
    sql_conformance().run(&sql).await.unwrap();
    assert_eq!(
        lunarlight_store::migrate(&sql, "acme", &another).await,
        Ok(0)
    );
}

/// Holds the suite to failing each of `cases` over a database that has
/// `flaw`.
async fn failing(flaw: Flaw, cases: &[&str]) {
    let flawed = Flawed(SqliteSql::in_memory().unwrap(), flaw);
    let failures = sql_conformance().run(&flawed).await.unwrap_err();
    for case in cases {
        assert!(
            failures.cases().any(|failed| failed == *case),
            "{flaw:?} did not fail \"{case}\": {failures}"
        );
    }
}

#[tokio::test]
async fn each_flaw_fails_the_case_that_is_about_it() {
    for (flaw, fails) in [
        (
            Flaw::MistakesItself,
            &[
                "a parameter is the one its number names",
                "an error quotes no value",
            ][..],
        ),
        (
            Flaw::HidesRefusals,
            &[
                "of programs migrating at once one runs each migration",
                "a migration that fails leaves nothing",
                "a transaction that is refused as it ends keeps nothing",
                "a text of two statements is refused",
            ],
        ),
        (
            Flaw::WritesTwice,
            &["of programs migrating at once one runs each migration"],
        ),
        (
            Flaw::KeepsAWrite,
            &["a migration that fails leaves nothing"],
        ),
        (
            Flaw::ForgetsMigrations,
            &["of programs migrating at once one runs each migration"],
        ),
        (
            Flaw::KeepsHalf,
            &[
                "a migration that fails leaves nothing",
                "a transaction that is refused keeps nothing",
            ],
        ),
        (Flaw::ReadsText, &["a value is read back as it was bound"]),
        (
            Flaw::BindsBackwards,
            &[
                "a parameter is the one its number names",
                "a value cast as what it is goes where another type is",
            ],
        ),
        (Flaw::CountsRows, &["a statement answers what it was asked"]),
        (
            Flaw::LeavesTheLast,
            &["a statement answers what it was asked"],
        ),
        (
            Flaw::CountsCascades,
            &["a row a foreign key deleted is not counted"],
        ),
        (
            Flaw::KeepsNoForeignKey,
            &["a row a foreign key deleted is not counted"],
        ),
        (Flaw::RunsScripts, &["a text of two statements is refused"]),
        (
            Flaw::EndsEarly,
            &["a statement that ends the transaction is refused"],
        ),
        (
            Flaw::MakesDo,
            &["a statement with too few or too many values is refused"],
        ),
        (Flaw::QuotesValues, &["an error quotes no value"]),
        (
            Flaw::BlamesTheNetwork,
            &["a transaction that is refused keeps nothing"],
        ),
        (
            Flaw::LooksFirst,
            &[
                "of writers replacing one version one wins",
                "of racers taking from one count none takes what is not there",
            ],
        ),
        (Flaw::LosesWrites, &["no write of a race is lost"]),
        (
            Flaw::SaysNothing,
            &["a column no value holds is refused and named"],
        ),
    ] {
        failing(flaw, fails).await;
    }
}

/// Holds the suite to failing `case` over a database that has `flaw`, and for
/// the reason `why`: a case is several claims, and a flaw is about one.
async fn failing_as(flaw: Flaw, case: &str, why: &str) {
    let flawed = Flawed(SqliteSql::in_memory().unwrap(), flaw);
    let failures = sql_conformance()
        .run(&flawed)
        .await
        .unwrap_err()
        .to_string();
    let line = format!("- {case}: {why}");
    assert!(
        failures.lines().any(|failed| failed == line),
        "{flaw:?} did not fail \"{case}\" as \"{why}\": {failures}"
    );
}

#[tokio::test]
async fn each_flaw_of_an_answer_s_names_fails_what_its_case_says_of_it() {
    const ORDER: &str = "an answer names its columns in their order";
    const TWINS: &str = "two columns of one name are named as the database gives them";
    const EXPRESSION: &str = "an expression is named by as or by the database";
    const LISTED: &str = "columns are not named in the order the statement lists them";
    const NO_ROW: &str = "a statement that returned no row named other columns than its own";
    const UNNAMED: &str = "an expression without a name of its own took another's or none";
    for (flaw, case, why) in [
        (Flaw::NamesNothing, ORDER, LISTED),
        (
            Flaw::NamesNothing,
            TWINS,
            "two columns of one name are not each named by it",
        ),
        (
            Flaw::NamesNothing,
            EXPRESSION,
            "an expression was given no name",
        ),
        (Flaw::SortsNames, ORDER, LISTED),
        (
            Flaw::NamesOnce,
            TWINS,
            "a row has another count of values than its answer has names",
        ),
        (
            Flaw::NamesACount,
            ORDER,
            "a statement asked what it changed named a column",
        ),
        (
            Flaw::NamesShortestFirst,
            ORDER,
            "the columns of a * are not named in the order of the table",
        ),
        (
            Flaw::ForgetsAs,
            ORDER,
            "a column is not named as AS named it",
        ),
        (Flaw::TurnsRows, ORDER, LISTED),
        (Flaw::TurnsTheNamesOfNoRow, ORDER, NO_ROW),
        (Flaw::ReadsPastWhere, ORDER, NO_ROW),
        (
            Flaw::TellsTwinsApart,
            TWINS,
            "two columns of one name are not each named by it",
        ),
        (Flaw::NamesNoExpression, EXPRESSION, UNNAMED),
        (Flaw::BorrowsAName, EXPRESSION, UNNAMED),
    ] {
        failing_as(flaw, case, why).await;
    }
}

/// A count taken past nought and racers counted as winners who took nothing
/// are each told by their own claim of the case.
#[tokio::test]
async fn each_flaw_of_a_race_on_a_count_fails_what_its_case_says_of_it() {
    const TAKEN: &str = "of racers taking from one count none takes what is not there";
    failing_as(
        Flaw::TakesPastNought,
        TAKEN,
        "the count was taken past nought",
    )
    .await;
    failing_as(Flaw::LooksFirst, TAKEN, "other than the count's racers won").await;
}

/// Two databases in memory are not one, so the transactions are seen to take
/// turns.
#[tokio::test]
async fn transactions_take_turns_on_the_connections_they_are_spread_over() {
    let (one, other) = (
        SqliteSql::in_memory().unwrap(),
        SqliteSql::in_memory().unwrap(),
    );
    let sql = Spread::new(one, other);
    assert_eq!(sql.dialect(), Dialect::Sqlite);
    let count = || {
        vec![Statement::query(
            "SELECT count(*) FROM sqlite_master",
            vec![],
        )]
    };
    let made = || vec![Statement::change("CREATE TABLE notes (id BIGINT)", vec![])];
    sql.transaction(made()).await.unwrap();
    let mut counted = Vec::new();
    for _ in 0..3 {
        counted.extend(sql.transaction(count()).await.unwrap());
    }
    let counted: Vec<Vec<Vec<Value>>> = counted.into_iter().map(|answer| answer.rows).collect();
    let counts = [0, 1, 0].map(|count| vec![vec![Value::from(count)]]);
    assert_eq!(counted, counts);
}
