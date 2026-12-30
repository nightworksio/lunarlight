# Lunarlight — specification, Moth's tools for assistants

Part of [Moth's specification](moth.md), which says what an application
is made of; this part says how an assistant calls its functions, by the
[Model Context Protocol](https://modelcontextprotocol.io/specification/2026-07-28).

`mcp` reads each message and writes each answer, as
[its specification](l2.md) says. `moth-mcp` joins it to an application. What
a tool is listed as, takes and gives is `mcp`'s own `typed` module, which
an application names from `mcp`, and the `typed` component's `Typed` gives
a tool its schema.

## A tool

- **A typed function.** `Mcp::tool` lists an `async fn`. Its first argument
  may be an `Input<T>`, what the client gave read as a `T`; the others are
  extractors, as a handler's are, so a tool takes a part of the context
  through `Holds` and its caller through the application's admission.
- **Its schema.** `T`'s `Typed::SCHEMA`, with each type it uses. A call is
  held to it before the tool runs, each `format` too. A tool that takes
  nothing is listed as one that takes an empty object.
- **What it gives.** A text, nothing, blocks of the protocol's, or a
  `Structured<T>`, which the tool is listed as promising.
- **What it does to the world.** `About::reads`, `About::adds` and
  `About::destroys` are the only ways to name a tool, so each says it, as
  the protocol's annotations. They are hints, and no check.

A tool with a name the protocol does not ask for, a type that is no object,
or a name listed twice is refused as the application is built.

## The route

`AppMcp::mcp` mounts a server for `POST` at a path, `/mcp` by custom.

- **Where a post was sent.** `Mcp::new` takes `http`'s `Listening`, so no
  server is without it: a `Host` that names elsewhere is refused `421`, and
  an `Origin` that is neither there nor given with `Mcp::origin` `403`.
- **Who sent it.** The route is mounted with a guard, an extractor the
  application names; `Anyone` is the one of an open server. Its refusal is
  the answer, so `moth-auth`'s `AccessToken` answers `401` with the
  challenge that names its metadata (RFC 9728). Neither crate names the
  other: the token's check is an admission's.
- **What they may do.** An extractor of a tool's own that refuses answers
  the post. Every extractor of every tool a post calls has read it before the
  first of them is called, so then none runs.
- **How many calls a post makes.** `2025-03-26` alone takes a batch, of
  eight messages unless `Limits::batch` says another number. Each call is
  counted by the rate limits that hold the route, through the core's
  `Incoming::costing`: a batch past one is `429`, and no tool of it is
  called.

## Revisions and sessions

One route serves every revision `mcp` speaks, as `mcp-tokio` does over
standard input and output. A post of `2026-07-28` states its revision and is
answered by itself. A client of an older one begins with `initialize`, and is
answered with no session id, which those revisions let a server do: what the
server offers never changes while it runs, so a session would hold nothing.
Any instance answers any post.

A `GET` and a `DELETE` are answered `405`: there is no stream to listen on
and no session to end.

## Progress

`AppMcp::mcp_streamed` mounts a server that may answer with a stream. Where
a client gives a progress token, its call is answered with events: what the
tool tells through its `Progress`, and then the reply. Every other post is
answered with JSON.

| Host | `mcp` | `mcp_streamed` |
|---|---|---|
| a native process, Cloudflare Workers | yes | yes |
| Spin, Fastly Compute, AWS Lambda | yes | does not build: they serve an `App<C>` that holds nothing |

- A tool that takes a `Progress` where the server is mounted without a
  stream keeps the application from starting.
- Telling never waits: what a client reads too slowly to be sent is
  passed over, and so is what does not rise.
- A client that goes drops the stream and the tool's work with it, which is
  how the protocol has it cancel a call.
- An event is held to `App::events`' bound of a mebibyte, and an answer
  past it is a failure, logged.

## A failure

A tool fails with a `ToolError`. One made of an error, as `?` makes it, is
hidden: the client reads "The tool failed.", and the log the error, past the
redactor, with the tool's name as `gen_ai.tool.name`. One made with
`ToolError::shown` is the application's own words, for an assistant to
correct itself by.

## What is not offered

Resources, prompts, sampling, elicitation and `subscriptions/listen` are not
mounted. A server says its list does not change, and how long it may be kept
with `Mcp::fresh_for`.
