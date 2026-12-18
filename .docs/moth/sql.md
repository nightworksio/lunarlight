# SQL and migrations

[`lunarlight-moth-sql`](../../crates/lunarlight-moth-sql/README.md) runs
SQL you write by hand, with typed parameters, and versioned migrations.
It runs over `lunarlight-store`'s `Sql` port, so over every database a
host has: Postgres, SQLite, D1 and Spin's.

No query is built for you: what runs is the SQL you wrote.

## Statements

A `Database` wraps a `Sql`. Parameters are a tuple of Rust values, and
rows are read back as a type you name:

| Method | What it answers |
|---|---|
| `rows::<T>(sql, params)` | every row, each a `T` |
| `one::<T>(sql, params)` | the one row, or `SqlError::NoRow` or `SqlError::Rows` |
| `optional::<T>(sql, params)` | none or one row |
| `change(sql, params)` | how many rows it changed |
| `together(statements)` | several statements in one transaction |

<!-- from: crates/lunarlight-moth-sql/tests/database.rs -->

```rust
let database = Database::new(Sqlite::in_memory().unwrap());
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

<!-- from: crates/lunarlight-moth-sql/tests/database.rs -->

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

<!-- from: crates/lunarlight-moth-sql/tests/database.rs -->

```rust
let unfit = database
    .rows::<(i64, i64)>("SELECT id, owner FROM notes", ())
    .await;
assert_eq!(
    unfit,
    Err(SqlError::Unfit {
        column: 2,
        wanted: "an integer"
    })
);
```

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
pub fn runner(sqlite: &Arc<Sqlite>) -> Runner {
    let clock = FakeClock::default();
    let kv = SqlKv::new(Arc::clone(sqlite), LEASES);
    let leases = Leases::new(
        kv,
        clock.clone(),
        vec!["migrations".to_owned()],
        Duration::from_secs(300),
    )
    .unwrap();
    Migrator::new(Arc::clone(sqlite), leases, FakeTimer::new(&clock), "web-1")
}
```

<!-- from: crates/lunarlight-moth-sql/tests/app.rs -->

```rust
let sqlite = sqlite();
let app = laid_out(&sqlite)
    .migrate(runner(&sqlite), one("CREATE TABLE notes (id INTEGER);"))
    .unwrap();
let app = app.start().await.unwrap();
assert_eq!(recorded(&sqlite, "app").await, [(1, "done".to_owned())]);
// Started, it has no step left, and runs none again.
assert!(app.start().await.is_ok());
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

The specification is [moth.md](../spec/moth.md#sql-and-migrations).
