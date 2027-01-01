# @nightworksio/lunarlight-mcp

A Model Context Protocol server as a state machine that does no I/O: each
message a client sent goes in, and a reply to write or a question to the
application comes out, which the application answers by its ticket.

It holds a session as the Rust crate `lunarlight-mcp` does, and the shared
vectors in `vectors/mcp` hold both to that. It needs
`@nightworksio/lunarlight-shared`, `-encoding`, `-http`, `-json`, `-schema`,
`-secret` and `-sse`, and nothing of Node's: it runs in a Worker as it does
in Node.

```ts
import { Content, Server, Session, ToolResult, stdio } from '@nightworksio/lunarlight-mcp';

const server = new Server({ name: 'weather', version: '1.0.0' }).tool({
    name: 'forecast',
    input: '{"type":"object","required":["city"]}',
});
const session = Session.onLines();
const lines = new stdio.Lines();
const out: string[] = [];

// Each chunk of standard input, and each of `out` to standard output:
for (const line of lines.feed(chunk)) {
    if (typeof line !== 'string') {
        out.push(stdio.line(stdio.refused(line)));
        continue;
    }
    for (const step of session.receive(server, line)) {
        if (step.kind === 'reply') {
            out.push(stdio.line(step.message()));
        } else if (step.kind === 'ask') {
            // Call the tool `step.ask()` names, then answer by the ticket.
            const given = { tool: new ToolResult([Content.text('Rain.')]) };
            const reply = session.answer(server, step.ticket, given);
            out.push(...(reply === undefined ? [] : [stdio.line(reply)]));
        }
    }
}
```

- `Server` is who the server is and what it offers: each tool with the JSON
  Schema of its arguments and, where it promises one, of what it gives,
  each resource and template, and each prompt with its arguments. A name
  that cannot be listed, one given twice and a schema that is no JSON
  Schema object are refused as the server is built, within its `Limits`.
  Its `hints` say what a tool does to the world, and `freshFor` and
  `shared` how long and by whom a list may be kept.
- `Session` reads one message and gives steps: a `Reply` to write, an
  `Asked` for a tool, a resource or a prompt, or a cancellation. It speaks
  `2025-11-25` and the two revisions before it, answers `ping` alone before
  `initialize`, lists a page at a time, and takes a batch in `2025-03-26`
  alone. `Session.onLines` is one for standard input and output, where a
  client of `2026-07-28` sends no `initialize`: a request that states its
  own revision is answered by itself, beside a session or without one.
  `answer` writes the reply to a question by its ticket, `progress`
  how far it has come, and `listChanged` that a list changed.
- A tool's arguments are held to its schema before the application hears
  of the call, and what it gives to the schema it promised. A failure of
  the tool's own is a result with `isError`, and the protocol's an error.
- `stdio.Lines` reads one message a line however the bytes come, each
  within the bound, and `stdio.line` writes one.
- `Exchange.open` answers one post of `2026-07-28`, which has no session:
  the request states its revision and its headers say the same again, and
  one that asks the application is answered by the `exchange` it opens.
  `http.exchangeOf` tells such a post from one of a session's.
  Over streamable HTTP each request of that revision is answered so, and
  the older ones by a `Session`, so every revision is spoken over both
  transports.
- `http.Gate` judges a request of the streamable HTTP transport by its
  method and its headers: its `Origin`, what it accepts, the revision and
  the session it names, and the event it resumes from. `http.SessionId` is
  drawn from 32 random bytes, and an `http.Stream` numbers its events and
  keeps as many as its limits take, so a client that lost it is sent what
  it missed; `expose` and `Stream.restore` move one between processes.

A session's id is a secret: its string, its JSON and what Node's inspector
prints show it redacted, and a header that carries it is a `SecretText`.
A message, a tool's arguments and what a tool gave are shown by their
length alone. An `McpError` has the `kind` it has in every language, and
never quotes a message.

Sampling, elicitation, roots, tasks, completion and authorization are not
here. This package is TypeScript alone: a session is a few comparisons for
each message, and the wasm module does not carry it.

## What is the crate's alone

- `typed`, which reads a tool's arguments into Rust's types, writes what it
  gives from them and lists both by their schemas. A tool here is listed by
  the schema it is given as text, and is called with its arguments as text.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is open source under the
[MIT licence](../../../LICENSE-MIT) or the [Apache License 2.0](../../../LICENSE-APACHE),
as you choose.
