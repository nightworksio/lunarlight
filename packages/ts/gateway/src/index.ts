/**
 * Discord's Gateway and Slack's Socket Mode as sessions that do no I/O, as the Rust crate
 * `lunarlight-gateway` holds them, answering the shared vectors of `vectors/gateway/` alike.
 *
 * A bot that takes its events over a WebSocket rather than over webhooks has to hold the
 * connection: greet the platform as it asks, beat on time, acknowledge each delivery, take a
 * dropped session up where it left off, wait longer each time the platform will not have it, and
 * stop where reconnecting cannot help. Here each is answered once, with the WebSocket, the timer and
 * the HTTP client left to the caller, so the same session runs in Node, in a Worker and in a test
 * that hands it frames.
 *
 * - {@link discord.Session} identifies with the bot's token, beats at the interval Discord's
 *   greeting names, the first beat at a random share of it, tracks the sequence number, reconnects
 *   where a beat goes unacknowledged or Discord asks, resumes where Discord allows it and at the
 *   address Discord named for it, identifies afresh where it does not, and stops on the close codes
 *   reconnecting cannot help. What the caller sends is held to Discord's rate limit, with room kept
 *   for the beats, and what a session needs to be resumed is handed over, so a process that restarts
 *   takes the session up where the last one left it.
 * - {@link slack.Session} asks `apps.connections.open` for an address with the app-level token, as a
 *   request the caller sends through any client, connects there, hands over each envelope for the
 *   caller to acknowledge, opens the next connection before Slack ends the one it holds and switches
 *   over once Slack greets it, connects again when Slack asks it to, waits as Slack's rate limit
 *   says, and stops where Slack refuses the token or Socket Mode is turned off.
 *
 * A session is told the time with each call, and answers with the effects to carry out, in their
 * order, each wait before connecting again among them with what led to it, a {@link Lost}. It waits before each connection after the first as a `Backoff` of
 * `@nightworksio/lunarlight-backoff` says, a second doubled to a minute and spread by a draw, unless
 * the platform names a longer wait. Every token is a `Secret`, and every frame that carries one a
 * `SecretText`; an event's data and an envelope's payload are shown by their length alone. A frame
 * is read as one JSON object within {@link Limits}, and one that names a member twice is refused. A
 * {@link GatewayError} has the kind it has in every language, and never quotes the frame.
 */

export * as discord from './discord.ts';
export { type Context, GatewayError, KINDS, type Kind, says } from './error.ts';
export { BYTES, DEPTH, Limits } from './frame.ts';
export type { Lost } from './lost.ts';
export type { HttpRequest, HttpResponse, Unanswered } from '@nightworksio/lunarlight-http';
export * as slack from './slack.ts';
