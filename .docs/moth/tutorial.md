# A first API, from `new` to a deployed endpoint

One command writes a project, and this page walks through it: a group
of routes behind a middleware, a body held to its type, notes kept in a
key-value store, a test with no server, a contract, and the program a
server runs.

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

`--host` names what serves the project: `tokio`, a native process, which
is the default; `workers`, Cloudflare Workers; `spin`; `lambda`, AWS
Lambda; or `fastly`, Fastly Compute. This page walks through the project
of a native process.

Each host's project holds the same application, `src/lib.rs`. Beside it,
`src/host.rs` holds what the host gives the application and how the host
serves it, with the files that host is run and deployed from.

It writes eight files:

- `Cargo.toml`: the manifest.
- `src/lib.rs`: the application, its routes, its handlers and its types.
- `src/host.rs`: the store a native process gives it, and how the
  process serves it.
- `src/main.rs`: the program a server runs.
- `tests/api.rs`: the application asked as a client asks it.
- `openapi.json`: the contract as it is released.
- `README.md` and `.gitignore`.

## The crates it takes

Moth's core, the host, the contract, the store's port, and the environment
its settings are read from. The project is written with the crates from git.
To stay on a release, name each by its version on crates.io instead, as
`cargo add` does, every Lunarlight crate at the same one.

<!-- from: crates/lunarlight-moth-tokio/tests/starter/field-notes/Cargo.toml.txt -->

```toml
[dependencies]
http = "1"
lunarlight-contract = { git = "https://github.com/nightworksio/lunarlight" }
lunarlight-moth = { git = "https://github.com/nightworksio/lunarlight" }
lunarlight-moth-contract = { git = "https://github.com/nightworksio/lunarlight" }
lunarlight-moth-tokio = { git = "https://github.com/nightworksio/lunarlight" }
lunarlight-secret = { git = "https://github.com/nightworksio/lunarlight" }
lunarlight-store = { git = "https://github.com/nightworksio/lunarlight" }
serde = { version = "1", features = ["derive"] }
tokio = { version = "1", features = ["macros", "rt"] }
```

## The context

A context holds what the handlers use, here the store. Every host gives
one, each of its own kind, so the application holds it by the port it
answers to. A handler asks for a part of the context by its type, and
`Holds` says where that part is:

<!-- from: crates/lunarlight-moth-tokio/tests/starter/field-notes/src/lib.rs -->

```rust
/// The store every handler asks, whichever one the host gave.
pub type Store = Arc<dyn DynKv + Send>;

/// What the handlers use: the store.
pub struct Context {
    notes: Store,
}

impl Holds<Store> for Context {
    fn part(&self) -> Store {
        Arc::clone(&self.notes)
    }
}
```

## Notes in a key-value store

A key is a list of parts. Each note is kept under `notes` and its
number, and its text is the value:

<!-- from: crates/lunarlight-moth-tokio/tests/starter/field-notes/src/lib.rs -->

```rust
/// The first part of the key each note is kept under; its number is the
/// second.
const NOTES: &str = "notes";

/// The key the number of the last note is kept under.
const COUNT: &str = "count";
```

The same struct is what a client reads, so it is `Serialize`:

<!-- from: crates/lunarlight-moth-tokio/tests/starter/field-notes/src/lib.rs -->

```rust
/// A note, as a client reads it.
#[derive(Serialize)]
pub struct Note {
    /// The number the store counted it as.
    pub id: u64,
    /// What it says.
    pub text: String,
}
```

## A handler over the store

`list` reads every key under a prefix, with its value. A store lists
them in an order of its own, so the handler puts them in theirs. An
error of the store is answered `500`, with nothing of it said:

<!-- from: crates/lunarlight-moth-tokio/tests/starter/field-notes/src/lib.rs -->

```rust
async fn list(Part(notes): Part<Store>) -> Result<Json<Notes>, StatusCode> {
    let pairs = notes.list(&[NOTES.to_owned()]).await.map_err(|_| FAILED)?;
    let read: Option<Vec<Note>> = pairs.into_iter().map(note).collect();
    let mut notes = read.ok_or(FAILED)?;
    notes.sort_by_key(|note| note.id);
    Ok(Json(Notes { notes }))
}
```

Nothing is written without a condition. A note's number is one past the
count, written only where the count is still the one that was read, so
of two notes added at once one is given it and the other asks again:

<!-- from: crates/lunarlight-moth-tokio/tests/starter/field-notes/src/lib.rs -->

```rust
    for _ in 0..TRIES {
        let read = notes.get(&count).await.map_err(|_| FAILED)?;
        let (last, expected) = match read {
            Some(stamped) => (counted(&stamped.value)?, Some(stamped.versionstamp)),
            None => (0, None),
        };
        let next = last.checked_add(1).ok_or(FAILED)?;
        let written = notes.set_if(&count, next.to_string().into_bytes(), expected);
        if written.await.map_err(|_| FAILED)?.is_some() {
            return Ok(next);
        }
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
    Part(notes): Part<Store>,
    Valid(new): Valid<NewNote>,
) -> Result<(StatusCode, Json<Note>), StatusCode> {
    let id = numbered(&notes).await?;
    let key = [NOTES.to_owned(), id.to_string()];
    let kept = notes.set_if(&key, new.text.as_bytes().to_vec(), None);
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

## What the host gives it

`src/host.rs` is the one file of the application that names its host. A
native process keeps the store in a table of its database, which is made
as the application starts:

<!-- from: crates/lunarlight-moth-tokio/tests/starter/field-notes/src/host.rs -->

```rust
    let config = Config::from_secrets(&EnvSecrets::from_env()).await?;
    let host = Host::open(config).await?;
    let notes = host.kv(STORE);
    let laid = notes.clone();
    let application = app(notes)?.starting("store", async move { laid.lay_out().await });
    host.serve(application).await?;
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

A test starts the application over a store in memory, and asks it as a
client does. No server runs, and no port is taken:

<!-- from: crates/lunarlight-moth-tokio/tests/starter/field-notes/tests/api.rs -->

```rust
/// The application, started over a store in memory.
async fn started() -> Result<TestHost<Context>, Box<dyn Error>> {
    Ok(TestHost::start(app(MemoryKv::new())?).await?)
}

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
    let built = app(MemoryKv::new())?;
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

`main` writes the contract where it is asked to, and otherwise serves
the application, as `src/host.rs` says, until the process is told to
stop:

<!-- from: crates/lunarlight-moth-tokio/tests/starter/field-notes/src/main.rs -->

```rust
    if std::env::args().nth(1).as_deref() == Some("contract") {
        let described = app(MemoryKv::new())?;
        let document = openapi(&described).unwrap_or_default();
        std::io::stdout().write_all(document.as_bytes())?;
        return Ok(());
    }
    host::served().await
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

`/health` answers `ok` once the store's table is made, so it is what the
proxy and the deploy ask before they send requests. On `SIGTERM` the
program takes no new connection, and the requests under way get a grace
to finish.

## Another host

`moth new field-notes --host workers`, `spin`, `lambda` or `fastly`
writes the same `src/lib.rs`, `tests/api.rs` and `openapi.json`. What
differs is `src/host.rs`, the store the host gives, and the files the
host builds and deploys from: `wrangler.toml` and the Worker's module,
`spin.toml`, a function's program, or `fastly.toml` and a Compute
program. Each project's `README.md` says how it is run and deployed.

## Where to go next

- [Routing and handlers](routing.md): extractors, answers and guards.
- [SQL](sql.md) and [From an ORM to SQL](from-an-orm.md): a database of
  tables, transactions, relations and pages, on the hosts that have one.
- [Contracts and clients](contracts.md): typed clients from the contract.
- [The hosts](hosts.md): what each of Workers, Spin, Fastly and Lambda
  gives an application.
- [Commands](commands.md): migrations and commands of your own from the
  command line.

## How this page is checked

The project lives in the tokio host's tests,
[`tests/starter/field-notes`](../../crates/lunarlight-moth-tokio/tests/starter/field-notes),
where cargo builds it and runs its tests against the host as it is. The
project of each other host lives in that host's tests, as
`tests/starter/field-notes`, and is built and run there the same way.

A test of `lunarlight-moth-cli` holds each file `new field-notes` writes,
for each host, to the file of that name there. `docs.py` holds each
block of this page to a run of lines of the file its marker names, and a
test of it holds every block here to a marker into the project.
