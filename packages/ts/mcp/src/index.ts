/**
 * A Model Context Protocol server as a state machine that does no I/O, as the Rust crate
 * `lunarlight-mcp` holds it, answering the shared vectors of `vectors/mcp/` alike.
 *
 * A server of the protocol answers a client, most often a language model's host, that lists its
 * tools, its resources and its prompts and calls them. The messages are JSON-RPC, and what is easy
 * to get wrong is around them: which revision the two settle on, what may be asked before a
 * session is initialised, which failure is the protocol's and which the tool's own, and what a
 * transport may carry.
 *
 * Here each is answered once, with the reading, the writing and the application's own work left to
 * the caller, so the same server runs over a process's standard input, behind an HTTP route, in a
 * Worker and in a test that hands it messages.
 *
 * - A {@link Revision} is a revision of the protocol: `2026-07-28` and the three before it are
 *   spoken. The three hold a session, and {@link negotiate} is the one a client and this server
 *   settle on.
 * - {@link Limits} bound everything: a message's bytes and depth, the entries listed and the page
 *   they are listed by, the requests held unanswered, a batch, and the events a stream keeps.
 * - A {@link Server} is who the server is and what it offers: each {@link Tool} with the JSON
 *   Schema of its arguments and the {@link Hints} of what it does to the world, each
 *   {@link Resource} and {@link Template}, and each {@link Prompt}, held to the limits as it is
 *   given.
 * - A {@link Session} reads one message at a time, and each {@link Step} it gives is a
 *   {@link Reply} to write, a question to the application, an {@link Asked} that is answered with
 *   an {@link Outcome} by its ticket, or a cancellation. It writes how far a request has come and
 *   that a {@link List} changed.
 * - An {@link Exchange} is one request of `2026-07-28`, which has no session: each request says its
 *   revision and is answered by itself, so any process of many may answer it.
 *   {@link Session.onLines} answers them on a transport that has no headers.
 * - {@link stdio} frames one message a line, in and out, within the bound.
 * - {@link http} judges a request of the streamable HTTP transport by its method and its headers,
 *   draws a session's id, and numbers the events of a stream so a client that lost it is sent what
 *   it missed.
 * - An {@link McpError} names its reason by the word every language uses, and holds nothing of a
 *   message.
 *
 * The application answers each question: it calls the tool, reads the resource, fills the prompt.
 * The host reads and writes: the lines of a process's input and output, or the requests of a
 * route. Sampling, elicitation, roots, tasks, completion and authorization are not here. Nor is
 * `subscriptions/listen`, so in `2026-07-28` a server says that no list of its changes, and a
 * client goes by how long it may keep one, as {@link Server.freshFor} says.
 *
 * Every revision is spoken over both transports. On standard input and output one
 * {@link Session.onLines} serves clients of all of them: of `2026-07-28` with no `initialize`, and
 * of the three before it once that was answered. Over streamable HTTP an {@link Exchange} answers
 * each post of `2026-07-28`, and a {@link Session} those of the three.
 */

export { Content, Contents, type Outcome, Prompted, ToolResult } from './content.ts';
export { McpError, REASONS, type Reason, statusOf } from './error.ts';
export { Exchange, type Opened } from './exchange.ts';
export * as http from './http.ts';
export { type Bounds, Limits } from './limits.ts';
export * as method from './method.ts';
export {
    ASSUMED,
    GREETED,
    JULY_2026,
    JUNE_2025,
    LATEST,
    MARCH_2025,
    NOVEMBER_2025,
    REVISIONS,
    type Revision,
    batches,
    negotiate,
    revisionNamed,
    stateless,
} from './revision.ts';
export {
    type Argument,
    type Hints,
    type Info,
    type Prompt,
    type Resource,
    Server,
    type Template,
    type Tool,
} from './server.ts';
export {
    type Ask,
    Asked,
    type Cancelled,
    LISTS,
    type List,
    type Phase,
    Reply,
    Session,
    type Step,
} from './session.ts';
export { MOST_PLACES } from './session/calls.ts';
export * as stdio from './stdio.ts';
