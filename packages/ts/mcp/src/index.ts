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
 * - A {@link Revision} is a revision of the protocol, and {@link negotiate} the one a client and
 *   this server settle on: `2025-11-25` and the two before it are spoken.
 * - {@link Limits} bound everything: a message's bytes and depth, the entries listed and the page
 *   they are listed by, the requests held unanswered, a batch, and the events a stream keeps.
 * - A {@link Server} is who the server is and what it offers: each {@link Tool} with the JSON
 *   Schema of its arguments, each {@link Resource} and {@link Template}, and each {@link Prompt},
 *   held to the limits as it is given.
 * - A {@link Session} reads one message at a time, and each {@link Step} it gives is a
 *   {@link Reply} to write, a question to the application, an {@link Asked} that is answered with
 *   an {@link Outcome} by its ticket, or a cancellation. It writes how far a request has come and
 *   that a {@link List} changed.
 * - {@link stdio} frames one message a line, in and out, within the bound.
 * - {@link http} judges a request of the streamable HTTP transport by its method and its headers,
 *   draws a session's id, and numbers the events of a stream so a client that lost it is sent what
 *   it missed.
 * - An {@link McpError} names its reason by the word every language uses, and holds nothing of a
 *   message.
 *
 * The application answers each question: it calls the tool, reads the resource, fills the prompt.
 * The host reads and writes: the lines of a process's input and output, or the requests of a
 * route. Sampling, elicitation, roots, tasks, completion and authorization are not here.
 */

export { Content, Contents, type Outcome, Prompted, ToolResult } from './content.ts';
export { McpError, REASONS, type Reason, statusOf } from './error.ts';
export * as http from './http.ts';
export { type Bounds, Limits } from './limits.ts';
export * as method from './method.ts';
export {
    ASSUMED,
    JUNE_2025,
    LATEST,
    MARCH_2025,
    NOVEMBER_2025,
    REVISIONS,
    type Revision,
    batches,
    negotiate,
    revisionNamed,
} from './revision.ts';
export {
    type Argument,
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
export * as stdio from './stdio.ts';
