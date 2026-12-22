# From an ORM to SQL

[`lunarlight-moth-sql`](../../crates/lunarlight-moth-sql/README.md) has no
models and builds no query. What runs is the SQL you wrote.

This page takes the habits of an ORM one at a time, and shows each as a
statement and the few lines around it. [SQL and migrations](sql.md) is
the reference.

Every example is run by the crate's tests over SQLite in memory, and
reads the same on Postgres.

## A model is a struct

A table has no class. A row is read into a struct of your own by the
names of its columns, a line for each field:

<!-- from: crates/lunarlight-moth-sql/tests/guide.rs -->

```rust
/// A note, as the application holds one.
#[derive(Debug, Clone, PartialEq)]
struct Note {
    id: i64,
    author: i64,
    title: String,
    pinned: bool,
    created: i64,
}
```

<!-- from: crates/lunarlight-moth-sql/tests/guide.rs -->

```rust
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
```

The names are those the database reports for the rows, so the order a
statement lists its columns in is none the struct depends on, and a `*`
reads each column of the table by its own. An expression is given a
name with `AS`.

A field that names no column, a `NULL` read into a type that is no
`Option`, and a value of another kind are each an error that names the
column.

## Finding a row

`find` is a `SELECT` by the key. `optional_named` answers `None` where
the row is not there, and `one_named` refuses with `SqlError::NoRow`:

<!-- from: crates/lunarlight-moth-sql/tests/guide.rs -->

```rust
const FIND: &str = "SELECT id, author, title, pinned, created FROM notes WHERE id = $1";
```

<!-- from: crates/lunarlight-moth-sql/tests/guide.rs -->

```rust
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
```

## Filtering

A `where` chain is a `WHERE`. A filter that is sometimes there is two
statements, and the program chooses one:

<!-- from: crates/lunarlight-moth-sql/tests/guide.rs -->

```rust
const BY_AUTHOR: &str = "SELECT id, author, title, pinned, created FROM notes \
    WHERE author = $1 ORDER BY id";
const PINNED_BY_AUTHOR: &str = "SELECT id, author, title, pinned, created FROM notes \
    WHERE author = $1 AND pinned = $2 ORDER BY id";
```

<!-- from: crates/lunarlight-moth-sql/tests/guide.rs -->

```rust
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
```

A count, a sum or any one value is a `scalar`:

<!-- from: crates/lunarlight-moth-sql/tests/guide.rs -->

```rust
let pinned: u64 = database
    .scalar("SELECT count(*) AS pinned FROM notes WHERE pinned = 1", ())
    .await
    .unwrap();
```

## Relations

A relation is a column that holds another table's key. There are two
ways to read one, and you choose by the statement you write.

**A join** reads both sides in one statement. The struct it is read
into is the shape of that answer, not of a table:

<!-- from: crates/lunarlight-moth-sql/tests/guide.rs -->

```rust
const TITLED: &str = "SELECT notes.title, authors.name AS author_name FROM notes \
    JOIN authors ON authors.id = notes.author ORDER BY notes.id";
```

<!-- from: crates/lunarlight-moth-sql/tests/guide.rs -->

```rust
/// A note's title beside its author's name.
#[derive(Debug, PartialEq)]
struct Titled {
    title: String,
    author_name: String,
}
```

**Two queries** read one side, then the other for all of its keys at
once. The list of parameters is the one part the program writes, and it
writes numbers alone:

<!-- from: crates/lunarlight-moth-sql/tests/guide.rs -->

```rust
/// `$1, $2` and on, for `count` values: the one part of a statement
/// the program writes, and it writes numbers alone.
fn placeholders(count: usize) -> String {
    let numbered: Vec<String> = (1..=count).map(|number| format!("${number}")).collect();
    numbered.join(", ")
}
```

<!-- from: crates/lunarlight-moth-sql/tests/guide.rs -->

```rust
let authors: Vec<Value> = names.iter().map(|(id, _)| Value::Integer(*id)).collect();
let of_these = format!(
    "SELECT id, author, title, pinned, created FROM notes WHERE author IN ({}) ORDER BY id",
    placeholders(authors.len())
);
let notes: Vec<Note> = database.rows_named(&of_these, authors).await.unwrap();
```

Ask nothing where there are no keys: `IN ()` is no SQL on Postgres.

## N+1, and how to see it

An ORM runs a query for each row of another when a relation is read in
a loop. Here that loop is one you wrote, so it is in plain sight, and a
test can count it.

A database that counts what it is sent is a few lines over the port:

<!-- from: crates/lunarlight-moth-sql/tests/guide.rs -->

```rust
/// A database that counts the transactions it is sent.
struct Counting<S> {
    inner: S,
    sent: AtomicUsize,
}
```

<!-- from: crates/lunarlight-moth-sql/tests/guide.rs -->

```rust
impl<S: Sql> Sql for Counting<S> {
    fn dialect(&self) -> Dialect {
        self.inner.dialect()
    }

    async fn transaction(&self, statements: Vec<Statement>) -> Result<Vec<Answer>, StoreError> {
        self.sent.fetch_add(1, Ordering::Relaxed);
        self.inner.transaction(statements).await
    }
}
```

A statement for each author is as many as there are authors, and the
join is one:

<!-- from: crates/lunarlight-moth-sql/tests/guide.rs -->

```rust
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
```

## Transactions

There is no transaction to open and forget. `together` runs a list of
statements all or none:

<!-- from: crates/lunarlight-moth-sql/tests/guide.rs -->

```rust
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
```

One the database refuses undoes those before it:

<!-- from: crates/lunarlight-moth-sql/tests/guide.rs -->

```rust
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
```

The statements are given at once, as that is what a database behind a
binding or an HTTP call can do. A change that depends on what is there
says so in its `WHERE`, and the count tells whether it was:

<!-- from: crates/lunarlight-moth-sql/tests/guide.rs -->

```rust
// A change that depends on what is there says so in its WHERE,
// and the count tells whether it was.
let pin = "UPDATE notes SET pinned = 1 WHERE id = $1 AND pinned = 0";
assert_eq!(database.change(pin, (1_i64,)).await, Ok(1));
assert_eq!(database.change(pin, (1_i64,)).await, Ok(0));
```

## Pagination

**By a page's number.** `Offset` holds what a request asked for to
bounds, and gives what the statement's `LIMIT` and `OFFSET` are bound
with:

<!-- from: crates/lunarlight-moth-sql/tests/guide.rs -->

```rust
const PAGE: &str = "SELECT id, author, title, pinned, created FROM notes \
    ORDER BY created, id LIMIT $1 OFFSET $2";
```

<!-- from: crates/lunarlight-moth-sql/tests/guide.rs -->

```rust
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
```

**By a cursor.** `Keyset` pages from where the last page ended, so a
page costs the same however deep it is, and a row added meanwhile moves
none. The statement orders by columns that together are unique:

<!-- from: crates/lunarlight-moth-sql/tests/guide.rs -->

```rust
const FIRST: &str = "SELECT id, author, title, pinned, created FROM notes \
    ORDER BY created, id LIMIT $1";
const AFTER: &str = "SELECT id, author, title, pinned, created FROM notes \
    WHERE (created, id) > ($1, $2) ORDER BY created, id LIMIT $3";
```

<!-- from: crates/lunarlight-moth-sql/tests/guide.rs -->

```rust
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
```

<!-- from: crates/lunarlight-moth-sql/tests/guide.rs -->

```rust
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
```

A cursor is signed with your key and made for one query by its name. A
client cannot make or change one, and another query refuses it:

<!-- from: crates/lunarlight-moth-sql/tests/guide.rs -->

```rust
// A cursor of this query pages no other.
let other = Keyset::new(key, "notes by title", 2, 50);
let refused = other.after::<(i64, i64)>(first.next.as_deref());
assert_eq!(refused, Err(CursorError::Forged));
```

It is signed, not sealed: order by nothing a client may not read.

A `Page` and a `Slice` are answered as JSON by `Json(page)`.
`page_schema!` and `slice_schema!` are their schemas for a
[contract](contracts.md).

## Factories and seeding

A factory describes a row once: the `INSERT` you wrote, and what makes
each of its parameters.

<!-- from: crates/lunarlight-moth-sql/tests/guide.rs -->

```rust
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
```

A test asks for rows and sets only what it cares about:

<!-- from: crates/lunarlight-moth-sql/tests/guide.rs -->

```rust
let random = FakeRandom::seeded(7);
authors().insert(&database, 2, &random).await.unwrap();
notes().insert(&database, 3, &random).await.unwrap();
let of_the_second = notes()
    .set("author", 2_i64)
    .set("pinned", true)
    .counting_from(4);
of_the_second.insert(&database, 2, &random).await.unwrap();
```

The values come from the `Random` port, so a seeded source makes the
same rows in every run. `Factory::rows` makes them with no database at
all, and `insert` keeps them in one transaction.

The specification is [moth.md](../spec/moth.md#sql-and-migrations).
