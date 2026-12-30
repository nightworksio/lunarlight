# A first API, from `new` to a deployed endpoint

One command writes a project, and this page walks through it: a group
of routes behind a middleware, a body held to its type, a table with its
migration, a test with no server, a contract, and the program a server
runs.

Every block of this page is taken from the project `moth new field-notes`
writes, which the tokio host's tests build and run, so what is shown is
what is written. [How this page is checked](#how-this-page-is-checked)
says how.

## Start a project

The starter is the program `moth`, an example of
[`lunarlight-moth-cli`](../../crates/lunarlight-moth-cli/README.md).
Install it, and name a project:

<!-- from: crates/lunarlight-moth-cli/examples/moth.rs -->

```bash
cargo install --git https://github.com/nightworksio/lunarlight lunarlight-moth-cli --example moth
moth new field-notes
```

The name is the directory's and the crate's at once: `a` to `z` first,
then `a` to `z`, `0` to `9`, `-` and `_`. A directory of that name
that holds something is left as it is.

`--host` names what serves the project. `tokio`, a native process, is
the default and the one host a project is written for; the application
it writes names no host but in `main` and in what opens its database.

It writes eight files:

- `Cargo.toml`: the manifest.
- `src/lib.rs`: the application, its routes, its handlers and its types.
- `src/main.rs`: the program a server runs.
- `migrations/0001_notes.sql`: the table.
- `tests/api.rs`: the application asked as a client asks it.
- `openapi.json`: the contract as it is released.
- `README.md` and `.gitignore`.

## The crates it takes

Nothing is published before 0.1, so the manifest takes the crates from
git: Moth's core, the host, hand-written SQL, the contract, the leases its
migrations run under, and the environment its settings are read from.

<!-- from: crates/lunarlight-moth-tokio/tests/starter/field-notes/Cargo.toml.txt -->

```toml
[dependencies]
http = "1"
lunarlight-clock = { git = "https://github.com/nightworksio/lunarlight" }
lunarlight-contract = { git = "https://github.com/nightworksio/lunarlight" }
lunarlight-moth = { git = "https://github.com/nightworksio/lunarlight" }
lunarlight-moth-contract = { git = "https://github.com/nightworksio/lunarlight" }
lunarlight-moth-sql = { git = "https://github.com/nightworksio/lunarlight" }
lunarlight-moth-tokio = { git = "https://github.com/nightworksio/lunarlight" }
lunarlight-secret = { git = "https://github.com/nightworksio/lunarlight" }
lunarlight-sql = { git = "https://github.com/nightworksio/lunarlight" }
lunarlight-store = { git = "https://github.com/nightworksio/lunarlight", features = ["lease"] }
serde = { version = "1", features = ["derive"] }
tokio = { version = "1", features = ["macros", "rt"] }
```

## The context

A context holds what the handlers use, here the database. A handler asks
for a part of it by its type, and `Holds` says where that part is:

<!-- from: crates/lunarlight-moth-tokio/tests/starter/field-notes/src/lib.rs -->

```rust
/// The database every handler asks, over the one the host opened.
pub type Db = Database<Store>;

/// What the handlers use: the database.
pub struct Context {
    database: Db,
}

impl Holds<Db> for Context {
    fn part(&self) -> Db {
        self.database.clone()
    }
}
```

## A table, its migration and its row

A migration is a file of SQL, named for its version. This one is written
for SQLite, which numbers a row through `INTEGER PRIMARY KEY`. Postgres
numbers one through an identity column, so a project on Postgres writes
`id` so.

<!-- from: crates/lunarlight-moth-tokio/tests/starter/field-notes/migrations/0001_notes.sql -->

```sql
CREATE TABLE notes (id INTEGER PRIMARY KEY, text TEXT NOT NULL);
```

A row is a struct, read from a statement's columns by their names. The
same struct is what a client reads, so it is `Serialize` too:

<!-- from: crates/lunarlight-moth-tokio/tests/starter/field-notes/src/lib.rs -->

```rust
/// A note, as its row holds it and as a client reads it.
#[derive(Serialize)]
pub struct Note {
    /// The number the database gave it.
    pub id: i64,
    /// What it says.
    pub text: String,
}

impl Named for Note {
    fn named(columns: &mut Columns<'_>) -> Result<Self, SqlError> {
        Ok(Self {
            id: columns.get("id")?,
            text: columns.get("text")?,
        })
    }
}
```

The statements are written by hand, each a constant with its parameters
numbered:

<!-- from: crates/lunarlight-moth-tokio/tests/starter/field-notes/src/lib.rs -->

```rust
/// Every note, the oldest first.
const LIST: &str = "SELECT id, text FROM notes ORDER BY id";

/// Keeps a note, and answers the row it is kept as.
const ADD: &str = "INSERT INTO notes (text) VALUES ($1) RETURNING id, text";
```

## A handler over SQL

`rows_named` runs a statement and reads each row into the struct. An
error of the database is answered `500`, with nothing of it said:

<!-- from: crates/lunarlight-moth-tokio/tests/starter/field-notes/src/lib.rs -->

```rust
/// Every note, read from the database into a [`Note`] each.
async fn list(Part(database): Part<Db>) -> Result<Json<Notes>, StatusCode> {
    let notes = database
        .rows_named(LIST, ())
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(Notes { notes }))
}
```

## A body held to its type

What a client sends is a type with a JSON Schema. The schema is what the
body is held to, and what the contract shows:

<!-- from: crates/lunarlight-moth-tokio/tests/starter/field-notes/src/lib.rs -->

```rust
/// What a client sends to add a note.
#[derive(Deserialize)]
pub struct NewNote {
    /// What the note says, which is not empty.
    pub text: String,
}

impl Typed for NewNote {
    const NAME: &str = "NewNote";
    const SCHEMA: &str = r#"{"type": "object", "properties": {"text": {"type": "string", "minLength": 1}}, "required": ["text"]}"#;
}
```

A handler that takes `Valid<NewNote>` runs only for a body that holds to
it. Any other is answered `422`, as a problem that names each place the
body is off:

<!-- from: crates/lunarlight-moth-tokio/tests/starter/field-notes/src/lib.rs -->

```rust
async fn add(
    Part(database): Part<Db>,
    Valid(new): Valid<NewNote>,
) -> Result<(StatusCode, Json<Note>), StatusCode> {
    let note = database
        .one_named(ADD, (new.text,))
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok((StatusCode::CREATED, Json(note)))
}
```

## A group of routes and its middleware

A middleware is a function over the request's head. This one lets a
request past only where it names a version of the API:

<!-- from: crates/lunarlight-moth-tokio/tests/starter/field-notes/src/lib.rs -->

```rust
fn versioned(request: &mut Parts) -> Result<(), Answered> {
    if request.headers.contains_key("x-api-version") {
        Ok(())
    } else {
        Err(StatusCode::BAD_REQUEST.answer())
    }
}
```

A group puts it before every route under `/notes`, and `/health` stays
outside it. Each route a client calls is then described, which is what
makes the contract:

<!-- from: crates/lunarlight-moth-tokio/tests/starter/field-notes/src/lib.rs -->

```rust
        .get("/health", health)?
        .group(group, |notes| notes.get("", list)?.post("", add))?
        .describe(Operation::get("list notes", "/notes").answers::<Notes>(200))?
        .describe(
            Operation::post("add note", "/notes")
                .body::<NewNote>()
                .checked()
                .answers::<Note>(201),
        )?;
```

## Migrations as it starts

The application runs its migrations as it starts, under a lease, so two
copies that start at once run each migration once:

<!-- from: crates/lunarlight-moth-tokio/tests/starter/field-notes/src/lib.rs -->

```rust
    let migrations = Migrations::from_files(
        NAME,
        [(
            "0001_notes.sql",
            include_str!("../migrations/0001_notes.sql"),
        )],
    )?;
    let kv = SqlKv::new(store.clone(), "leases");
    let leases = Leases::new(
        kv.clone(),
        SystemClock,
        vec!["migrations".to_owned()],
        LEASE,
    )?;
    let migrator = Migrator::new(store.clone(), leases, TokioTimer, HOLDER);
```

## Run it

The program reads where its database is from `DATABASE_URL`. SQLite
keeps it in a file, which it makes:

<!-- from: crates/lunarlight-moth-tokio/tests/starter/field-notes/README.md -->

```bash
DATABASE_URL=sqlite:field-notes.db cargo run
```

It listens on `127.0.0.1:8080`. Add a note, and list them:

<!-- from: crates/lunarlight-moth-tokio/tests/starter/field-notes/README.md -->

```bash
curl -H 'x-api-version: 1' --json '{"text": "Buy milk"}' http://127.0.0.1:8080/notes
curl -H 'x-api-version: 1' http://127.0.0.1:8080/notes
```

## Test it

A test starts the application over a database in memory, and asks it as
a client does. No server runs, and no port is taken:

<!-- from: crates/lunarlight-moth-tokio/tests/starter/field-notes/tests/api.rs -->

```rust
#[tokio::test]
async fn a_note_is_added_and_listed() -> Result<(), Box<dyn Error>> {
    let host = started().await?;
    let added = host
        .post("/notes")
        .header("x-api-version", "1")
        .json(&json!({"text": "Buy milk"}))
        .send()
        .await?;
    added.status(201)?.json_at("/text", &json!("Buy milk"))?;
```

A body that is off its type is refused by its place:

<!-- from: crates/lunarlight-moth-tokio/tests/starter/field-notes/tests/api.rs -->

```rust
    let refused = host
        .post("/notes")
        .header("x-api-version", "1")
        .json(&json!({"text": ""}))
        .send()
        .await?;
    refused.errors(&[("/text", "minLength")])?;
```

<!-- from: crates/lunarlight-moth-tokio/tests/starter/field-notes/README.md -->

```bash
cargo test
```

## The contract

`openapi.json` is the contract as it was released. A test reads it and
holds the application to it, so a change that would break a client
fails before it ships:

<!-- from: crates/lunarlight-moth-tokio/tests/starter/field-notes/tests/api.rs -->

```rust
    let released = Contract::read(include_str!("../openapi.json"))?;
    let built = app(Store::open(&Backend::Memory).await?)?;
    let contract = built
        .contract()
        .ok_or("the application describes its routes")?;
    diff(&released, contract).holds()?;
```

A change that breaks nobody, such as a new route, passes. Release it by
writing the contract again, from the application as it is:

<!-- from: crates/lunarlight-moth-tokio/tests/starter/field-notes/README.md -->

```bash
cargo run -- contract > openapi.json
```

## Deploy it

`main` reads the configuration from the environment, opens the host, and
serves the application until the process is told to stop:

<!-- from: crates/lunarlight-moth-tokio/tests/starter/field-notes/src/main.rs -->

```rust
    let config = Config::from_secrets(&EnvSecrets::from_env()).await?;
    let host = Host::open(config).await?;
    let served = app(host.store())?;
    host.serve(served).await?;
```

The program is one file. Build it, copy it to the server, and run it
with a database and a port. `PORT` listens on every address, which is
what a proxy that ends TLS routes to:

<!-- from: crates/lunarlight-moth-tokio/tests/starter/field-notes/README.md -->

```bash
cargo build --release
DATABASE_URL=sqlite:/var/lib/field-notes/field-notes.db PORT=8080 target/release/field-notes
curl http://127.0.0.1:8080/health
```

`/health` answers `ok` once the migrations ran, so it is what the proxy
and the deploy ask before they send requests. On `SIGTERM` the program
takes no new connection, and the requests under way get a grace to
finish.

## Where to go next

- [Routing and handlers](routing.md): extractors, answers and guards.
- [SQL](sql.md) and [From an ORM to SQL](from-an-orm.md): transactions,
  relations and pages.
- [Contracts and clients](contracts.md): typed clients from the contract.
- [The hosts](hosts.md): the same application on Workers, Spin, Fastly
  and Lambda.
- [Commands](commands.md): migrations and commands of your own from the
  command line.

## How this page is checked

The project lives in the tokio host's tests,
[`tests/starter/field-notes`](../../crates/lunarlight-moth-tokio/tests/starter/field-notes),
where cargo builds it and runs its tests against the host as it is.

A test of `lunarlight-moth-cli` holds each file `new field-notes` writes
to the file of that name there. `docs.py` holds each block of this page
to a run of lines of the file its marker names, and a test of it holds
every block here to a marker into the project.
