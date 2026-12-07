/**
 * Server-Sent Events as the HTML standard defines them (WHATWG HTML, "Server-sent events"), read,
 * written and resumed as the Rust crate `lunarlight-sse` does.
 *
 * - {@link Parser} reads the bytes of one connection, fed in chunks however the transport cut
 *   them, and hands back each {@link Event} as a blank line completes it. Any split of the same
 *   bytes gives the same events, the same {@link Reconnect} state and the same refusal, within
 *   its {@link Limits}.
 * - {@link Frame} writes an event, and refuses an id or a name that would start a field of its
 *   own.
 * - {@link Reconnect} is what outlives a connection: the last event id, sent back as
 *   `Last-Event-ID`, and the wait the server asked for with `retry`.
 * - {@link SseError} names its reason by the word every language uses, and holds nothing of the
 *   stream.
 */

export { type Reason, SseError } from './error.ts';
export { Event, type Limits, Parser, SIXTEEN_MIB } from './parse.ts';
export { LONGEST_RETRY, Reconnect } from './reconnect.ts';
export { Frame } from './write.ts';
