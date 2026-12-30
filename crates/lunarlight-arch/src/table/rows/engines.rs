//! The rows of the engines, and of the adapters that stand among them.

use crate::layout::{Bans, Role, Row};
use crate::table::{Component, Layer, adapter, at, core};

/// Every engine, and each adapter of one.
pub(super) const ENGINES: &[Component] = &[
    // What Slack's Web API means by the error codes it answers with, which
    // `gateway` and `chat` both read from a rank above it. It names
    // nothing.
    core("lunarlight-slack", Layer::Engines),
    core("lunarlight-redact", Layer::Engines),
    // An `OpenID` Connect ID token, or a bearer token, held to the rules a
    // caller states: its key set and its signature `crypto`'s, its times
    // `clock`'s and its claims' patterns `glob`'s. It names nothing of its
    // layer.
    core("lunarlight-openid", Layer::Engines),
    // The vendors' webhook schemes. Its `id-token` feature checks the
    // token Microsoft's Bot Framework sends under the rules of `openid`, so
    // it stands a rank above it.
    at(1, core("lunarlight-webhook", Layer::Engines)),
    core("lunarlight-statement", Layer::Engines),
    core("lunarlight-messageformat", Layer::Engines),
    // A crate's messages, each one of `messageformat`'s, in a file for each
    // language: read, checked, and written as code over `said`.
    at(1, core("lunarlight-catalog", Layer::Engines)),
    core("lunarlight-facts", Layer::Engines),
    core("lunarlight-markdown", Layer::Engines),
    // Whether a text is prose or a token: a URL as `url` reads one, in the
    // layer below, and a name's words as `named` finds them and a letter as
    // `unicode` says it, both in the base layer.
    core("lunarlight-prose", Layer::Engines),
    // AWS's signatures and endpoints, over `http`'s request.
    core("lunarlight-aws", Layer::Engines),
    // A function run under Lambda's runtime API over any `Http`, each HTTP
    // request read as `aws`'s payload. It reaches nothing the workspace
    // bans, so the bans hold it as they hold a core crate. It stands a
    // rank above `aws`, which it adapts.
    Component {
        rank: 1,
        bans: Bans::Workspace,
        outside: Some(&["jiff"]),
        ..adapter("lunarlight-aws-lambda", Layer::Engines, "lunarlight-aws")
    },
    core("lunarlight-feed", Layer::Engines),
    // Signatures that travel with a message, over `http`'s structured
    // fields and `json`'s canonical form.
    core("lunarlight-signature", Layer::Engines),
    // OAuth 2.0 token requests and their answers, over `http`'s request
    // and response and `crypto`'s signer.
    core("lunarlight-oauth", Layer::Engines),
    // A CODEOWNERS file as each forge reads it, over `glob` and `re2`.
    core("lunarlight-codeowners", Layer::Engines),
    // HLS playlists read, their addresses resolved and rewritten, over
    // `lines` and `secret`.
    core("lunarlight-hls", Layer::Engines),
    // Which CI a job runs in, and what it writes to the CI's log, with
    // the repository of a Jenkins job read from its remote by `gitconfig`.
    core("lunarlight-ci", Layer::Engines),
    // The OCI Distribution API as requests and answers, over `http`'s
    // request and challenges, with a tag read by `version`.
    core("lunarlight-oci", Layer::Engines),
    // Sigstore's bundles and cosign's signatures verified, over `crypto`'s
    // certificates, with an identity held to by `glob` and JSON read by
    // `json`.
    core("lunarlight-sigstore", Layer::Engines),
    // Mail as values: messages written as RFC 5322 writes them, and an
    // SMTP dialogue that sends and reads bytes it is handed. A refusal of
    // Amazon SES's is named as `aws`'s protocol names one, so it stands a
    // rank above `aws`.
    at(1, core("lunarlight-mail", Layer::Engines)),
    // Discord's Gateway and Slack's Socket Mode as sessions that do no I/O,
    // over `http`'s request and response and `json`'s reader, with
    // Slack's error codes read as `slack`, a rank below it, reads them.
    at(1, core("lunarlight-gateway", Layer::Engines)),
    // GitHub's, GitLab's and Forgejo's REST APIs as requests and answers,
    // over `http`'s request, response and links.
    core("lunarlight-forge", Layer::Engines),
    // Files other programs own, edited a value at a time: `.env` and INI
    // files, regions and a marker of whose a file is, and a value at a
    // dotted path in YAML through `yaml`'s edits, in TOML through `toml`'s,
    // in JSON through `json`'s and in XML at the places `xml` reads.
    core("lunarlight-config", Layer::Engines),
    // Requests to language models that answer within a JSON schema, and
    // their answers read, over `http`'s request and response, `json`'s
    // bounded reader and `secret`'s keys. A refusal of Bedrock's is named
    // as `aws`'s protocol names one, so it stands a rank above `aws`.
    at(1, core("lunarlight-llm", Layer::Engines)),
    // `llm`'s port over the models Workers AI runs, through a Worker's
    // binding. An adapter stands a rank above what it adapts.
    at(
        2,
        adapter("lunarlight-llm-workers", Layer::Engines, "lunarlight-llm"),
    ),
    // `llm`'s port over the models Spin runs, through its `llm` interface.
    at(
        2,
        adapter("lunarlight-llm-spin", Layer::Engines, "lunarlight-llm"),
    ),
    // Short signed tokens for a purpose, with an expiry, signed and checked
    // through `crypto`'s ports, with a nonce from `rand`, a time from
    // `clock`, and the token held as `secret`'s secret.
    core("lunarlight-token", Layer::Engines),
    // A Web Push message as the whole request a push service takes, and
    // its answer read, over `http`'s request and response and `crypto`'s
    // VAPID token and push sealer.
    core("lunarlight-webpush", Layer::Engines),
    // iCalendar files read within bounds and written, their events placed
    // by `jiff`'s days, wall clocks and moments, and their recurrences
    // expanded over `schedule`'s zones.
    core("lunarlight-ical", Layer::Engines),
    // Passkeys on the server: a registration and an authentication checked,
    // the attestation object and the authenticator data read with `cbor`,
    // the key read and its signatures checked through `crypto`, and the
    // challenge drawn through `rand`.
    core("lunarlight-webauthn", Layer::Engines),
    // A cookie session's core, with no store and no cookie: its id drawn
    // through `rand` and kept under `crypto`'s SHA-256, its limits counted
    // by `clock`'s seconds, and the check that a request came from the
    // application's own pages, its origins read as `http` reads one.
    core("lunarlight-session", Layer::Engines),
    // Package registries as requests and answers, over `http`'s request
    // and response, `json`'s strict reader, `xml`'s HTML and `version`'s
    // schemes.
    core("lunarlight-registry", Layer::Engines),
    // A site's robots.txt read as RFC 9309 reads it, within a bound of
    // work, and its sitemaps read through `xml` and written.
    core("lunarlight-crawl", Layer::Engines),
    // The JSON-LD in a web page, found through `xml`'s HTML reader as a
    // browser finds it, each block read by `json`'s reader and each
    // duration's parts by `units`' decimal lengths of time.
    core("lunarlight-jsonld", Layer::Engines),
    // A machine translation service's request written and its answer read,
    // over `http`'s request and response, each language named by `locale`'s
    // tags and each answer read by `json`'s bounded reader.
    core("lunarlight-translate", Layer::Engines),
    // A Model Context Protocol server as a state machine: each message read
    // and each reply written through `json`'s JSON-RPC, a tool's arguments
    // held to its schema by `schema`, a request over HTTP judged by `http`'s
    // headers and each event of a stream written by `sse`.
    core("lunarlight-mcp", Layer::Engines),
    // A browser driven over the DevTools Protocol or WebDriver BiDi as
    // state machines, and screenshots of a page's marked elements: each
    // frame read by `json`'s reader, each capture by `encoding`'s base64,
    // each address as `url` reads one, and a run carried over `socket`'s
    // WebSocket by `clock`'s time.
    core("lunarlight-browser", Layer::Engines),
    // A built single-page app served from memory: its page read by `xml`'s
    // HTML reader, its policy, its ranges and its conditions `http`'s, and
    // its tags `crypto`'s SHA-256.
    core("lunarlight-spa", Layer::Engines),
    // What an application's page asks its own API: its questions over
    // `http`'s port and its problems read back.
    core("lunarlight-client", Layer::Engines),
    // An application's keyboard shortcuts: a modifier found by its name
    // through `named`, in the base layer, and nothing else.
    core("lunarlight-shortcuts", Layer::Engines),
    // The behaviour of a page's parts: a list, a dialog, tabs, a notice, a
    // field, a value kept. Its closed sets are found by their names through
    // `named`, the way a text runs is `unicode`'s, whether a name names a
    // credential is `secret`'s, and it names nothing else.
    core("lunarlight-parts", Layer::Engines),
    // The page of a browser, read and told through `web-sys`: an adapter
    // that names no framework, so that one of any framework is written over
    // it. It keeps the workspace's bans.
    at(
        1,
        Row::new(
            "lunarlight-dom",
            Layer::Engines,
            Role::Adapter {
                of: "lunarlight-shortcuts",
            },
        ),
    ),
    // The page joined to Leptos, over `dom`: how long a listener, a scope
    // and a wait live. It names the framework's signals and not the
    // framework.
    at(
        2,
        Row::new(
            "lunarlight-leptos",
            Layer::Engines,
            Role::Adapter {
                of: "lunarlight-dom",
            },
        ),
    ),
    // PromQL over samples a port hands in: a number and a scrape are
    // `exposition`'s, a matcher's expression `re2`'s, and a request's form
    // `http`'s.
    core("lunarlight-promql", Layer::Engines),
    // An API's routes as a contract: its types read by `schema` through
    // `typed`, its document by `json`, its clients written by `codegen`, a
    // route's template, its day of going and its key `http`'s. Its tests
    // send a client it writes through `client`, a rank below it.
    at(1, core("lunarlight-contract", Layer::Engines)),
    // ActivityPub's documents, inbox checks and deliveries, over
    // `signature`'s `cavage`, a rank below it.
    at(1, core("lunarlight-activitypub", Layer::Engines)),
    // A post to a chat, written in its vendor's markup through `markdown`'s
    // chat profiles. It names `oauth`, `openid` and `slack` of its layer
    // too, and `gateway` and `webhook`, which are a rank above them, so it
    // stands a rank above those.
    at(2, core("lunarlight-chat", Layer::Engines)),
];
