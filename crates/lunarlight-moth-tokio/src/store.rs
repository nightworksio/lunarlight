//! The database a native process keeps its state in, whichever its
//! configuration names.

use std::fmt;
use std::future::Future;
use std::sync::Arc;

use lunarlight_store::{Answer, Current, Dialect, DynSql, Sql, Statement, StoreError};
use lunarlight_store_postgres::PostgresSql;
use lunarlight_store_sqlite::SqliteSql;

use crate::config::Backend;

/// The database a native process keeps its state in: a Postgres server or
/// a SQLite file, as its [`Backend`] says, behind the store's [`Sql`] port.
///
/// The application names this type and not the backend, so the same build
/// runs over either, chosen where it is deployed. It is cheap to clone, and
/// every clone is the one database: one connection to Postgres, whose
/// transactions run one after the other, or one SQLite file, which takes
/// one writer at a time.
#[derive(Clone)]
pub struct Store {
    sql: Arc<dyn DynSql + Send>,
}

impl Store {
    /// The database `backend` names, opened: a connection made to Postgres,
    /// or the SQLite file opened, and made where there is none.
    ///
    /// # Errors
    ///
    /// As `lunarlight_store_postgres::PostgresSql::connect` and
    /// `lunarlight_store_sqlite::SqliteSql::open` say.
    pub async fn open(backend: &Backend) -> Result<Self, StoreError> {
        Ok(match backend {
            Backend::Postgres { address, options } => {
                Self::over(PostgresSql::connect(address, options).await?)
            }
            Backend::Sqlite { path, busy } => Self::over(SqliteSql::open(path, *busy)?),
            Backend::Memory => Self::over(SqliteSql::in_memory()?),
        })
    }

    /// The database `sql` is.
    fn over(sql: impl Sql + Current + Send + 'static) -> Self {
        Self { sql: Arc::new(sql) }
    }
}

/// Its dialect alone: the backend's own `Debug` shows nothing more, since
/// its configuration is an address with a login in it.
impl fmt::Debug for Store {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Store")
            .field("dialect", &self.sql.dialect())
            .finish_non_exhaustive()
    }
}

/// Each backend is, or none is opened.
impl Current for Store {}

impl Sql for Store {
    fn dialect(&self) -> Dialect {
        self.sql.dialect()
    }

    fn most_bytes(&self) -> usize {
        self.sql.most_bytes()
    }

    fn transaction(
        &self,
        statements: Vec<Statement>,
    ) -> impl Future<Output = Result<Vec<Answer>, StoreError>> + Send {
        self.sql.transaction(statements)
    }
}

#[cfg(test)]
mod tests;
