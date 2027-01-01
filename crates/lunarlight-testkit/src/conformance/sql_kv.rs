//! What a key-value store kept in a table does over every SQL database.

use lunarlight_store::{Kv, Sql, SqlKv, Statement, names};

use super::kv::{cleared, key};
use super::{
    Failure, ensure, kv_conformance, lease_conformance, limit_conformance, reads_a_longer_key,
};

crate::suite! {
    /// What a [`SqlKv`] does over every [`Sql`]: its table is laid out once
    /// however often it is asked, the stores of the table keep apart, and it
    /// passes the suites of every key-value store, of a lease and of limits
    /// on requests coming in, each a case here. So every SQL database is a
    /// key-value store as well, and holds a lease and a limit. A row under a
    /// key longer than it writes is read, moved and deleted.
    ///
    /// The store is `lunarlight-conformance`, beside a second one for the
    /// case about two, and each case keeps to keys under
    /// `lunarlight-conformance` and clears them first, so a database that
    /// outlives the run is run again as it is.
    pub fn sql_kv_conformance<S: Sql>:
        its_table_is_laid_out_once,
        the_stores_of_its_table_keep_apart,
        it_does_what_every_key_value_store_does,
        a_row_under_a_longer_key_is_read_moved_and_deleted,
        it_holds_a_lease,
        it_holds_limits_on_requests_coming_in,
}

/// The store each case keeps to.
const STORE: &str = "lunarlight-conformance";

/// The second store of the case about two.
const OTHER: &str = "lunarlight-conformance-other";

async fn its_table_is_laid_out_once<S: Sql>(sql: &S) -> Result<(), Failure> {
    let kv = SqlKv::new(sql, STORE);
    kv.lay_out().await?;
    ensure(kv.lay_out().await? == 0, "its table was laid out again")
}

async fn the_stores_of_its_table_keep_apart<S: Sql>(sql: &S) -> Result<(), Failure> {
    let (one, other) = (SqlKv::new(sql, STORE), SqlKv::new(sql, OTHER));
    let at = cleared(&one, "stores").await?;
    cleared(&other, "stores").await?;
    let made = one.set_if(&at, b"one".to_vec(), None).await?;
    let made = made.ok_or_else(|| Failure::new("a key that is absent was not made"))?;
    let listed = other.list(&key(&[])).await?;
    let unread = other.get(&at).await?.is_none();
    ensure(unread, "a key of one store was read from another")?;
    let unlisted = listed.is_empty();
    ensure(unlisted, "a key of one store was listed in another")?;
    let theirs = other.set_if(&at, b"other".to_vec(), None).await?;
    let theirs = theirs.ok_or_else(|| Failure::new("a key another store holds was not made"))?;
    let stayed = !other.delete_if(&at, made.clone()).await?;
    ensure(stayed, "a key was deleted at another store's versionstamp")?;
    let kept = one.get(&at).await?.map(|stamped| stamped.value);
    let unchanged = kept.as_deref() == Some(b"one");
    ensure(unchanged, "a write to one store changed another")?;
    other.delete_if(&at, theirs).await?;
    one.delete_if(&at, made).await?;
    Ok(())
}

async fn it_does_what_every_key_value_store_does<S: Sql>(sql: &S) -> Result<(), Failure> {
    Ok(kv_conformance().run(&SqlKv::new(sql, STORE)).await?)
}

/// The row is written under a shorter key and renamed by a statement of its own,
/// as a program before the bound of a key stood left it. A name is of letters,
/// digits, `-`, `_` and `~` alone, so it is written into the statement as it is.
async fn a_row_under_a_longer_key_is_read_moved_and_deleted<S: Sql>(
    sql: &S,
) -> Result<(), Failure> {
    let kv = SqlKv::new(sql, STORE);
    let root = cleared(&kv, "longer").await?;
    let mut longer = root.clone();
    longer.push(".".repeat(kv.most_key()));
    if let Some(left) = kv.get(&longer).await? {
        kv.delete_if(&longer, left.versionstamp).await?;
    }
    kv.set_if(&root, b"left".to_vec(), None).await?;
    let (from, to) = (names::name(&root)?, names::name(&longer)?);
    let renamed = format!(
        "UPDATE lunarlight_kv SET name = '{to}' WHERE store = '{STORE}' AND name = '{from}'"
    );
    sql.transaction(vec![Statement::change(renamed, Vec::new())])
        .await?;
    reads_a_longer_key(&kv, &longer, b"left").await
}

async fn it_holds_a_lease<S: Sql>(sql: &S) -> Result<(), Failure> {
    Ok(lease_conformance().run(&SqlKv::new(sql, STORE)).await?)
}

async fn it_holds_limits_on_requests_coming_in<S: Sql>(sql: &S) -> Result<(), Failure> {
    Ok(limit_conformance().run(&SqlKv::new(sql, STORE)).await?)
}

#[cfg(test)]
mod tests;
