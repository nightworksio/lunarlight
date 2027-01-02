# field-notes

An API built on [Moth](https://github.com/nightworksio/lunarlight): notes
kept in a key-value store, added and listed as JSON, under a contract its
clients are held to.

## Run it

Spin serves it. The crate builds for `wasm32-wasip2` into a component, and
`spin.toml` gives it Spin's own key-value store, `default`, which its notes
are kept in:

```bash
rustup target add wasm32-wasip2
spin build --up
```

Each route under `/notes` asks for a version of the API:

```bash
curl -H 'x-api-version: 1' --json '{"text": "Buy milk"}' http://127.0.0.1:3000/notes
curl -H 'x-api-version: 1' http://127.0.0.1:3000/notes
```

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

Spin makes an instance of the component for each request, wherever Spin
runs it:

```bash
spin build
spin deploy
```

## Where things are

- `src/lib.rs`: the application, its routes, its handlers and its types,
  the same file on every host Moth runs on.
- `src/host.rs`: the store Spin gives it, and the component Spin runs.
- `spin.toml`: the application as Spin runs it, its build and its stores.
- `tests/api.rs`: the application asked as a client asks it.
- `openapi.json`: the released contract.
