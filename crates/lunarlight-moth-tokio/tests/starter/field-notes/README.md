# field-notes

An API built on [Moth](https://github.com/nightworksio/lunarlight): notes
kept in a database, added and listed as JSON, under a contract its clients
are held to.

## Run it

The program reads where its database is from `DATABASE_URL`. SQLite keeps
it in a file, which it makes:

```bash
DATABASE_URL=sqlite:field-notes.db cargo run
```

It listens on `127.0.0.1:8080`, at `LISTEN` where that is set, or on every
address at `PORT`. Its migrations run as it starts.

Each route under `/notes` asks for a version of the API:

```bash
curl -H 'x-api-version: 1' --json '{"text": "Buy milk"}' http://127.0.0.1:8080/notes
curl -H 'x-api-version: 1' http://127.0.0.1:8080/notes
```

## Test it

Each test starts the application over a database in memory, and asks it
as a client does, with no server:

```bash
cargo test
```

## The contract

`openapi.json` is the contract as it was released. A test holds the
application to it, so a change that would break a client fails. The
program writes the contract of the application as it is:

```bash
cargo run -- contract > openapi.json
```

## Deploy it

The program is one file, which runs behind a proxy that ends TLS:

```bash
cargo build --release
DATABASE_URL=sqlite:/var/lib/field-notes/field-notes.db PORT=8080 target/release/field-notes
curl http://127.0.0.1:8080/health
```

## Where things are

- `src/lib.rs`: the application, its routes, its handlers and its types.
- `src/main.rs`: the program a host runs.
- `migrations/`: the database's layout, a file for each change.
- `tests/api.rs`: the application asked as a client asks it.
- `openapi.json`: the released contract.
