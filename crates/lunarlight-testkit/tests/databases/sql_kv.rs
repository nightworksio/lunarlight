//! The suite of a key-value store kept in a table, proved on a database
//! that passes the suite of every SQL database.

use lunarlight_store::{Kv, SqlKv};
use lunarlight_store_sqlite::SqliteSql;
use lunarlight_testkit::conformance::sql_kv_conformance;

/// A database that outlives the run is run again as it is, and its table is
/// laid out the first time alone.
#[tokio::test]
async fn a_database_passes_again_and_again() {
    let sql = SqliteSql::in_memory().unwrap();
    sql_kv_conformance().run(&sql).await.unwrap();
    sql_kv_conformance().run(&sql).await.unwrap();
    let kv = SqlKv::new(&sql, "lunarlight-conformance");
    assert_eq!(kv.lay_out().await, Ok(0));
    let under = ["lunarlight-conformance".to_owned()];
    let left: Vec<Vec<String>> = kv
        .list(&under)
        .await
        .unwrap()
        .into_iter()
        .map(|pair| pair.key)
        .collect();
    assert!(
        left.iter().all(|key| key.len() > 1),
        "the cases keep to their keys: {left:?}"
    );
}
