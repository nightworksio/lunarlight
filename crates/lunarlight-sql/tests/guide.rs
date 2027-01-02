//! What the guide from an ORM's habits to SQL shows
//! (`.docs/moth/from-an-orm.md`), run over SQLite in memory: a row found,
//! rows filtered, a relation read by a join and by two queries, a query
//! run once for each row counted, statements kept together, and pages by
//! number and by cursor, over rows a factory made.

#[cfg(test)]
mod guide {
    use std::error::Error;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use lunarlight_crypto::SharedKey;
    use lunarlight_secret::Secret;
    use lunarlight_sql::{
        Answer, Bound, Columns, CursorError, Database, Dialect, Factory, Keyset, Named, Offset,
        Page, Slice, Sql, SqlError, Value,
    };
    use lunarlight_store::{Statement, StoreError};
    use lunarlight_store_sqlite::SqliteSql;
    use lunarlight_testkit::FakeRandom;

    /// A database that counts the transactions it is sent.
    struct Counting<S> {
        inner: S,
        sent: AtomicUsize,
    }

    impl<S: Sql> Sql for Counting<S> {
        fn dialect(&self) -> Dialect {
            self.inner.dialect()
        }

        async fn transaction(&self, statements: Vec<Statement>) -> Result<Vec<Answer>, StoreError> {
            self.sent.fetch_add(1, Ordering::Relaxed);
            self.inner.transaction(statements).await
        }
    }

    type Notes = Database<Counting<SqliteSql>>;

    /// How many transactions `database` was sent.
    fn sent(database: &Notes) -> usize {
        database.sql().sent.load(Ordering::Relaxed)
    }

    /// A note, as the application holds one.
    #[derive(Debug, Clone, PartialEq)]
    struct Note {
        id: i64,
        author: i64,
        title: String,
        pinned: bool,
        created: i64,
    }

    impl Named for Note {
        fn named(columns: &mut Columns<'_>) -> Result<Self, SqlError> {
            Ok(Self {
                id: columns.get("id")?,
                author: columns.get("author")?,
                title: columns.get("title")?,
                pinned: columns.get("pinned")?,
                created: columns.get("created")?,
            })
        }
    }

    /// A note's title beside its author's name.
    #[derive(Debug, PartialEq)]
    struct Titled {
        title: String,
        author_name: String,
    }

    impl Named for Titled {
        fn named(columns: &mut Columns<'_>) -> Result<Self, SqlError> {
            Ok(Self {
                title: columns.get("title")?,
                author_name: columns.get("author_name")?,
            })
        }
    }

    const AUTHORS: &str = "CREATE TABLE authors (id INTEGER PRIMARY KEY, name TEXT NOT NULL)";
    const NOTES: &str = "CREATE TABLE notes (id INTEGER PRIMARY KEY, author INTEGER NOT NULL, \
        title TEXT NOT NULL, pinned INTEGER NOT NULL, created INTEGER NOT NULL)";

    const FIND: &str = "SELECT id, author, title, pinned, created FROM notes WHERE id = $1";
    const BY_AUTHOR: &str = "SELECT id, author, title, pinned, created FROM notes \
        WHERE author = $1 ORDER BY id";
    const PINNED_BY_AUTHOR: &str = "SELECT id, author, title, pinned, created FROM notes \
        WHERE author = $1 AND pinned = $2 ORDER BY id";
    const TITLED: &str = "SELECT notes.title, authors.name AS author_name FROM notes \
        JOIN authors ON authors.id = notes.author ORDER BY notes.id";
    const PAGE: &str = "SELECT id, author, title, pinned, created FROM notes \
        ORDER BY created, id LIMIT $1 OFFSET $2";
    const FIRST: &str = "SELECT id, author, title, pinned, created FROM notes \
        ORDER BY created, id LIMIT $1";
    const AFTER: &str = "SELECT id, author, title, pinned, created FROM notes \
        WHERE (created, id) > ($1, $2) ORDER BY created, id LIMIT $3";

    /// An author: an id counted from 1, and a name of eight letters.
    fn authors() -> Factory {
        Factory::new("INSERT INTO authors (id, name) VALUES ($1, $2)")
            .column("id", |draw| draw.row())
            .column("name", |draw| draw.letters(8))
    }

    /// A note of the first author, not pinned, made a minute after the
    /// two before it.
    fn notes() -> Factory {
        Factory::new(
            "INSERT INTO notes (id, author, title, pinned, created) VALUES ($1, $2, $3, $4, $5)",
        )
        .column("id", |draw| draw.row())
        .fixed("author", 1_i64)
        .column("title", |draw| draw.letters(12))
        .fixed("pinned", false)
        .column("created", |draw| 1_800_000_000 + 60 * (draw.row() / 2))
    }

    /// Two authors, three notes of the first, and two pinned ones of the
    /// second, the same in every run.
    async fn seeded() -> Notes {
        let database = Database::new(Counting {
            inner: SqliteSql::in_memory().unwrap(),
            sent: AtomicUsize::new(0),
        });
        database.change(AUTHORS, ()).await.unwrap();
        database.change(NOTES, ()).await.unwrap();
        let random = FakeRandom::seeded(7);
        authors().insert(&database, 2, &random).await.unwrap();
        notes().insert(&database, 3, &random).await.unwrap();
        let of_the_second = notes()
            .set("author", 2_i64)
            .set("pinned", true)
            .counting_from(4);
        of_the_second.insert(&database, 2, &random).await.unwrap();
        database
    }

    /// The notes of `author`: all of them, or those pinned or not.
    async fn notes_of(
        database: &Notes,
        author: i64,
        pinned: Option<bool>,
    ) -> Result<Vec<Note>, SqlError> {
        match pinned {
            Some(pinned) => {
                database
                    .rows_named(PINNED_BY_AUTHOR, (author, pinned))
                    .await
            }
            None => database.rows_named(BY_AUTHOR, (author,)).await,
        }
    }

    /// `$1, $2` and on, for `count` values: the one part of a statement
    /// the program writes, and it writes numbers alone.
    fn placeholders(count: usize) -> String {
        let numbered: Vec<String> = (1..=count).map(|number| format!("${number}")).collect();
        numbered.join(", ")
    }

    /// The page of notes after `cursor`, or the first.
    async fn page_of_notes(
        database: &Notes,
        keyset: &Keyset,
        cursor: Option<&str>,
    ) -> Result<Slice<Note>, Box<dyn Error>> {
        let rows: Vec<Note> = match keyset.after::<(i64, i64)>(cursor)? {
            None => database.rows_named(FIRST, (keyset.limit(),)).await?,
            Some((created, id)) => {
                let after = (created, id, keyset.limit());
                database.rows_named(AFTER, after).await?
            }
        };
        Ok(keyset.slice(rows, |note| (note.created, note.id))?)
    }

    fn ids(notes: &[Note]) -> Vec<i64> {
        notes.iter().map(|note| note.id).collect()
    }

    #[tokio::test]
    async fn a_row_is_found_by_its_key_or_is_not_there() {
        let database = seeded().await;
        let found: Option<Note> = database.optional_named(FIND, (4_i64,)).await.unwrap();
        assert_eq!(
            found.map(|note| (note.author, note.pinned)),
            Some((2, true))
        );
        let absent: Option<Note> = database.optional_named(FIND, (99_i64,)).await.unwrap();
        assert_eq!(absent, None);
        // Where a row that is not there is a fault, ask for the one.
        let missing = database.one_named::<Note>(FIND, (99_i64,)).await;
        assert_eq!(missing, Err(SqlError::NoRow));
    }

    #[tokio::test]
    async fn rows_are_filtered_by_the_statement_that_says_so() {
        let database = seeded().await;
        assert_eq!(ids(&notes_of(&database, 1, None).await.unwrap()), [1, 2, 3]);
        assert_eq!(
            ids(&notes_of(&database, 2, Some(true)).await.unwrap()),
            [4, 5]
        );
        assert_eq!(
            notes_of(&database, 2, Some(false)).await.unwrap(),
            Vec::<Note>::new()
        );
        let pinned: u64 = database
            .scalar("SELECT count(*) AS pinned FROM notes WHERE pinned = 1", ())
            .await
            .unwrap();
        assert_eq!(pinned, 2);
    }

    #[tokio::test]
    async fn a_relation_is_a_join_or_two_queries() {
        let database = seeded().await;
        // One statement: each note beside its author.
        let titled: Vec<Titled> = database.rows_named(TITLED, ()).await.unwrap();
        assert_eq!(titled.len(), 5);
        let names: Vec<(i64, String)> = database
            .rows("SELECT id, name FROM authors ORDER BY id", ())
            .await
            .unwrap();
        let first = names.first().map(|(_, name)| name.clone());
        assert_eq!(titled.first().map(|note| note.author_name.clone()), first);

        // Two statements: the authors, then the notes of all of them.
        let authors: Vec<Value> = names.iter().map(|(id, _)| Value::Integer(*id)).collect();
        let of_these = format!(
            "SELECT id, author, title, pinned, created FROM notes WHERE author IN ({}) ORDER BY id",
            placeholders(authors.len())
        );
        let notes: Vec<Note> = database.rows_named(&of_these, authors).await.unwrap();
        assert_eq!(ids(&notes), [1, 2, 3, 4, 5]);
        assert_eq!(placeholders(3), "$1, $2, $3");
        // Either way, the same notes.
        let joined: Vec<&String> = titled.iter().map(|note| &note.title).collect();
        assert_eq!(
            joined,
            notes.iter().map(|note| &note.title).collect::<Vec<_>>()
        );
    }

    #[tokio::test]
    async fn a_query_run_for_each_row_is_seen_by_counting() {
        let database = seeded().await;
        let authors: Vec<(i64,)> = database
            .rows("SELECT id FROM authors ORDER BY id", ())
            .await
            .unwrap();
        // A statement for each author: as many as there are authors.
        let before = sent(&database);
        for (author,) in &authors {
            notes_of(&database, *author, None).await.unwrap();
        }
        assert_eq!(sent(&database) - before, authors.len());
        // The join: one, however many authors there are.
        let before = sent(&database);
        let titled: Vec<Titled> = database.rows_named(TITLED, ()).await.unwrap();
        assert_eq!(sent(&database) - before, 1);
        assert_eq!(titled.len(), 5);
    }

    #[tokio::test]
    async fn statements_are_kept_together_or_not_at_all() {
        let database = seeded().await;
        // The second author's notes become the first's, and the author goes.
        let moved = database
            .together(&[
                Bound::change(
                    "UPDATE notes SET author = $1 WHERE author = $2",
                    (1_i64, 2_i64),
                ),
                Bound::change("DELETE FROM authors WHERE id = $1", (2_i64,)),
            ])
            .await
            .unwrap();
        let changed: Vec<u64> = moved.iter().map(|answer| answer.changed).collect();
        assert_eq!(changed, [2, 1]);

        // One that the database refuses undoes the one before it.
        let refused = database
            .together(&[
                Bound::change("DELETE FROM notes", ()),
                Bound::change(
                    "INSERT INTO authors (id, name) VALUES ($1, $2)",
                    (1_i64, "again"),
                ),
            ])
            .await;
        assert!(matches!(refused, Err(SqlError::Store(_))), "{refused:?}");
        assert_eq!(notes_of(&database, 1, None).await.unwrap().len(), 5);

        // A change that depends on what is there says so in its WHERE,
        // and the count tells whether it was.
        let pin = "UPDATE notes SET pinned = 1 WHERE id = $1 AND pinned = 0";
        assert_eq!(database.change(pin, (1_i64,)).await, Ok(1));
        assert_eq!(database.change(pin, (1_i64,)).await, Ok(0));
    }

    #[tokio::test]
    async fn a_page_by_its_number_is_a_limit_and_an_offset() {
        let database = seeded().await;
        // What a request asked for, held to at most fifty rows a page.
        let asked = Offset::new(2, 2, 50);
        let rows: Vec<Note> = database
            .rows_named(PAGE, (asked.limit(), asked.offset()))
            .await
            .unwrap();
        let total: u64 = database
            .scalar("SELECT count(*) AS total FROM notes", ())
            .await
            .unwrap();
        let page: Page<Note> = asked.page(rows, Some(total));
        assert_eq!(ids(&page.items), [3, 4]);
        assert_eq!((page.page, page.per_page, page.total), (2, 2, Some(5)));
        assert!(page.more);
        let last = Offset::new(3, 2, 50);
        let rows: Vec<Note> = database
            .rows_named(PAGE, (last.limit(), last.offset()))
            .await
            .unwrap();
        let page = last.page(rows, None);
        assert_eq!((ids(&page.items), page.more), (vec![5], false));
    }

    #[tokio::test]
    async fn a_page_by_a_cursor_begins_where_the_last_ended() {
        let database = seeded().await;
        let key = SharedKey::new(Secret::named("CURSOR_KEY", vec![7_u8; 32])).unwrap();
        let keyset = Keyset::new(key.clone(), "notes by created", 2, 50);
        let first = page_of_notes(&database, &keyset, None).await.unwrap();
        assert_eq!(ids(&first.items), [1, 2]);
        let second = page_of_notes(&database, &keyset, first.next.as_deref())
            .await
            .unwrap();
        assert_eq!(ids(&second.items), [3, 4]);
        let third = page_of_notes(&database, &keyset, second.next.as_deref())
            .await
            .unwrap();
        assert_eq!((ids(&third.items), third.next), (vec![5], None));

        // A cursor of this query pages no other.
        let other = Keyset::new(key, "notes by title", 2, 50);
        let refused = other.after::<(i64, i64)>(first.next.as_deref());
        assert_eq!(refused, Err(CursorError::Forged));
    }

    #[tokio::test]
    async fn a_factory_makes_the_same_rows_in_every_run() {
        let (one, again) = (seeded().await, seeded().await);
        let all = "SELECT id, author, title, pinned, created FROM notes ORDER BY id";
        let rows: Vec<Note> = one.rows_named(all, ()).await.unwrap();
        assert_eq!(rows, again.rows_named::<Note>(all, ()).await.unwrap());
        let created: Vec<i64> = rows.iter().map(|note| note.created).collect();
        assert_eq!(
            created,
            [
                1_800_000_000,
                1_800_000_060,
                1_800_000_060,
                1_800_000_120,
                1_800_000_120
            ]
        );
    }
}
