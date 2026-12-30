# field-notes

An API built on [Moth](https://github.com/nightworksio/lunarlight): notes
kept in a key-value store, added and listed as JSON, under a contract its
clients are held to.

## Run it

Cloudflare Workers serve it. The crate builds for
`wasm32-unknown-unknown`, and `wasm-bindgen` binds it to the JavaScript a
Worker runs; its version is the one `Cargo.lock` names:

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version <the version in Cargo.lock>
```

`wrangler.toml` builds it into `build/`, beside `worker.js`, the module
that hands each event to the application. Its store is kept in a table of
the D1 database bound as `NOTES`, which is made as the Worker starts:

```bash
npx wrangler dev
```

Each route under `/notes` asks for a version of the API:

```bash
curl -H 'x-api-version: 1' --json '{"text": "Buy milk"}' http://127.0.0.1:8787/notes
curl -H 'x-api-version: 1' http://127.0.0.1:8787/notes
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

Make the database, write the id it is given into `wrangler.toml`, and
deploy:

```bash
npx wrangler d1 create field-notes
npx wrangler deploy
curl https://field-notes.<your subdomain>.workers.dev/health
```

## Where things are

- `src/lib.rs`: the application, its routes, its handlers and its types,
  the same file on every host Moth runs on.
- `src/host.rs`: the store a Worker gives it, and the functions
  `worker.js` hands each event to.
- `worker.js`: the Worker's main module, as `lunarlight-moth-workers`
  writes it.
- `wrangler.toml`: the Worker, its build and its database.
- `tests/api.rs`: the application asked as a client asks it.
- `openapi.json`: the released contract.
