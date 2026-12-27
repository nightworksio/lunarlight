# mcp

A server of the [Model Context Protocol](https://modelcontextprotocol.io)
as a state machine: the revision it settles on, whole sessions, single
requests of the revision with no session, and the two transports.

The shape of each case's `input` and `expect` is written at the head of
`crates/lunarlight-mcp/tests/vectors.rs`.

## Where the cases of `2026-07-28` come from

Each message is written as the published pages of the revision show it, and
each answer was worked out by hand from their text. The pages are below
<https://modelcontextprotocol.io/specification/2026-07-28/>, and the shapes
are its schema's, as [its reference](https://modelcontextprotocol.io/specification/2026-07-28/schema)
prints them.

| Page | What the cases take from it |
|------|-----------------------------|
| [`basic`](https://modelcontextprotocol.io/specification/2026-07-28/basic) | the `_meta` a request states its revision and its client's capabilities in, `resultType`, a result's `serverInfo`, and the codes `-32020` and `-32022` |
| [`basic/versioning`](https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning) | the refusal of a revision that is not spoken, with those that are, and one server for clients of both kinds |
| [`basic/transports/streamable-http`](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/streamable-http) | the headers that say what the body says, a name in base64, and the statuses `400`, `404` and `202` |
| [`basic/transports/stdio`](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/stdio) | a request with no headers and no `initialize`, the probe with `server/discover`, and a cancellation by the request's id |
| [`basic/patterns/progress`](https://modelcontextprotocol.io/specification/2026-07-28/basic/patterns/progress) | progress told by the token of a request, each above the last |
| [`server/discover`](https://modelcontextprotocol.io/specification/2026-07-28/server/discover) | `server/discover` and what it answers |
| [`server/utilities/caching`](https://modelcontextprotocol.io/specification/2026-07-28/server/utilities/caching) | `ttlMs` and `cacheScope`, and which results have them |
| [`server/tools`](https://modelcontextprotocol.io/specification/2026-07-28/server/tools) | the annotations of a tool, and arguments off its schema as the tool's own failure |
| [`server/resources`](https://modelcontextprotocol.io/specification/2026-07-28/server/resources), [`server/prompts`](https://modelcontextprotocol.io/specification/2026-07-28/server/prompts) | a resource that is not there as `-32602`, and a prompt's messages |

The protocol leaves the words of a tool's failure to the server. Those of
arguments off their schema are this repository's, and so is the bound of
sixteen places they name.
