# SQL and migrations

[`lunarlight-sql`](../../crates/lunarlight-sql/README.md) runs SQL you
write by hand, with typed parameters, and versioned migrations. It runs
over `lunarlight-store`'s `Sql` port, so over every database a host has:
Postgres, SQLite, D1 and Spin's.

No query is built for you: what runs is the SQL you wrote. It works
without Moth;
[`lunarlight-moth-sql`](../../crates/lunarlight-moth-sql/README.md) runs
its migrations as an application starts.

## Statements

A `Database` wraps a `Sql`. Parameters are a tuple of Rust values, and
rows are read back as a type you name:

| Method | What it answers |
|---|---|
| `rows::<T>(sql, params)` | every row, each a `T` |
| `one::<T>(sql, params)` | the one row, or `SqlError::NoRow` or `SqlError::Rows` |
| `optional::<T>(sql, params)` | none or one row |
| `scalar::<T>(sql, params)` | the one value of the one row |
| `rows_named`, `one_named`, `optional_named` | the same, each row read into a struct by its columns' names |
| `change(sql, params)` | how many rows it changed |
| `together(statements)` | several statements in one transaction, [a message](queues.md#a-message-sent-with-its-data) among them |

<!-- from: crates/lunarlight-sql/tests/database.rs -->

```rust
let database = Database::new(SqliteSql::in_memory().unwrap());
database.change(NOTES, ()).await.unwrap();
for (id, owner, pinned) in [(1_i64, "ada", true), (2, "ada", false), (3, "bo", false)] {
    let changed = database
        .change(
            "INSERT INTO notes (id, owner, body, pinned, rank) VALUES ($1, $2, $3, $4, $5)",
            (id, owner, vec![1_u8, 2], pinned, None::<i32>),
        )
        .await
        .unwrap();
    assert_eq!(changed, 1);
}
```

<!-- from: crates/lunarlight-sql/tests/database.rs -->

```rust
let one: (String,) = database
    .one("SELECT owner FROM notes WHERE id = $1", (3_i64,))
    .await
    .unwrap();
assert_eq!(one, ("bo".to_owned(),));
let none = database
    .one::<(String,)>("SELECT owner FROM notes WHERE id = $1", (9_i64,))
    .await;
assert_eq!(none, Err(SqlError::NoRow));
```

A row that is not the type asked for is refused, and says which column:

<!-- from: crates/lunarlight-sql/tests/database.rs -->

```rust
let unfit = database
    .rows::<(i64, i64)>("SELECT id, owner FROM notes", ())
    .await;
assert_eq!(
    unfit,
    Err(SqlError::Unfit {
        column: 2,
        wanted: i64::wanted()
    })
);
```

## Rows into structs

A tuple reads a row by the order of its columns. A struct reads one by
their names, through `Named`, with a line for each field:

<!-- from: crates/lunarlight-sql/tests/database.rs -->

```rust
impl Named for NoteRow {
    fn named(columns: &mut Columns<'_>) -> Result<Self, SqlError> {
        Ok(Self {
            id: columns.get("id")?,
            owner: columns.get("owner")?,
            pinned: columns.get("pinned")?,
            rank: columns.get("rank")?,
        })
    }
}
```

The names are those the database reports for the rows: the name a
column is written as, the one `AS` gives it, and each column of a `*`
by its own, compared whatever the case of their letters.

Two columns of one name, as the `id` of each table of a join, are
refused where a field asks for that name. A field that names no column
is refused by the name:

<!-- from: crates/lunarlight-sql/tests/database.rs -->

```rust
let missing = database
    .rows_named::<NoteRow>("SELECT id, owner, pinned FROM notes", ())
    .await;
assert_eq!(
    missing,
    Err(SqlError::Missing {
        column: "rank".to_owned()
    })
);
```

A `NULL` read into a type that is no `Option` is `SqlError::Null`, and a
value of another kind `SqlError::Mistyped`. Each names the column, and
never what it holds.

### The same lines, derived

[`lunarlight-moth-derive`](../../crates/lunarlight-moth-derive/README.md)
is an optional crate that writes that `impl` from the struct's fields,
and nothing else. Nothing of Moth needs it:

<!-- from: crates/lunarlight-moth-derive/tests/named.rs -->

```rust
#[derive(Named)]
pub struct Note {
    pub id: i64,
    #[column(name = "owner_name")]
    pub owner: String,
    pub rank: Option<i32>,
    #[column(optional)]
    pub nick: Option<String>,
    pub done: bool,
    pub data: Vec<u8>,
}
```

- `name` reads a column of another name than the field's.
- `optional` reads a row of a statement that leaves the column out, the
  field as `None`. A column that is there is read as any other is.

Written by hand, an optional column is this line of the `impl`:

<!-- from: crates/lunarlight-moth-derive/tests/named.rs -->

```rust
nick: match columns.get("nick") {
    Err(SqlError::Missing { .. }) => None,
    read => read?,
},
```

A word the derive does not know, `optional` on a field that is no
`Option`, and two fields that read one column are errors while the
application is compiled, each at the place that is off.

## Pages

`Offset` pages by a page's number, and `Keyset` by a cursor that says
where the last page ended. Neither writes SQL: each gives what your
`LIMIT` is bound with, one row more than a page, and reads that row as
more to follow.

<!-- from: crates/lunarlight-sql/src/page.rs -->

```rust
// What a statement ending `LIMIT $1 OFFSET $2` is bound with.
let third = Offset::new(3, 20, 100);
assert_eq!((third.limit(), third.offset()), (21, 40));

// Twenty-one rows were read, so twenty are answered, and more follow.
let page = third.page((0..21).collect::<Vec<i64>>(), Some(75));
assert_eq!((page.items.len(), page.more, page.total), (20, true, Some(75)));
```

A cursor is the values the last row is ordered by, signed with your
key for the one query it names:

<!-- from: crates/lunarlight-sql/src/page.rs -->

```rust
// Three rows were read: two are answered, with a cursor to the rest.
let slice = notes.slice(vec![10_i64, 11, 12], |id| (*id,))?;
assert_eq!(slice.items, [10, 11]);
let cursor = slice.next.ok_or("more rows follow")?;
assert_eq!(notes.after::<(i64,)>(Some(cursor.as_str())), Ok(Some((11,))));

// Another query does not read it.
let tags = Keyset::new(key, "tags by id", 2, 100);
assert_eq!(tags.after::<(i64,)>(Some(cursor.as_str())), Err(CursorError::Forged));
```

| Refused as | A cursor that |
|---|---|
| `long` | is longer than 1024 characters |
| `unreadable` | is no base64url, or shorter than its tag |
| `forged` | was changed, or made under another key or for another query |
| `unfit` | holds, with other values than the query is ordered by |

A `Page` and a `Slice` are written as JSON by `Json`, and
`page_schema!` and `slice_schema!` are their schemas for a
[contract](contracts.md). [From an ORM to SQL](from-an-orm.md) pages a
real table both ways.

## Rows for a test

A `Factory` holds the `INSERT` you wrote, and what makes each of its
parameters. A test sets the values it cares about by name:

<!-- from: crates/lunarlight-sql/src/seed.rs -->

```rust
let notes = Factory::new("INSERT INTO notes (id, owner, pinned) VALUES ($1, $2, $3)")
    .column("id", |draw| draw.row())
    .fixed("owner", "ada")
    .fixed("pinned", false);

// These columns draw nothing, so a source that has nothing serves.
let rows = notes.clone().set("owner", "bo").rows(2, &Undrawn)?;
```

`insert` keeps the rows in one transaction. A seeded `Random` makes the
same rows in every run, and a scripted database needs no runtime.

## One text for every dialect

Parameters are `$1`, `$2`, as Postgres writes them, on every database.
SQLite, D1 and Spin are handed `?1`, `?2`.

A statement that names a parameter it has no value for, or is given a
value it names no parameter for, is refused before it is sent, alike on
every host. What else differs between dialects is yours to write so both
read it, or to write twice by `Database::dialect`.

## Migrations

A migration is a version, a name and a text of statements. A program
carries them as files named for both, `0001_notes.sql`, embedded with
`migrations!` as it is built.

`app.migrate(migrator, migrations)` runs them as the application starts,
after the steps `app.before_migrations` names:

<!-- from: crates/lunarlight-moth-sql/tests/support/migrations.rs -->

```rust
pub fn runner(sqlite: &Arc<SqliteSql>) -> Runner {
    let clock = StoppedClock::default();
    let kv = SqlKv::new(Arc::clone(sqlite), LEASES);
    let leases = Leases::new(
        kv,
        clock.clone(),
        vec!["migrations".to_owned()],
        Duration::from_secs(300),
    )
    .unwrap();
    Migrator::new(
        Arc::clone(sqlite),
        leases,
        StoppedTimer::new(&clock),
        "web-1",
    )
}
```

<!-- from: crates/lunarlight-moth-sql/tests/app.rs -->

```rust
let sqlite = sqlite();
let app = laid_out(&sqlite)
    .migrate(runner(&sqlite), one("CREATE TABLE notes (id INTEGER);"))
    .unwrap();
let app = app.start(Runs::nothing()).await.unwrap();
assert_eq!(recorded(&sqlite, "app").await, [(1, "done".to_owned())]);
// Started, it has no step left, and runs none again.
assert!(app.start(Runs::nothing()).await.is_ok());
```

The `Migrator` takes a lease first, so however many copies of the
application start together, each migration runs once. It refuses to run
where:

- a migration that ran was changed, which its SHA-256 checksum tells;
- one ran that the program does not list;
- one that has not run is below one that has, unless
  `Migrator::out_of_order` says to run it;
- one begins or ends a transaction of its own.

Each runs in a transaction of its own that records it. Where a database
keeps a layout change that failed, `Ddl::Kept` stops every run until
someone repairs it.

## From the command line

`lunarlight-moth-cli` runs, reads and repairs the same lists without
starting the application: `migrate run`, `migrate status` and
`migrate repair VERSION --done` or `--undone`. [Commands](commands.md)
shows the program.

## A database another host holds

An application that runs in a Worker and on a native host, or in a
Worker beside a Durable Object, keeps one database on one of them. The
others reach it over HTTP with `lunarlight-store`'s `remote` feature: a
`remote::Client` is a `Sql`, so `Database` and the migrations run over it
unchanged.

The host that holds the database answers them with `moth-sql`'s
`remote` feature:

```text
let catalog = Catalog::new(Dialect::Sqlite)
    .query("notes.all", "SELECT id, body FROM notes")?
    .change("notes.add", "INSERT INTO notes (id, body) VALUES (?1, ?2)")?;
let terms = Terms::new(catalog, Shared::new(key)?);
let seen = KvSeen::new(kv, clock.clone(), vec!["sql".to_owned()])?;
let server = Server::new(sql, terms, verifier, clock, seen)?;
let app = App::new(context).answer_remote_sql("/sql", server)?;
```

No SQL crosses the wire. Both sides hold the same catalog, and a request
names a statement in it with its values. Each request and each answer is
signed under a key both hold. `KvSeen` keeps the ids the server took,
so a replay is refused by every host.

An answer is signed byte for byte, so the route's are never packed: each
says `Cache-Control: no-store, no-transform`, which Moth and a platform
that packs on its own both leave as it is.

The specification is [l3-work.md](../spec/l3-work.md), and what an
application adds is in [moth.md](../spec/moth.md#sql-and-migrations).
The remote database is in [l3-storage.md](../spec/l3-storage.md).
