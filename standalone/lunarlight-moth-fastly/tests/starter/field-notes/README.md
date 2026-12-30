# field-notes

An API built on [Moth](https://github.com/nightworksio/lunarlight): notes
kept in a key-value store, added and listed as JSON, under a contract its
clients are held to.

## Run it

Fastly Compute serves it. The program builds for `wasm32-wasip1`, and
Fastly runs it once for each request. Its store is the KV store `notes`,
which `fastly.toml` links to the service:

```bash
rustup target add wasm32-wasip1
fastly compute serve
```

Each route under `/notes` asks for a version of the API:

```bash
curl -H 'x-api-version: 1' --json '{"text": "Buy milk"}' http://127.0.0.1:7676/notes
curl -H 'x-api-version: 1' http://127.0.0.1:7676/notes
```

A Fastly KV store may answer a read with what was there before the last
write, and takes one write a second to a key. The count of the notes is
one key, so a service adds a note a second at most.

## Test it

Each test starts the application natively, over a store in memory, and
asks it as a client does, with no server:

```bash
cargo test
```

## The contract

`openapi.json` is the contract as it was released. A test holds the
application to it, so a change that would break a client fails.

## Deploy it

The first deploy makes the service and its KV store:

```bash
fastly compute publish
curl https://<the service's domain>/health
```

## Where things are

- `src/lib.rs`: the application, its routes, its handlers and its types,
  the same file on every host Moth runs on.
- `src/host.rs`: the store Fastly gives it, and how a run serves it.
- `src/main.rs`: the program Fastly runs.
- `fastly.toml`: the service, its build and its KV store.
- `tests/api.rs`: the application asked as a client asks it.
- `openapi.json`: the released contract.
