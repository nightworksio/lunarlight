//! A component host's SQLite database and Postgres server, each answering
//! as a test scripted it.

use std::fmt;

use lunarlight_store::{Current, Value};
use lunarlight_store_spin::{Answered, Database, Returned, Server, Unanswered, Unserved};

use crate::held::Held;

/// What a [`ScriptedDatabase`] answers a statement and its values with.
type DatabaseScript = Box<dyn Fn(&str, &[Value]) -> Result<Answered, Unanswered> + Send + Sync>;

/// What a [`ScriptedServer`] returns for a statement and its values.
type ServerScript = Box<dyn Fn(&str, &[Value]) -> Result<Returned, Unserved> + Send + Sync>;

/// Each call a host was asked, in order: `open`, or the statement it ran
/// with its values.
#[derive(Default)]
struct Calls(Vec<(String, Vec<Value>)>);

impl Calls {
    /// The name of each call: `open`, or what it was asked to run.
    fn named(&self) -> Vec<String> {
        self.0.iter().map(|(call, _)| call.clone()).collect()
    }

    /// The values each statement was handed, in order, with none for an
    /// `open`.
    fn values(&self) -> Vec<Vec<Value>> {
        self.0.iter().map(|(_, values)| values.clone()).collect()
    }
}

/// A [`Database`] that answers each statement as the test's `script` says
/// and keeps each call it was asked, for the tests of what runs over a
/// host's SQLite. A connection is nothing of its own, and opening one
/// answers as the test says.
pub struct ScriptedDatabase {
    opened: Result<(), Unanswered>,
    script: DatabaseScript,
    calls: Held<Calls>,
}

impl ScriptedDatabase {
    /// The database that answers each statement with what `script` makes
    /// of it and its values.
    #[must_use]
    pub fn new(
        script: impl Fn(&str, &[Value]) -> Result<Answered, Unanswered> + Send + Sync + 'static,
    ) -> Self {
        Self {
            opened: Ok(()),
            script: Box::new(script),
            calls: Held::default(),
        }
    }

    /// The same database, refusing to open a connection for `why`.
    #[must_use]
    pub fn unopened(self, why: Unanswered) -> Self {
        Self {
            opened: Err(why),
            ..self
        }
    }

    /// Each call it was asked, in order: `open`, or the statement it ran.
    #[must_use]
    pub fn asked(&self) -> Vec<String> {
        self.calls.lock().named()
    }

    /// The values each call was handed, in order: none for an `open`.
    #[must_use]
    pub fn given(&self) -> Vec<Vec<Value>> {
        self.calls.lock().values()
    }
}

/// How many calls it was asked, and nothing of what they held: a statement's
/// values are its application's, a credential among them.
impl fmt::Debug for ScriptedDatabase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ScriptedDatabase")
            .field("asked", &self.calls.lock().0.len())
            .finish_non_exhaustive()
    }
}

impl Current for ScriptedDatabase {}

impl Database for ScriptedDatabase {
    type Connection = ();

    fn open(&self) -> Result<(), Unanswered> {
        self.calls.lock().0.push(("open".to_owned(), Vec::new()));
        self.opened.clone()
    }

    fn execute(&self, (): &(), sql: &str, params: &[Value]) -> Result<Answered, Unanswered> {
        self.calls.lock().0.push((sql.to_owned(), params.to_vec()));
        (self.script)(sql, params)
    }
}

/// A [`Server`] that returns for each statement what the test's `script`
/// says and keeps each call it was asked, for the tests of what runs over
/// a Postgres server a host reaches. A statement it executes changes as
/// many rows as the script returns for it. A connection is nothing of its
/// own, and opening one answers as the test says.
pub struct ScriptedServer {
    opened: Result<(), Unserved>,
    script: ServerScript,
    calls: Held<Calls>,
}

impl ScriptedServer {
    /// The server that returns for each statement what `script` makes of
    /// it and its values.
    #[must_use]
    pub fn new(
        script: impl Fn(&str, &[Value]) -> Result<Returned, Unserved> + Send + Sync + 'static,
    ) -> Self {
        Self {
            opened: Ok(()),
            script: Box::new(script),
            calls: Held::default(),
        }
    }

    /// The same server, refusing to open a connection for `why`.
    #[must_use]
    pub fn unopened(self, why: Unserved) -> Self {
        Self {
            opened: Err(why),
            ..self
        }
    }

    /// Each call it was asked, in order: `open`, or `query` or `execute`
    /// and the statement it ran, as `query SELECT 1`.
    #[must_use]
    pub fn asked(&self) -> Vec<String> {
        self.calls.lock().named()
    }

    /// The values each call was handed, in order: none for an `open`.
    #[must_use]
    pub fn given(&self) -> Vec<Vec<Value>> {
        self.calls.lock().values()
    }

    /// Keeps the call `call` of `sql` with `params`, and returns what the
    /// script says of them.
    fn run(&self, call: &str, sql: &str, params: &[Value]) -> Result<Returned, Unserved> {
        let asked = format!("{call} {sql}");
        self.calls.lock().0.push((asked, params.to_vec()));
        (self.script)(sql, params)
    }
}

/// How many calls it was asked, and nothing of what they held.
impl fmt::Debug for ScriptedServer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ScriptedServer")
            .field("asked", &self.calls.lock().0.len())
            .finish_non_exhaustive()
    }
}

impl Server for ScriptedServer {
    type Connection = ();

    fn open(&self) -> Result<(), Unserved> {
        self.calls.lock().0.push(("open".to_owned(), Vec::new()));
        self.opened.clone()
    }

    fn query(&self, (): &(), sql: &str, params: &[Value]) -> Result<Returned, Unserved> {
        self.run("query", sql, params)
    }

    fn execute(&self, (): &(), sql: &str, params: &[Value]) -> Result<u64, Unserved> {
        let returned = self.run("execute", sql, params)?;
        // No script returns more rows than a u64 counts.
        Ok(u64::try_from(returned.rows.len()).unwrap_or(u64::MAX))
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_store_spin::{Held as Sent, Stored};

    use super::*;

    #[test]
    fn a_database_answers_as_its_script_says_and_keeps_each_call() {
        let database = ScriptedDatabase::new(|sql, params| {
            Ok(Answered {
                columns: vec![sql.to_owned()],
                rows: vec![vec![Stored::Integer(i64::try_from(params.len()).unwrap())]],
            })
        });
        assert_eq!(database.open(), Ok(()));
        let answered = database.execute(&(), "SELECT ?", &[Value::Integer(7)]);
        assert_eq!(answered.unwrap().columns, ["SELECT ?"]);
        assert_eq!(database.asked(), ["open", "SELECT ?"]);
        assert_eq!(database.given(), [vec![], vec![Value::Integer(7)]]);
        assert_eq!(format!("{database:?}"), "ScriptedDatabase { asked: 2, .. }");
        let unopened = ScriptedDatabase::new(|_, _| Ok(Answered::default()))
            .unopened(Unanswered::AccessDenied);
        assert_eq!(unopened.open(), Err(Unanswered::AccessDenied));
    }

    #[test]
    fn a_server_returns_as_its_script_says_and_changes_as_many_rows() {
        let server = ScriptedServer::new(|_, params| {
            Ok(Returned {
                columns: Vec::new(),
                rows: params.iter().map(|_| vec![Sent::Null]).collect(),
            })
        });
        assert_eq!(server.open(), Ok(()));
        let two = [Value::Integer(1), Value::Text("token-1".to_owned())];
        assert_eq!(server.execute(&(), "DELETE", &two), Ok(2));
        assert_eq!(
            server.query(&(), "SELECT", &[]).map(|r| r.rows.len()),
            Ok(0)
        );
        assert_eq!(server.asked(), ["open", "execute DELETE", "query SELECT"]);
        assert_eq!(server.given().get(1).map(Vec::len), Some(2));
        let shown = format!("{server:?}");
        assert_eq!(shown, "ScriptedServer { asked: 3, .. }");
        let unopened = ScriptedServer::new(|_, _| Ok(Returned::default()))
            .unopened(Unserved::Unconnected("refused".to_owned()));
        assert!(unopened.open().is_err());
    }
}
