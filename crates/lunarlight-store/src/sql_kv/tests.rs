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
