# TODO: what is said to a person, in every language

Work packages P9.207 and P9.218: every text a crate says to a person
kept in one place, with an id and typed arguments, so that it can be said in
another language. [The guide](../guides/messages.md) says how a crate keeps
its messages. [TODO.md](../../TODO.md) holds the order, the rules and every
other package.

A box is ticked once its batch passes.

- [ ] **P9.207 What the first crates leave out.** (agent:
      `lunarlight-extractor`, L) Each is a part of its own:
  - the docs of a code, as a message;
  - the id and the public arguments of an error, in a log's fields and a
    span's;
  - `said()` on the extension's exceptions, whose sentences are the
    crate's.

  Every reader takes the sentences of `problem::file` as messages, each
  refusal of `json` is a message, and the Python, Go, Swift and JVM packages
  of `secret` and `webhook` say what the crates' catalogs do.
- [ ] **P9.218 The crates that speak English alone.** (agent:
      `lunarlight-extractor`, XL) Some seventy crates explain an error in
      sentences written in Rust. They get a catalog in the order of who
      reads them:
  - whoever sends a request: `token`, `session`, `webauthn`, `oauth`,
    `schema`, `signature`, `activitypub`, `cloudevents`, `mcp`, `client`,
    `webpush` and `sigstore` have theirs, and so has `crypto`, whose words
    they end an error in;
  - whoever hands over a text or a file: `ident`, `csv`, `statement`,
    `ical`, `url`, `xml`, `yaml`, `toml`, `markdown`, `feed`, `tar` and
    `gzip` have theirs, and so have `crawl`, `hls`, `jsonld` and
    `exposition`, so every reader's `Refusal` is a message. So have
    `version`, `re2`, `promql`, `merge`, `sse`, `messageformat`, `cassette`,
    `facts` and `ci`, and `ip`, `units`, `textmark` and `cbor`, whose errors
    `problem` explains;
  - whoever runs the application: `settings`, `config`, `store`, `sql`,
    `files`, `queue`, `workflow`, `schedule`, `mailer` and `cache` have
    theirs, and so have `egress`, `glob` and `mail`, whose words some of
    them end an error in, and `tuf` and `typed`. So have `open`, `claim`,
    `daemon`, `daemon-std`, `aws-lambda`, `pace`, `socket`, `trace`,
    `webhook-sender`, `browser`, `chat`, `doctor`, `forge`, `moth-cli` and
    `ledger`, and `ask`, `aws`, `gateway`, `llm`, `native`, `oci`, `registry`,
    `translate`, `audit` and `contract`. Left are `files-forge`, `files-std`,
    `log`, `mcp-tokio`, `moth-azure`, `moth-fastly`, `moth-fetch-handler`,
    `moth-hyper`, `moth-lambda`, `moth-workers`, `prompt`, `store-forge` and
    `wrangler`;
  - whoever builds it stays in English: `codegen`, `arch`, `check`,
    `bundle`, `shots`, `testkit`, `shortcuts`, `parts`, `spa`, `moth-spa`,
    `moth-queue`, `redact`, `clock`, `lock`, `bytes` and
    `crypto-rustcrypto`, whose errors a builder alone reads.

## Translating with a tool

A translation tool reads and writes Lunarlight's catalogs in place, by a
format of its own for them, and the settings it reads live here.

- [ ] **P9.219 Every Dutch message reviewed.** (S) Each `messages/nl.toml`
      says `state = "reviewed"`, and its head no longer says no reader
      approved it (owner, 2026-12-31). In the line before 0.1.0.
- [ ] **P9.220 The shape of a catalog is public.** (S) The TOML keys and
      the hash of the English are documented as a shape that changes only
      as a breaking change.
- [ ] **P9.221 The tool's settings, in Lunarlight.** (S) Its settings
      file, `glossary.toml` and a scheduled workflow running its check, once
      it reads the format. The workflow is never a required check, since
      the tool is built on Lunarlight.
- [ ] **P9.222 The generator lists a crate's languages.** (M) Each crate's
      `MESSAGES` is written from the files present, not by hand. Before a
      second language.
- [ ] **P9.223 A language behind a feature.** (M) Each language a crate
      speaks beyond English is a feature of its own. Before a second
      language.
- [ ] **P9.224 The tool translates into one pull request.** (S) The
      scheduled workflow runs it once an engine is chosen, after 0.1.0.
