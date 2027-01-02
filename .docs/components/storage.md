---
goal: Store things
---

# Keeping state

The ports a program keeps its state behind, so the same code runs beside
Postgres, over one SQLite file, in a Worker whose database is a binding,
and in a test.

| Component | What it is for | Rust | PHP | TypeScript |
|---|---|---|---|---|
| [`store`](#store) | `Kv` and `Sql` ports, records, migrations, rate limits | yes | | |
| [`store-*` backends](#the-backends) | each port over one database | yes | | |
| [`cache`](#cache) | a value kept for a time, worked out once however many ask | yes | | |
| [`audit`](#audit) | an audit log of who did what to what, and when | yes | | |
| [`sql`](#sql) | statements written by hand, their rows and pages, and migrations | yes | | |
| [`files`](#files) | files below a directory, written whole or not at all | yes | | |
| [`files-*` backends](#the-backends) | the files port over a disk or a bucket | yes | | |
| [`claim`](#claim) | a lock held across processes, in a file that says who holds it | yes | | |

## `store`

What a program asks of a database is small: write this only if nobody
else has, and run these statements together or not at all. These are the
two ports:

- `Kv`, a key-value store whose versionstamps make a write conditional
  on what was read;
- `Sql`, a database that runs `Statement`s in one transaction and
  answers each, its rows with the names of their columns.

A `Kv` that can makes several writes together or none of them with
`write_together`, each held to the versionstamp it read, and says by
`together` how many it makes at once; one whose host cannot says none,
and refuses every batch. A `Write::Check` among them holds a key that was
only read, and writes nothing.

A transaction keeps all of its statements or none, but they may see
what another transaction kept between them, as Postgres at its default
level does. So a read that a write depends on belongs in the write's own
statement, in its `WHERE` or its `SET`: that holds on every database.

On them stand `SqlKv` (a `Kv` in one table of any `Sql`), `Records`
(typed values, each change made at the version it read, and tried again
where another writer came first), and `migrate`, which brings a
database to the layout a program knows once, however many copies start
together.

What one thing keeps over several records is changed by
`Records::update_together`, each record of a type of its own:

<!-- from: crates/lunarlight-store/src/records/several.rs -->

```rust
use lunarlight_store::{At, Change, MemoryKv, RecordError, Records};

/// Gives the person `id` the name `name` where nobody has it, and
/// answers whether it did.
async fn named(
    records: &Records<MemoryKv>,
    id: &str,
    name: &str,
) -> Result<bool, RecordError> {
    let person = At::<String>::new(["people".to_owned(), id.to_owned()]);
    let holder = At::<String>::new(["names".to_owned(), name.to_owned()]);
    let (_, made) = records
        .update_together(&(person, holder), |(_, holder)| match holder {
            Some(_) => (Change::Leave, Change::Leave),
            None => (Change::Keep(name.to_owned()), Change::Keep(id.to_owned())),
        })
        .await?;
    Ok(made != Change::Leave)
}

let records = Records::new(MemoryKv::new());
assert!(named(&records, "7", "ada").await?);
assert!(!named(&records, "8", "ada").await?);
```

- All of them are written or none. Each is held to what was read, one that
  is left as it is or was not there included.
- Where one moved, all are read again and the function is asked again, as
  often as `Attempts` says. So mail is sent from what the call answers,
  never inside the function, and the time is read inside it.
- A store that writes fewer keys together refuses them before the function
  is asked: Spin's, Fastly's, a forge's branch, and a DynamoDB table that is
  not said to be in one region.

How many records there are may be known only as the call is made. A `Vec` or
a slice holds as many of one shape as there are, here two records for each
person. All are changed, or none:

<!-- from: crates/lunarlight-store/src/records/several.rs -->

```rust
use lunarlight_store::{At, Change, MemoryKv, RecordError, Records};

/// Gives each of `people`, an id and a name, that name, where nobody has
/// any of them: all are named, or nobody is.
async fn all_named(
    records: &Records<MemoryKv>,
    people: &[(&str, &str)],
) -> Result<bool, RecordError> {
    let at = |kind: &str, of: &str| At::<String>::new([kind.to_owned(), of.to_owned()]);
    let pairs: Vec<_> = people
        .iter()
        .map(|(id, name)| (at("people", id), at("names", name)))
        .collect();
    let mut free = false;
    records
        .update_together(&pairs, |held| {
            free = held.iter().all(|(_, holder)| holder.is_none());
            let changes = people.iter().map(|&(id, name)| {
                if free {
                    (Change::Keep(name.to_owned()), Change::Keep(id.to_owned()))
                } else {
                    (Change::Leave, Change::Leave)
                }
            });
            changes.collect()
        })
        .await?;
    Ok(free)
}

let records = Records::new(MemoryKv::new());
assert!(all_named(&records, &[("7", "ada"), ("8", "grace")]).await?);
assert!(!all_named(&records, &[("9", "joan"), ("10", "ada")]).await?);
```

- What was read comes as a `Vec` in the list's order, and is answered by one
  as long. One of another length is refused as `RecordError::Unmatched`,
  with nothing written and no second try.
- A list of none reads and writes nothing, over any store: the function is
  asked once, with an empty list.
- The store is asked whether it takes every record of the list, before any is
  read. With more than it takes, keep what must change together in fewer
  records, or split what need not into lists of at most `together()`. Each of
  those is all or none, and a run may stop between two.

`Records::versioned` and `Change::write_at` are its two halves, for a batch
that is put together by hand.

The keys under a prefix are read a page at a time by `Kv::page`: at most
a `PageSize` of them, never more than 1000, and a `Cursor` the next page
is asked with. A cursor crosses to another request as a text, and a
store refuses one under another prefix than its own.

<!-- from: crates/lunarlight-store/src/page.rs -->

```rust
use lunarlight_store::{Cursor, Page, PageSize};

let notes = ["notes".to_owned()];
let keys = ["b", "a", "c"].map(|note| vec!["notes".to_owned(), note.to_owned()]);
let two = PageSize::new(2)?;

let first = Page::cut(&notes, keys.to_vec(), None, two)?;
assert_eq!(first.keys, [keys[1].clone(), keys[0].clone()]);

// A cursor crosses to another request as a text, and is read back.
let text = first.next.map(|cursor| cursor.expose()).unwrap_or_default();
assert_eq!(text, "notes~.notes~b~");
let next = Cursor::read(&text)?;

let last = Page::cut(&notes, keys.to_vec(), Some(&next), two)?;
assert_eq!(last.keys, [keys[2].clone()]);
assert!(last.next.is_none());
```

Each store pages in an order of its own, and answers every key that
stays under the prefix once. A key made or deleted between two pages is
answered once or not at all. A page may hold fewer keys than it was
asked for, and none: the listing is done where `next` is none.

| Store | Its order | What a page reads |
|---|---|---|
| `MemoryKv` | the keys' parts, byte by byte | the page |
| `SqlKv` | the keys' names, byte by byte | one row past the page |
| `store-deno-kv` | the keys' parts, byte by byte | one entry past the page, with its value |
| `store-dynamodb` | the sort keys, byte by byte; over the whole table, a scan's | the page, in one request |
| `store-spin` | the keys' parts, byte by byte | every name, and the page's cells |
| `store-fastly-kv` | the keys' parts, byte by byte | the names under the prefix, and the page's items |
| `store-forge` | the keys' parts, byte by byte | the tree of the prefix, and no value |

`Sealed` and `Pieced` page as the store beneath them does. A cursor
names no store, so keep it with the one that answered it. It is a place
and no permission: a text that was altered is refused, or is another
place under the same prefix.

Every store writes a key of `MOST_KEY_BYTES`, 512: its parts' bytes and one
for each part. `store-fastly-kv` writes any of 341, as Fastly names an item in
1024 bytes and a byte may be written as three, and a longer one where its name
fits, which `keeps` tells. A value is held to the store's own `most_value`.

A write past them is refused before the store is asked, in one sentence on
every backend, so a key too long for one store is found on any.

Only a write is held to the bound of a key. A record under a longer one is
read, listed and deleted, and one batch moves it to a shorter key:

- `Write::Delete` of the longer key, and `Write::Set` of the shorter;
- where the store writes nothing together, a write and then a delete.

| Store | The largest value |
|---|---|
| `MemoryKv` | all it holds, 64 MiB unless told otherwise |
| `SqlKv` | a row of its database, less the rest of the row: about 2 MB on D1 and in a Durable Object |
| `store-deno-kv` | 64 KiB |
| `store-dynamodb` | 407,552 bytes: an item's 400 KB less 2 KB for its key |
| `store-forge` | what an answer within the API's limits holds at the longest path |
| `store-spin` | none of its own |

`Pieced` keeps a key 28 bytes shorter than the store beneath, for the
parts each piece's key adds, and a value of its pieces. `Sealed` keeps
what the store beneath keeps, the seal's bytes counted in the value.

Does a store hold values in `crypto`'s earlier sealed form, which has no salt?
Then make its `Sealed` with `opening_earlier`. It reads both forms and writes
the one of today, so a value is sealed anew when next you write it. Without it
such a value is refused, and stays where it is. Once each was written again,
leave `opening_earlier` out.

A rate limit is kept in any `Kv`, as a token bucket or a window:

<!-- from: crates/lunarlight-store/src/limit.rs -->

```rust
use std::time::Duration;

use lunarlight_store::{Limit, Mode, Rate, Window};

let per_address = Limit::new("per-address", Rate::every(Duration::from_millis(100)).burst(20));
assert_eq!(per_address.name(), "per-address");
let sign_in = Limit::new("sign-in", Window::of(Duration::from_secs(60)).holds(5));
assert!(matches!(sign_in.mode(), Mode::Window(_)));
```

<!-- from: crates/lunarlight-store/src/limit/window.rs -->

```rust
let window = Window::of(Duration::from_secs(60)).holds(2).starting(Starts::AtFirst);
let now = Timestamp::from_second(1_800_000_030).unwrap();
let mut tally = Tally::NONE;
assert!(tally.take(window, now, 1).admitted());
assert_eq!((tally.start(), tally.count()), (now, 1));
assert!(tally.take(window, now, 1).admitted());
let refused = tally.take(window, now, 1);
assert!(!refused.admitted() && refused.first());
assert_eq!(refused.wait(), Some(Duration::from_secs(60)));
```

A `StoreError` says why a port did not do what it was asked, and whether
it may work the next time, by SQLite's and Postgres's own codes, never
quoting a row. See the
[crate README](../../crates/lunarlight-store/README.md) and
[the spec](../spec/l3-storage.md).

## `cache`

A value kept for a time over any `Kv`, worked out once however many ask
for it, in one process and across several.

<!-- from: crates/lunarlight-cache/src/lib.rs -->

```rust
let euro = RATES.key("eur")?;
let first = cache.get(&euro, async || Ok::<_, ()>("1.08".to_owned())).await;
assert_eq!(first.unwrap().value, "1.08");
```

- A `Kind` is declared once: its name, its type, its `Lifetimes`, and
  whom it is for. One for a `Subject` has no key without saying whom.
- `get` works a value out where there is none. `look` and `refresh` are
  its two steps, for a host that answers first and works after.
- `stale_while_revalidate` and `stale_if_error` have the meanings RFC
  5861 gives them.
- An entry that cannot be read is a miss, and a store that fails leaves
  the work done and its answer served.

A store has no expiry, so an entry carries its own times. Nothing
removes one nobody asks for again but `Cache::sweep`, which the
application calls on a schedule.

See the [crate README](../../crates/lunarlight-cache/README.md) and
[the spec](../spec/l3-storage.md).

## `audit`

Who did what to what, and when, kept in the `Kv` every instance shares.
The actor and the target are secrets, so a dump of an entry shows
neither:

<!-- from: crates/lunarlight-audit/src/lib.rs -->

```rust
let clock = StoppedClock::at("2026-12-16T09:00:00Z".parse()?);
let audit = Audit::new("audit", FakeKv::default(), clock, FakeRandom::seeded(7));
answered(audit.record("user:7", "note.delete", "note:12"))??;

let entries = answered(audit.entries())??;
assert_eq!(entries[0].action(), "note.delete");
assert_eq!(entries[0].actor().expose(), "user:7");
assert!(!format!("{:?}", entries[0]).contains("user:7"));
```

- Each entry is written once, under its instant and a random suffix, so
  two instances never write over each other.
- `between` reads a stretch of time. `forget_before` deletes what need not
  be kept, and counts a key the log does not write in place of stopping.
- A field past its bound, or of a control character, is refused whole.

See the [crate README](../../crates/lunarlight-audit/README.md) and
[the spec](../spec/l3-storage.md).

## `sql`

SQL you write by hand over any `Sql`. A `Database` binds each value by its
Rust type and reads rows back as a type you name, by the order of their
columns or by their names:

<!-- from: crates/lunarlight-sql/src/lib.rs -->

```rust
impl Named for Note {
    fn named(columns: &mut Columns<'_>) -> Result<Self, SqlError> {
        Ok(Self {
            id: columns.get("id")?,
            owner: columns.get("owner")?,
            rank: columns.get("rank")?,
        })
    }
}
```

`Offset` and `Keyset` page a statement by a number and by a signed cursor,
`Factory` makes the rows of a test, and `Migrator` runs a list of
migrations once, under a lease, however many copies of a program start
together. Moth's [SQL page](../moth/sql.md) shows each at work. See the
[crate README](../../crates/lunarlight-sql/README.md) and
[the spec](../spec/l3-work.md).

## `files`

A path that never climbs out of its directory, nothing followed through
a link, and a write that is whole or not at all:

<!-- from: crates/lunarlight-files/src/lib.rs -->

```rust
use lunarlight_files::{Below, Names, Separators};

let state = Below::new("state/./session.json")?;
assert_eq!(state.as_str(), "state/session.json");
assert_eq!(state.name(), "session.json");

assert_eq!(Below::new("../etc/passwd").unwrap_err().kind(), "parent");
assert_eq!(Below::with("CON.txt", Names::Portable).unwrap_err().kind(), "unportable");
```

`Files` is the port, and `Kept` the mode a write gives its file, such
as `Kept::OWNER`.

Beside a read, a write and a removal, the port makes a file only where
nothing stands, moves, makes a directory, looks and lists. What a
backend cannot do without replacing a file it refuses as unsupported: a
bucket moves nothing.

Two refusals have kinds of their own, as they leave something behind.
`Unflushed` is in its place and may not survive a power cut, and `Partial`
was written over where it stands, in part.

`walk` names every file below a directory, by pages, in the order of the
bytes of their paths. A disk, a bucket of S3's or R2's and a branch on a
forge all walk. A page holds the cursor the next is asked after, and
the walk is done where a page holds none.

A walk goes at most 32 directories deep and names at most 10,000 files
unless the `Walk` says otherwise, and refuses past either. A cursor is
taken only where it was made: one from another backend, another bucket,
root or directory, or one that was changed, is refused.

On a branch a walk is of one commit, which its cursor names. Where the
forge holds that commit no more, the page is refused as expired, and
the walk is started again.

Over the host's file system, `StdFiles::unpack` unpacks a
[`tar`](formats.md#tar) archive below a directory, or a gzipped one
through [`gzip`](formats.md#gzip), and `StdFiles::unpacking` one that
arrives in pieces. All of it is put in its place, or nothing, and no link is
made.

Its names are held to ones every platform takes, in any script, unless
the caller asks for printable ASCII or takes any.

Each entry is made under a hidden directory and moved once the archive has
ended. Its owners, times and permissions are given where you ask for them,
and its set-user bits never.

A client is handed the right to one file for a time, so that the program
passes none of its bytes on. `SignedReads` signs a link that reads,
`SignedUploads` an upload held to a size, a media type and a checksum, and
`UnboundedUploads` one held to no size.

A bucket of S3's signs all three, R2's the first and the last, and a
directory of the host the first two, through a route that checks each
grant. A link is a secret until it expires.

See the
[crate README](../../crates/lunarlight-files/README.md) and
[the spec](../spec/l3-files.md).

## `claim`

A lock between processes: a job that two of them start at once is done by
one. The claim is a file that names its holder, and one whose holder is
gone is taken over:

<!-- from: crates/lunarlight-claim/src/lib.rs -->

```rust
let claim = Claim::new(&files, &timer, Unasked, directory, lifetime)?;

let Taken::Held(mut held) = claim.wait("the nightly import", lifetime).await? else {
    return Ok(());
};
let done = claim.during(&mut held, async { "imported" }).await?;
assert_eq!(done, Some("imported"));
assert!(claim.release(held).await?);
```

`Presence` says whether a holder lives.
[`claim-std`](../../crates/lunarlight-claim-std/README.md) answers it for a
machine with a disk, by a lock the system lets go of as a process ends.
Where nobody can say, as of another machine, a holder is gone once it was
silent for its whole lifetime.

A person can take a claim from a holder that lives, by `claim.seize` and the
fence they saw. The holder finds out at its next renewal.

exFAT, as on many an external drive, names no file in one step on a Mac, so a
claim is refused there. `claim.reserving(true)` takes it all the same.

A crash in the moment it is made then leaves it held by somebody unknown,
`Taken::Unread`, until a person frees it by `claim.seize_unread`.

`held.fence()` is higher each time the claim is taken. Send it with each
write and refuse a lower one, and a holder that lost its claim and does not
know it writes nothing.

For a turn between the tasks of one process, take
[`lock`](time.md#lock); between processes that share a database, the lease
of [`store`](#store). See the
[crate README](../../crates/lunarlight-claim/README.md),
[the spec](../spec/l3-work.md) and
[`vectors/claim`](../../vectors/claim).

## The backends

| Backend | Port | Where it runs |
|---|---|---|
| [`store-postgres`](../../crates/lunarlight-store-postgres/README.md) | `Sql` | native |
| [`store-sqlite`](../../crates/lunarlight-store-sqlite/README.md) | `Sql` | native |
| [`store-d1`](../../crates/lunarlight-store-d1/README.md) | `Sql` | Cloudflare D1 |
| [`store-durable-object`](../../crates/lunarlight-store-durable-object/README.md) | `Sql` | a Durable Object's storage |
| [`store-js`](../../crates/lunarlight-store-js/README.md) | `Sql` | what every SQLite behind a JavaScript binding shares |
| [`store-sqlite-dialect`](../../crates/lunarlight-store-sqlite-dialect/README.md) | `Sql` | what every backend over SQLite shares |
| [`store-postgres-dialect`](../../crates/lunarlight-store-postgres-dialect/README.md) | `Sql` | what every backend over Postgres shares |
| [`store-spin`](../../crates/lunarlight-store-spin/README.md) | `Kv`, `Sql` | Spin's key-value store, SQLite and Postgres |
| [`store-deno-kv`](../../crates/lunarlight-store-deno-kv/README.md) | `Kv` | Deno KV |
| [`store-dynamodb`](../../crates/lunarlight-store-dynamodb/README.md) | `Kv` | a DynamoDB table |
| [`store-forge`](../../crates/lunarlight-store-forge/README.md) | `Kv` | a branch on GitHub, GitLab or Forgejo |
| [`files-std`](../../crates/lunarlight-files-std/README.md) | `Files` | the host's file system |
| [`files-s3`](../../crates/lunarlight-files-s3/README.md) | `Files` | S3, or any service that speaks its API |
| [`files-r2`](../../crates/lunarlight-files-r2/README.md) | `Files` | a Cloudflare R2 bucket |
| [`files-forge`](../../crates/lunarlight-files-forge/README.md) | `Files` | a branch on GitHub, GitLab or Forgejo, and the files of one commit read |

Every one of them but `store-forge` answers what was last written, and is
`Current`, as sign-in, workflows and a queue's `Once` ask. `SqlKv` is where its
database is.

A DynamoDB table is one that all your hosts reach in one region, or a global
table with multi-Region strong consistency. Any other global table lets a
writer through in each region, so a lease would have a holder in each.

A function that keeps something takes the port, and the application hands
it the backend. Over SQLite, in a file of its own:

<!-- from: crates/lunarlight-store-sqlite/src/lib.rs -->

```rust
use std::time::Duration;

use lunarlight_store::{Sql, Statement, StoreError, Value};
use lunarlight_store_sqlite::SqliteSql;

/// Counts one more visit to `page`, and answers how many it has had.
async fn visit(sql: &impl Sql, page: &str) -> Result<Option<i64>, StoreError> {
    let at = sql.dialect().at(1);
    let count = format!(
        "INSERT INTO visits (page, seen) VALUES ({at}, 1) \
         ON CONFLICT (page) DO UPDATE SET seen = visits.seen + 1"
    );
    let read = format!("SELECT seen FROM visits WHERE page = {at}");
    let answers = sql
        .transaction(vec![
            Statement::change(count, vec![page.into()]),
            Statement::query(read, vec![page.into()]),
        ])
        .await?;
    let row = answers.last().and_then(|read| read.rows.first());
    Ok(match row.map(Vec::as_slice) {
        Some([Value::Integer(seen)]) => Some(*seen),
        _ => None,
    })
}

// A file of the application's own, which waits up to five seconds for
// another process that holds it.
let sql = SqliteSql::open(&folder.join("visits.db"), Duration::from_secs(5))?;
let table = "CREATE TABLE IF NOT EXISTS visits (page TEXT PRIMARY KEY, seen INTEGER NOT NULL)";
sql.transaction(vec![Statement::change(table, vec![])]).await?;
visit(&sql, "/").await?;
assert_eq!(visit(&sql, "/").await?, Some(2));
```

Over Postgres, with its address a secret:

<!-- from: crates/lunarlight-store-postgres/src/lib.rs -->

```rust
use lunarlight_secret::Secret;
use lunarlight_store::{Sql, Statement, StoreError, Value};
use lunarlight_store_postgres::{Options, PostgresSql};

/// Counts one more visit to `page`, and answers how many it has had.
async fn visit(sql: &impl Sql, page: &str) -> Result<Option<i64>, StoreError> {
    let at = sql.dialect().at(1);
    let count = format!(
        "INSERT INTO visits (page, seen) VALUES ({at}, 1) \
         ON CONFLICT (page) DO UPDATE SET seen = visits.seen + 1"
    );
    let read = format!("SELECT seen FROM visits WHERE page = {at}");
    let answers = sql
        .transaction(vec![
            Statement::change(count, vec![page.into()]),
            Statement::query(read, vec![page.into()]),
        ])
        .await?;
    let row = answers.last().and_then(|read| read.rows.first());
    Ok(match row.map(Vec::as_slice) {
        Some([Value::Integer(seen)]) => Some(*seen),
        _ => None,
    })
}

// The address holds a password, so it is a secret, and an error names it
// by its name alone.
let address = Secret::named("DATABASE_URL", std::env::var("DATABASE_URL")?);
let sql = PostgresSql::connect(&address, &Options::default()).await?;
let table = "CREATE TABLE IF NOT EXISTS visits (page TEXT PRIMARY KEY, seen BIGINT NOT NULL)";
sql.transaction(vec![Statement::change(table, vec![])]).await?;
println!("{:?} visits", visit(&sql, "/").await?);
```

On Cloudflare, a Worker hands over the binding to its D1 database:

<!-- from: crates/lunarlight-store-d1/examples/d1_visits.rs -->

```rust
use lunarlight_store::{Sql as _, Statement, Value};
use lunarlight_store_d1::D1Sql;
use wasm_bindgen::prelude::*;

/// Counts one more visit to `page` in the database `binding` reaches,
/// and answers how many it has had.
#[wasm_bindgen]
pub async fn visit(binding: JsValue, page: String) -> Result<i64, JsError> {
    let sql = D1Sql::new(binding);
    let count = "INSERT INTO visits (page, seen) VALUES (?1, 1) \
                 ON CONFLICT (page) DO UPDATE SET seen = visits.seen + 1";
    let read = "SELECT seen FROM visits WHERE page = ?1";
    // Both run in one transaction, so the count read is the one written.
    let answers = sql
        .transaction(vec![
            Statement::change(count, vec![page.as_str().into()]),
            Statement::query(read, vec![page.into()]),
        ])
        .await
        .map_err(|refused| JsError::new(refused.reason()))?;
    let row = answers.last().and_then(|read| read.rows.first());
    match row.map(Vec::as_slice) {
        Some([Value::Integer(seen)]) => Ok(*seen),
        _ => Err(JsError::new("the count was not read")),
    }
}
```

On Spin, the key-value store is opened by its name:

<!-- from: crates/lunarlight-store-spin/src/lib.rs -->

```rust
let store = Spin::open("default")?;
let kv = SpinKv::new(store, SystemRandom);
```

Each backend passes its port's conformance suite from
[`testkit`](testing.md#testkit), and a test uses `FakeKv`, `FakeFiles` or
`ScriptedSql` in place of any of them.
