//! A database that answers what a test scripted.

use lunarlight_secret::withheld::withheld_text;
use lunarlight_store::{Answer, Answers, Dialect, Sql, Statement, StoreError};

use crate::awaited::awaited;
use crate::script::{Script, Strayed};

/// A [`Sql`] that answers the transactions a test scripted, each once, and keeps
/// every transaction it was sent.
///
/// It runs no SQL, so it proves nothing about a statement. What it is for is the
/// answer a real database cannot be made to give, such as none at all. Test the
/// rest on SQLite in memory, which `lunarlight-store-sqlite` has.
///
/// A transaction is known by the texts of its statements, and the values bound to
/// them are in [`sent`](Self::sent). One that was not scripted is refused, and the
/// code under test may well carry on after that. So a test ends with
/// [`finish`](Self::finish).
#[derive(Debug)]
pub struct ScriptedSql {
    dialect: Dialect,
    script: Script<Exchange, Vec<Statement>>,
}

#[derive(Debug)]
struct Exchange {
    texts: Vec<String>,
    answer: Result<Vec<Answer>, StoreError>,
}

/// The transaction in a line, without a credential that is in a text after all.
fn shown(texts: &[String]) -> String {
    withheld_text(&texts.join("; "))
}

impl ScriptedSql {
    /// A database that speaks `dialect`.
    #[must_use]
    pub fn new(dialect: Dialect) -> Self {
        Self {
            dialect,
            script: Script::default(),
        }
    }

    /// The database, which also answers the transaction of these statements, each
    /// with the answer beside it.
    #[must_use]
    pub fn answering<T: Into<String>>(
        self,
        statements: impl IntoIterator<Item = (T, Answer)>,
    ) -> Self {
        let statements = statements.into_iter();
        let (texts, answers) = statements
            .map(|(text, answer)| (text.into(), answer))
            .unzip();
        self.with(texts, Ok(answers))
    }

    /// The database, which also fails the transaction of these statements.
    #[must_use]
    pub fn failing<T: Into<String>>(
        self,
        statements: impl IntoIterator<Item = T>,
        error: StoreError,
    ) -> Self {
        self.with(statements.into_iter().map(Into::into).collect(), Err(error))
    }

    fn with(self, texts: Vec<String>, answer: Result<Vec<Answer>, StoreError>) -> Self {
        self.script.plan(shown(&texts), Exchange { texts, answer });
        self
    }

    /// Every transaction it was sent, in order.
    #[must_use]
    pub fn sent(&self) -> Vec<Vec<Statement>> {
        self.script.asked()
    }

    /// Whether it was sent each transaction that was scripted and no other.
    ///
    /// # Errors
    ///
    /// Each transaction that was one and not the other, without a bound value.
    pub fn finish(&self) -> Result<(), Strayed> {
        self.script.finish()
    }

    fn answer(&self, statements: Vec<Statement>) -> Result<Vec<Answer>, StoreError> {
        let texts: Vec<String> = statements.iter().map(|one| one.sql.clone()).collect();
        let asked: Vec<Answers> = statements.iter().map(|one| one.answers).collect();
        let shown = shown(&texts);
        let strayed = format!("the test scripted no answer to it: {shown}");
        let is = |one: &Exchange| one.texts == texts;
        let exchange = self.script.take(shown, statements, is);
        let answers = exchange
            .ok_or_else(|| StoreError::refused(strayed))?
            .answer?;
        Ok(asked.into_iter().zip(answers).map(half).collect())
    }
}

/// The half of an answer that its statement asked for, as every database gives it.
fn half((asked, answer): (Answers, Answer)) -> Answer {
    match asked {
        Answers::Rows => Answer::named(answer.names, answer.rows),
        Answers::Changes => Answer::changed(answer.changed),
    }
}

impl Sql for ScriptedSql {
    fn dialect(&self) -> Dialect {
        self.dialect
    }

    async fn transaction(&self, statements: Vec<Statement>) -> Result<Vec<Answer>, StoreError> {
        awaited(|| self.answer(statements)).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::finished;

    const READ: &str = "SELECT id FROM notes WHERE owner = $1";
    const WRITE: &str = "DELETE FROM notes";

    fn transaction() -> Vec<Statement> {
        vec![
            Statement::query(READ, vec!["tok-4f9a".into()]),
            Statement::change(WRITE, vec![]),
        ]
    }

    #[test]
    fn each_scripted_transaction_is_answered_once_and_kept() {
        let away = StoreError::unavailable("no answer in 5s");
        let rows = Answer::rows(vec![vec![7.into()]]);
        let sql = ScriptedSql::new(Dialect::Postgres)
            .failing([READ, WRITE], away.clone())
            .answering([(READ, rows.clone()), (WRITE, Answer::changed(1))]);
        assert_eq!(sql.dialect(), Dialect::Postgres);
        assert_eq!(finished(sql.transaction(transaction())), Err(away));
        assert_eq!(
            finished(sql.transaction(transaction())),
            Ok(vec![rows, Answer::changed(1)])
        );
        assert_eq!(sql.finish(), Ok(()));
        assert_eq!(sql.sent(), [transaction(), transaction()]);
    }

    #[test]
    fn what_strayed_is_shown_without_its_values() {
        let sql = ScriptedSql::new(Dialect::Postgres).answering([(WRITE, Answer::changed(0))]);
        let refused = finished(sql.transaction(transaction())).unwrap_err();
        let asked = format!("{READ}; {WRITE}");
        assert_eq!(
            refused,
            StoreError::refused(format!("the test scripted no answer to it: {asked}"))
        );
        assert_eq!(
            sql.finish().unwrap_err().to_string(),
            format!(
                "what was asked is not what was scripted\n\
                 - asked, and not scripted: {asked}\n\
                 - scripted, and not asked: {WRITE}"
            )
        );
        assert!(!format!("{sql:?}").contains("tok-4f9a"));
    }

    #[test]
    fn a_statement_is_answered_the_half_it_asked_for() {
        // What no database answers: rows and a count at once.
        let both = || {
            let mut both = Answer::rows(vec![vec![7.into()]]);
            both.changed = 1;
            both
        };
        let sql = ScriptedSql::new(Dialect::Sqlite).answering([(READ, both()), (WRITE, both())]);
        assert_eq!(
            finished(sql.transaction(transaction())),
            Ok(vec![Answer::rows(both().rows), Answer::changed(1)])
        );
        // The names a test scripted are those of its rows, and of no count.
        let named = || {
            let mut named = Answer::named(["id"], vec![vec![7.into()]]);
            named.changed = 1;
            named
        };
        let sql = ScriptedSql::new(Dialect::Sqlite).answering([(READ, named()), (WRITE, named())]);
        assert_eq!(
            finished(sql.transaction(transaction())),
            Ok(vec![
                Answer::named(["id"], vec![vec![7.into()]]),
                Answer::changed(1)
            ])
        );
        sql.finish().unwrap();
    }
}
