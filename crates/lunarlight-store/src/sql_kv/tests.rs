use std::future::{Future, ready};

use super::*;

#[test]
fn a_versionstamp_is_its_epoch_and_its_version() {
    let at = stamp("0f1e", 7);
    assert_eq!(at, Versionstamp("0f1e.7".to_owned()));
    assert_eq!(parsed(&at), Some(("0f1e", 7)));
    assert_eq!(parsed(&stamp("a.b", 9)), Some(("a.b", 9)));
}

#[test]
fn a_versionstamp_this_store_does_not_give_names_no_value() {
    for odd in [
        "", "0f1e", "0f1e.", "0f1e.x", "0f1e.+7", "0f1e.07", "0f1e.7 ",
    ] {
        assert_eq!(parsed(&Versionstamp(odd.to_owned())), None, "{odd}");
    }
}

#[test]
fn the_table_and_the_epoch_are_each_dialect_s_own() {
    assert!(table(Dialect::Sqlite).contains("value BLOB NOT NULL"));
    assert!(table(Dialect::Postgres).contains("name TEXT COLLATE \"C\" NOT NULL"));
    assert!(table(Dialect::Postgres).contains("value BYTEA NOT NULL"));
    assert_eq!(epoch(Dialect::Sqlite), "lower(hex(randomblob(16)))");
    assert_eq!(
        epoch(Dialect::Postgres),
        "replace(gen_random_uuid()::text, '-', '')"
    );
}

#[test]
fn every_name_sorts_before_the_end_of_its_range() {
    let name = names::prefix(&["a ~ z".to_owned(), "\u{7f}\u{ff}".to_owned()]);
    assert!(name.chars().all(|c| c < PAST), "{name}");
}

#[test]
fn a_row_of_another_says_what_it_is_not() {
    let error = unlike("an epoch");
    assert_eq!(error.failed(), crate::FailedKind::Refused);
    assert_eq!(error.reason(), "a row of lunarlight_kv is not an epoch");
}

#[test]
fn a_page_with_no_key_to_go_on_after_says_so() {
    let error = keyless();
    assert_eq!(error.failed(), crate::FailedKind::Refused);
    assert_eq!(
        error.reason(),
        "a page of lunarlight_kv holds no key to go on after"
    );
}

/// A database that keeps a row of 2,000,000 bytes and is never asked.
struct Rows;

impl crate::Current for Rows {}

impl Sql for Rows {
    fn dialect(&self) -> Dialect {
        Dialect::Sqlite
    }

    fn most_bytes(&self) -> usize {
        2_000_000
    }

    fn transaction(
        &self,
        _: Vec<Statement>,
    ) -> impl Future<Output = Result<Vec<Answer>, StoreError>> + Send {
        ready(Err(StoreError::unavailable("the database was asked")))
    }
}

#[test]
fn a_value_is_what_a_row_keeps_less_the_rest_of_the_row() {
    let kv = SqlKv::new(Rows, "notes");
    // The store's name, a key's name of three bytes for each of its own,
    // and the rest of the row.
    assert_eq!(kv.most_value(), 2_000_000 - 5 - 3 * 512 - 64);
    let larger = vec![0; kv.most_value().saturating_add(1)];
    let key = vec!["a".to_owned()];
    let refused = crate::testing::now(kv.set_if(&key, larger, None)).unwrap_err();
    assert_eq!(refused.failed(), crate::FailedKind::Refused);
    assert!(
        refused.reason().starts_with("the value is larger than"),
        "{refused}"
    );
    let longer = vec!["k".repeat(MOST_KEY_BYTES)];
    for refused in [
        crate::testing::now(kv.get(&longer)).unwrap_err(),
        crate::testing::now(kv.delete_if(&longer, Versionstamp("0.1".to_owned()))).unwrap_err(),
    ] {
        assert!(
            refused.reason().starts_with("the key is longer than"),
            "{refused}"
        );
    }
    // A database whose type is forgotten says its own number.
    let forgotten = SqlKv::new(crate::CurrentSql::new(Rows), "notes");
    assert_eq!(forgotten.most_value(), kv.most_value());
}
