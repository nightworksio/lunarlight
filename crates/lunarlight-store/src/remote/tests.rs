use lunarlight_encoding::encode_base64;

use super::*;
use crate::FailedKind;

/// A key of `bytes` bytes, made here so that no key is written out in
/// this source.
fn key(bytes: usize) -> Secret<String> {
    Secret::new(format!("whsec_{}", encode_base64(&vec![7; bytes])))
}

#[test]
fn a_catalog_allows_each_statement_once_under_a_name_of_its_own() {
    let catalog = Catalog::new(Dialect::Sqlite)
        .query("notes.by_id", "SELECT body FROM notes WHERE id = ?1")
        .unwrap()
        .change("notes.add", "INSERT INTO notes (id, body) VALUES ($1, $2)")
        .unwrap()
        .query("notes.all", "SELECT id, body FROM notes")
        .unwrap();
    assert_eq!(catalog.dialect(), Dialect::Sqlite);
    let added = catalog.named("notes.add").unwrap();
    assert_eq!(added.answers, Answers::Changes);
    assert_eq!(added.parameters, 2);
    assert_eq!(catalog.named("notes.by_id").unwrap().parameters, 1);
    assert_eq!(catalog.named("notes.all").unwrap().parameters, 0);
    assert_eq!(catalog.named("notes.gone"), None);
    let asked = Statement::query("SELECT body FROM notes WHERE id = ?1", vec![]);
    assert_eq!(catalog.written(&asked).unwrap().name, "notes.by_id");
    // The same text asked for what it changed is another statement.
    let changed = Statement::change("SELECT body FROM notes WHERE id = ?1", vec![]);
    assert_eq!(catalog.written(&changed), None);
    // And so is a text written otherwise, however little.
    let spaced = Statement::query("SELECT body FROM notes WHERE id = ?1 ", vec![]);
    assert_eq!(catalog.written(&spaced), None);
}

#[test]
fn a_parameter_is_counted_by_its_highest_number_in_either_spelling() {
    let catalog = Catalog::new(Dialect::Sqlite)
        .query("one", "SELECT ?3, $1, '?9', \"$8\" -- $7")
        .unwrap();
    assert_eq!(catalog.named("one").unwrap().parameters, 3);
    let postgres = Catalog::new(Dialect::Postgres)
        .query("two", "SELECT $2 WHERE $$ $5 $$ = ''")
        .unwrap();
    assert_eq!(postgres.named("two").unwrap().parameters, 2);
}

#[test]
fn a_catalog_refuses_what_a_client_could_not_tell_apart_or_a_server_should_not_run() {
    let catalog = || {
        Catalog::new(Dialect::Sqlite)
            .query("notes.all", "SELECT * FROM notes")
            .unwrap()
    };
    let refused = |made: Result<Catalog, StoreError>| {
        let error = made.unwrap_err();
        assert_eq!(error.failed(), FailedKind::Refused);
        error.reason().to_owned()
    };
    assert!(refused(catalog().query("notes.all", "SELECT 1")).contains("share a name"));
    assert!(refused(catalog().query("other", "SELECT * FROM notes")).contains("twice"));
    // Asked for what it changes, the same text is another statement.
    assert!(catalog().change("other", "SELECT * FROM notes").is_ok());
    let many = catalog().query("many", "SELECT 1; SELECT 2");
    assert!(refused(many).contains("more than one"));
    assert!(refused(catalog().query("none", " -- nothing")).contains("no statement"));
    assert!(refused(catalog().change("begin", "BEGIN")).contains("transaction"));
    assert!(refused(catalog().change("commit", "COMMIT;")).contains("transaction"));
    let long = "a".repeat(65);
    for name in [
        "",
        "Notes",
        "notes all",
        "notes/all",
        "ünïcode",
        long.as_str(),
    ] {
        assert!(
            refused(catalog().query(name, "SELECT 2")).contains("name"),
            "{name}"
        );
    }
    let longest = "a".repeat(MOST_NAME_BYTES);
    assert!(catalog().query(&longest, "SELECT 2").is_ok());
    assert!(catalog().query("a-z_0.9", "SELECT 2").is_ok());
}

#[test]
fn bounds_are_set_one_at_a_time() {
    let bounds = Bounds::default();
    assert_eq!(bounds, Bounds::new());
    assert_eq!(bounds.most_request_bytes(), 1_048_576);
    assert_eq!(bounds.most_answer_bytes(), 8_388_608);
    assert_eq!(bounds.most_statements(), 32);
    assert_eq!(bounds.most_values(), 100);
    assert_eq!(bounds.most_seconds(), 60);
    let set = bounds
        .request_bytes(1)
        .answer_bytes(2)
        .statements(3)
        .values(4)
        .signed_within(5);
    let most = (
        set.most_request_bytes(),
        set.most_answer_bytes(),
        set.most_statements(),
        set.most_values(),
        set.most_seconds(),
    );
    assert_eq!(most, (1, 2, 3, 4, 5));
}

#[test]
fn a_key_is_written_as_standard_webhooks_writes_one_and_never_printed() {
    let shared = Shared::new(key(32)).unwrap().also(key(64)).unwrap();
    let shown = format!("{shared:?}");
    assert!(!shown.contains(&encode_base64(&[7; 32])), "{shown}");
    assert!(shown.contains("REDACTED"), "{shown}");
    let refused = |key: Secret<String>| Shared::new(key).unwrap_err();
    let short = refused(key(31));
    assert_eq!(short.failed(), FailedKind::Refused);
    assert!(short.reason().contains("at least 32 bytes"));
    let bare = encode_base64(&[7; 32]);
    assert!(!refused(Secret::new(bare.clone())).reason().contains(&bare));
    assert!(Shared::new(Secret::new(format!("whsec_{bare}!"))).is_err());
    assert!(Shared::new(key(32)).unwrap().also(key(16)).is_err());
}

#[test]
fn terms_hold_a_catalog_a_key_and_bounds() {
    let catalog = Catalog::new(Dialect::Postgres);
    let terms = Terms::new(catalog.clone(), Shared::new(key(32)).unwrap());
    assert_eq!(terms.catalog(), &catalog);
    assert_eq!(terms.most(), Bounds::new());
    let narrowed = terms.bounds(Bounds::new().statements(1));
    assert_eq!(narrowed.most().most_statements(), 1);
}
