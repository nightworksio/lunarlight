use std::time::Duration;

use lunarlight_store::Value;
use lunarlight_testkit::Scratch;

use super::*;

/// What `store` answers to one statement that reads `select`.
async fn selected(store: &Store, select: &str) -> Vec<Vec<Value>> {
    let answers = store
        .transaction(vec![Statement::query(select, Vec::new())])
        .await
        .unwrap();
    Answer::first(answers).rows
}

#[tokio::test]
async fn a_database_in_memory_answers_as_sqlite_and_is_gone_with_its_store() {
    let store = Store::open(&Backend::Memory).await.unwrap();
    assert_eq!(store.dialect(), Dialect::Sqlite);
    assert_eq!(
        selected(&store, "SELECT 1 + 1").await,
        [[Value::Integer(2)]]
    );
    assert_eq!(format!("{store:?}"), "Store { dialect: Sqlite, .. }");
}

#[tokio::test]
async fn a_sqlite_file_is_made_and_kept_for_every_clone_and_every_opening() {
    let scratch = Scratch::new("moth-tokio-store").unwrap();
    let backend = Backend::Sqlite {
        path: scratch.join("app.db"),
        busy: Duration::from_secs(1),
    };
    let store = Store::open(&backend).await.unwrap();
    let made = Statement::change("CREATE TABLE notes (text TEXT NOT NULL)", Vec::new());
    let kept = Statement::change(
        "INSERT INTO notes (text) VALUES (?1)",
        vec![Value::Text("buy milk".to_owned())],
    );
    store.clone().transaction(vec![made, kept]).await.unwrap();
    drop(store);
    let again = Store::open(&backend).await.unwrap();
    assert_eq!(
        selected(&again, "SELECT text FROM notes").await,
        [[Value::Text("buy milk".to_owned())]]
    );
}

#[tokio::test]
async fn a_sqlite_file_that_cannot_be_made_is_refused() {
    let scratch = Scratch::new("moth-tokio-store").unwrap();
    let backend = Backend::Sqlite {
        path: scratch.join("absent").join("app.db"),
        busy: Duration::from_secs(1),
    };
    let refused = Store::open(&backend).await.unwrap_err();
    assert!(refused.to_string().contains("cannot be made"), "{refused}");
}
