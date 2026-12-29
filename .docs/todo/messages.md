# TODO: what is said to a person, in every language

Work packages P9.200 to P9.207 and P9.218: every text a crate says to a person
kept in one place, with an id and typed arguments, so that it can be said in
another language. [The guide](../guides/messages.md) says how a crate keeps
its messages. [TODO.md](../../TODO.md) holds the order, the rules and every
other package.

A box is ticked once its batch passes.

- [x] **P9.200 `said`: a message is an id and its arguments.** (agent:
      `lunarlight-extractor`, M) A closed set of arguments, each public or
      private, one message within another, the JSON that leaves, and the
      English beside it. No type that holds a credential is an argument.
      The Rust crate, its vectors and the TypeScript twin carry it.
- [x] **P9.201 `catalog`: a crate's messages in a file for each
      language.** (agent: `lunarlight-extractor`, L) Read within bounds,
      and checked: `MessageFormat` 2, arguments, plurals, ids that are
      retired, and what is stale, missing or a draft.
- [x] **P9.202 `catalog`: the code that says the messages in English.**
      (agent: `lunarlight-extractor`, M) A Rust module and a TypeScript one,
      which an architecture test holds to the catalog.
- [x] **P9.203 `check`: the `messages` tier.** (agent:
      `lunarlight-architect`, S) A project's catalogs and the code beside
      them, held by its CI.
- [x] **P9.204 The first crates.** (agent: `lunarlight-extractor`, L)
      `locale`, `problem`, `secret`, `webhook` and `moth-auth`'s access
      tokens, with a problem's document holding what its sentences say.
- [x] **P9.205 The first crates in Dutch.** (agent:
      `lunarlight-extractor`, S) Written by a machine. Every message is a
      draft until somebody who reads Dutch approves it.
- [x] **P9.206 What a language costs a wasm module.** (agent:
      `lunarlight-architect`, S) `locale-sizes` measures one module for a
      growing list of languages, and what `said` adds to a module that takes
      `secret` alone. One that writes numbers and lists is 130 kB gzipped for
      English and 142 kB for every language. One that writes a calendar's dates
      too is 174 kB and 374 kB, which is 2 to 3 kB for each language. So a
      module carries numbers and lists in every language and the dates of those
      an application names, held to a budget, and `dates_in!` fails a build
      that asks for another. With the dates of English and Dutch it is 189 kB,
      and with those of six languages 198 kB.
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
    `webhook-sender` and `browser`. Left are `ask`, `aws`, `chat`, `doctor`,
    `files-forge`, `files-std`, `forge`, `gateway`, `llm`, `mcp-tokio`,
    `moth-cli`, `moth-lambda`, `moth-workers`, `native`, `oci`, `registry`
    and `translate`;
  - whoever builds it stays in English: `codegen`, `arch`, `check`,
    `bundle`, `shots`, `testkit`, `shortcuts`, `parts`, `spa`, `moth-spa`,
    `moth-queue`, `redact`, `clock`, `lock`, `bytes` and
    `crypto-rustcrypto`, whose errors a builder alone reads.

  Left too is the Dutch, which is a draft in every crate until somebody who
  reads it approves it.
