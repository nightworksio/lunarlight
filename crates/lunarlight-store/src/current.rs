//! The promise that a store answers no old value, as a type.

use std::fmt;
use std::sync::Arc;

use crate::error::StoreError;
use crate::kv::{DynKv, Kv, Pair, Stamped, Versionstamp};
use crate::page::{Cursor, Page, PageSize};
use crate::sql::{Answer, Dialect, DynSql, Sql, Statement};
use crate::together::{Together, Write};

/// A store or a database whose reads are current: a read sees every write
/// that was answered before it, whoever made the write.
///
/// [`Kv`] does not promise it. A store kept in several places may answer a
/// read with what was there before the last write, for a moment or for
/// longer. A component that changes what it read through [`Kv::set_if`] is
/// safe over such a store, as the write is refused where the value moved.
/// One that acts on what it read is not: it would let in whoever signed out.
/// So that one asks for `K: Kv + Current`, and an application that hands it
/// a store that lags does not compile.
///
/// An adapter implements it where its store promises as much by its own
/// documentation, for every way the adapter can be made. A wrapper has it
/// where what it wraps does, and so have a reference, a `Box` and an `Arc`.
/// `dyn DynKv` and `dyn DynSql` have it never, as what they hold is forgotten:
/// [`CurrentKv`] and [`CurrentSql`] are for whoever chooses such a store or
/// database at run time.
///
/// ```compile_fail,E0277
/// use lunarlight_store::{Current, Kv};
///
/// fn signs_people_in<K: Kv + Current>(_: K) {}
///
/// fn chosen_at_run_time(kv: Box<dyn lunarlight_store::DynKv>) {
///     signs_people_in(kv);
/// }
/// ```
pub trait Current {}

impl<P: Current + ?Sized> Current for &P {}

impl<P: Current + ?Sized> Current for Box<P> {}

impl<P: Current + ?Sized> Current for Arc<P> {}

/// A [`Kv`] whose reads are [`Current`], of one type whatever store it is:
/// for a caller that keeps the store it was handed and is generic over none.
///
/// ```
/// use lunarlight_store::{Current, CurrentKv, Kv};
///
/// fn kept<K: Kv + Current + Send + 'static>(kv: K) -> CurrentKv {
///     CurrentKv::new(kv)
/// }
/// ```
pub struct CurrentKv(Box<dyn DynKv + Send>);

impl CurrentKv {
    /// `kv`, its type forgotten and its promise kept.
    #[must_use]
    pub fn new(kv: impl Kv + Current + Send + 'static) -> Self {
        Self(Box::new(kv))
    }
}

/// The store is the application's, so nothing of it is shown.
impl fmt::Debug for CurrentKv {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CurrentKv").finish_non_exhaustive()
    }
}

impl Current for CurrentKv {}

impl Kv for CurrentKv {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.0.get(key).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        self.0.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.0.delete_if(key, expected).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        self.0.list(prefix).await
    }

    async fn keys(&self, prefix: &[String]) -> Result<Vec<Vec<String>>, StoreError> {
        self.0.keys(prefix).await
    }

    async fn page(
        &self,
        prefix: &[String],
        after: Option<Cursor>,
        size: PageSize,
    ) -> Result<Page, StoreError> {
        self.0.page(prefix, after, size).await
    }

    fn one_wins(&self) -> bool {
        self.0.one_wins()
    }

    fn together(&self) -> usize {
        self.0.together()
    }

    async fn write_together(&self, writes: Vec<Write>) -> Result<Together, StoreError> {
        self.0.write_together(writes).await
    }

    fn most_key(&self) -> usize {
        self.0.most_key()
    }

    fn keeps(&self, key: &[String]) -> Result<(), StoreError> {
        self.0.keeps(key)
    }

    fn most_value(&self) -> usize {
        self.0.most_value()
    }
}

/// A [`Sql`] whose reads are [`Current`], of one type whatever database it is:
/// for a host that runs over the one its configuration names. It is cheap to
/// clone, and every clone is the one database.
///
/// ```
/// use lunarlight_store::{Current, CurrentSql, Kv, Sql, SqlKv};
///
/// fn signs_people_in<K: Kv + Current>(_: K) {}
///
/// fn over(sql: impl Sql + Current + Send + 'static) {
///     signs_people_in(SqlKv::new(CurrentSql::new(sql), "sessions"));
/// }
/// ```
#[derive(Clone)]
pub struct CurrentSql(Arc<dyn DynSql + Send>);

impl CurrentSql {
    /// `sql`, its type forgotten and its promise kept.
    #[must_use]
    pub fn new(sql: impl Sql + Current + Send + 'static) -> Self {
        Self(Arc::new(sql))
    }
}

/// Its dialect alone: the database is the application's.
impl fmt::Debug for CurrentSql {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CurrentSql")
            .field("dialect", &self.0.dialect())
            .finish_non_exhaustive()
    }
}

impl Current for CurrentSql {}

impl Sql for CurrentSql {
    fn dialect(&self) -> Dialect {
        self.0.dialect()
    }

    fn most_bytes(&self) -> usize {
        self.0.most_bytes()
    }

    async fn transaction(&self, statements: Vec<Statement>) -> Result<Vec<Answer>, StoreError> {
        self.0.transaction(statements).await
    }
}
