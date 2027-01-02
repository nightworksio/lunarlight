use lunarlight_store::Dialect;

use super::*;
use crate::ScriptedSql;
use crate::testing::finished;

/// A database that refuses everything keeps no store, and fails every case,
/// each for the reason its first refusal gives. That a sound one passes is
/// proved on SQLite, in the tests of the databases.
#[test]
fn a_database_that_refuses_everything_fails_every_case() {
    let sql = ScriptedSql::new(Dialect::Sqlite);
    let failures = finished(sql_kv_conformance().run(&sql)).unwrap_err();
    assert_eq!(
        failures.cases().collect::<Vec<_>>(),
        [
            "its table is laid out once",
            "the stores of its table keep apart",
            "it does what every key value store does",
            "a row under a longer key is read moved and deleted",
            "it holds a lease",
            "it holds limits on requests coming in",
        ]
    );
    let told = failures.to_string();
    assert!(
        told.starts_with("sql_kv_conformance: 6 of 6 cases failed\n- its table is laid out once: which migrations ran could not be read: "),
        "{told}"
    );
    for suite in ["kv_conformance", "lease_conformance", "limit_conformance"] {
        assert!(told.contains(&format!(": {suite}: ")), "{suite}: {told}");
    }
    // Nothing was scripted, so each transaction it was sent strayed.
    let strayed = sql.finish().unwrap_err().to_string();
    assert_eq!(
        strayed.matches("\n- asked, and not scripted: ").count(),
        sql.sent().len(),
        "{strayed}"
    );
    assert!(!strayed.contains("scripted, and not asked"), "{strayed}");
}
