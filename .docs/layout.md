---
section: contribute
---

# The repository's layout

Part of [SPEC.md](../SPEC.md), as its section 3: where each crate,
binding, package, vector and tool lives.

```
lunarlight/
  Cargo.toml              workspace, resolver 3, edition 2024, MSRV 1.98
  rust-toolchain.toml     the pinned toolchain (1.99.1) and both wasm32 targets
  crates/
    lunarlight/           every component behind a feature of its name (ADR-0011)
    lunarlight-secret/ -withheld/ -clock/ -rand/ -http/ -problem/ -redact/ -webhook/
    lunarlight-statement/ -egress/ -egress-reqwest/ -egress-fetch/
    lunarlight-egress-wasi/ -testkit/ -cassette/ -doctor/ -locale/
    lunarlight-messageformat/ -facts/ -markdown/ -pace/ -store/
    lunarlight-store-js/ -store-postgres-dialect/ -store-sqlite-dialect/
    lunarlight-store-<backend>/ -xml/ -lines/ -json/ -crypto/
    lunarlight-crypto-rustcrypto/ -crypto-native/ -crypto-webcrypto/ -aws/ -aws-lambda/ -feed/ -signature/
    lunarlight-port/ -yaml/ -toml/ -glob/ -sse/ -version/ -oauth/
    lunarlight-codeowners/ -hls/ -ci/ -oci/ -sigstore/ -files/ -files-std/ -files-s3/
    lunarlight-files-r2/ -files-forge/ -claim/ -claim-std/ -daemon/ -daemon-std/ -shown/
    lunarlight-backoff/ -mail/ -gateway/ -forge/ -activitypub/ -codegen/
    lunarlight-schedule/ -config/ -named/ -number/ -ip/ -csv/ -units/ -cbor/
    lunarlight-bytes/ -ident/ -calendar/ -gitconfig/ -crawl/ -jsonld/ -mcp/ -mcp-tokio/ -browser/
    lunarlight-slack/ -socket/ -schema/ -llm/ -llm-workers/ -llm-spin/ -token/ -webpush/ -ical/ -idna/ -encoding/
    lunarlight-unicode/ -lock/ -said/ -textmark/ -cloudevents/ -cache/ -re2/ -exposition/
    lunarlight-webauthn/ -session/ -registry/ -native/ -open/ -prompt/ -stop-tokio/ -apart/ -egress-tokio/
    lunarlight-egress-workers/ -chat/ -url/ -trace/ -trace-grpc/ -tar/ -gzip/ -translate/ -merge/
    lunarlight-directive/ -prose/ -queue/ -sql/ -workflow/ -mailer/ -signin/ -signin-mailer/
    lunarlight-settings/ -webhook-sender/ -spa/ -client/ -shortcuts/ -parts/ -dom/ -leptos/
    lunarlight-promql/ -tuf/ -openid/ -typed/ -contract/ -log/ -wrangler/ -audit/ -ledger/
    lunarlight-catalog/ -forges/ -vendors/ -places/
    lunarlight-check/     `check`, the quality baseline a project's CI runs
    lunarlight-shots/     `shots`, a local browser shooting pages' marked elements
    lunarlight-bundle/    `bundle`, a crate for the browser made into served files
    lunarlight-ask/       `ask`, what a script asks of registries and forges, as JSON
    lunarlight-moth/      Moth's core (2.4), features, shared host crates, hosts, derives:
    lunarlight-moth-sql/ -moth-queue/ -moth-workflow/ -moth-webhook/ -moth-auth/
    lunarlight-moth-otel/ -moth-contract/ -moth-files/ -moth-mcp/ -moth-spa/ -moth-cli/
    lunarlight-moth-locale/ -moth-testkit/
    lunarlight-moth-wasi-http/ -moth-fetch-handler/ -moth-hyper/
    lunarlight-moth-tokio/ -moth-fetch/ -moth-workers/ -moth-wasi/ -moth-spin/ -moth-lambda/
    lunarlight-moth-azure/
    lunarlight-moth-derive/
    lunarlight-arch/      architecture tests (2.1, manifests, vectors, versions,
                          READMEs), the table that places every crate, and a
                          binary that prints the core crates, the engines,
                          the crates with a `js` feature, Moth's hosts, the
                          workspaces under standalone/, what a change
                          reaches, a crate's README and a component's
                          vector schema
  bindings/
    php/                  ext-lunarlight (ext-php-rs), a workspace of its own
    bridge/               the engines as JSON and bytes, which wasm reads through
    c/                    the engines as a C ABI, and its header lunarlight.h
    python/               lunarlight-native (PyO3), a workspace of its own
    wasm/                 wasm-bindgen crate
    wit/                  the engines as a component, and its WIT world
  standalone/
    lunarlight-egress-fastly/     a workspace of its own (ADR-0006)
    lunarlight-moth-fastly/       Moth on Fastly Compute, a workspace of its own
    lunarlight-store-fastly-kv/   a workspace of its own (ADR-0006)
  packages/
    php/lunarlight/       nightworksio/lunarlight: the extension's stubs
    ts/<component>/       npm packages (pnpm workspace)
    python/<component>/   PyPI packages (uv workspace)
    go/                   github.com/nightworksio/lunarlight-go: a package
                          per component over the C ABI's wasm32 module
    jvm/<component>/      Maven packages (one Gradle build) over the same
                          module as JVM bytecode
  packages/swift/<component>/  the Swift package, a module per component over
                          the C ABI
  vectors/<component>/    shared JSON test vectors
  vectors/README.md run.sh  the vector format, each component's kinds, and a
                          runner's contract; the runner behind `just vectors`
  schemas/                cassette, doctor-report, problem-index, site,
                          vector and vector-result JSON Schemas, and
                          `schemas/vectors/<component>.schema.json`
  .docs/                  ADRs (adr/), each layer's components (spec/), the
                          parts of TODO.md (todo/), component guides
  .github/                workflows (check-release, check-wrappers, ci,
                          codeql, fuzz, kit, kit-php, kit-rust, kit-ts,
                          locale-sizes, php, pins, python, red, release, scorecard,
                          security, sonar, swift, trend, whole), the
                          scripts they share with the justfile, the
                          tools' pins (tools.json), and what site.json is
                          written from beside the sources (site/)
  examples/ci/            the projects the kit is held to, and their twins
  .config/nextest.toml    the suite's profiles
  fuzz/                   own workspace (nightly): redact, statement, webhook,
                          egress (outward, tunnel), markdown, json, yaml,
                          feed, hls, crypto, signature, messageformat,
                          locale, glob, http, sse, version, oauth,
                          codeowners, oci, mail, gateway, activitypub, forge,
                          schedule, config, llm, token, ip, ci, lines, csv,
                          units, registry, socket, aws, xml, crawl, jsonld,
                          schema, backoff, cbor, chat, gitconfig, ical, ident,
                          webauthn, webpush, tar, gzip, translate, mcp,
                          browser, merge, directive, toml, prose, catalog,
                          codegen, calendar, re2,
                          sigstore, exposition, promql, tuf, openid
  deny.toml clippy.toml rustfmt.toml cliff.toml typos.toml lychee.toml justfile
  LICENSE-APACHE LICENSE-MIT NOTICE.md ETHICS.md SECURITY.md CONTRIBUTING.md CODE_OF_CONDUCT.md
```
