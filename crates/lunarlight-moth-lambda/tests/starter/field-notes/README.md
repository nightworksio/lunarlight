# field-notes

An API built on [Moth](https://github.com/nightworksio/lunarlight): notes
kept in a key-value store, added and listed as JSON, under a contract its
clients are held to.

## Run it

AWS Lambda serves it, as a function on an OS-only runtime such as
`provided.al2023`, reached through a function URL or an API Gateway HTTP
API. Its store is the `DynamoDB` table `field-notes`, in the function's
region, which the function's role may read and write:

```bash
aws dynamodb create-table --table-name field-notes --billing-mode PAY_PER_REQUEST \
  --attribute-definitions AttributeName=pk,AttributeType=S AttributeName=sk,AttributeType=S \
  --key-schema AttributeName=pk,KeyType=HASH AttributeName=sk,KeyType=RANGE
```

The program is the function's `bootstrap`, built for the machine Lambda
runs it on, as [cargo-lambda](https://www.cargo-lambda.info) builds one:

```bash
cargo lambda build --release --arm64
cargo lambda deploy field-notes
```

Each route under `/notes` asks for a version of the API:

```bash
curl -H 'x-api-version: 1' --json '{"text": "Buy milk"}' https://<the function URL>/notes
curl -H 'x-api-version: 1' https://<the function URL>/notes
```

## Test it

Each test starts the application over a store in memory, and asks it as
a client does, with no server:

```bash
cargo test
```

## The contract

`openapi.json` is the contract as it was released. A test holds the
application to it, so a change that would break a client fails.

## Where things are

- `src/lib.rs`: the application, its routes, its handlers and its types,
  the same file on every host Moth runs on.
- `src/host.rs`: the store Lambda gives it, and how the function serves
  it.
- `src/main.rs`: the program Lambda runs.
- `tests/api.rs`: the application asked as a client asks it.
- `openapi.json`: the released contract.
