/**
 * An event as CloudEvents 1.0 writes one, read and written as JSON, as a batch in JSON, and over
 * HTTP: the Rust crate `lunarlight-cloudevents`, answering the same vectors with code of its own.
 *
 * It is the format and the HTTP binding, and no transport: a queue, a webhook or a test hands it
 * bytes and headers, and is handed them. It reaches for no host's built-in, so it runs in a Worker
 * as in Node.
 *
 * - {@link CloudEvent} is one event, made of its {@link EventParts}, each held to the
 *   specification's rule for it, so an event there is can always be written. An extension is a
 *   {@link Value}, and is kept whether anybody here knows it or not.
 * - {@link Data} is a value of JSON, a text or bytes. A value of JSON is the text that writes it,
 *   passed on byte for byte.
 * - {@link readEvent} and {@link writeEvent} are the JSON event format, and {@link readBatch} and
 *   {@link writeBatch} its batch. {@link readEachOfBatch} answers for each event of a batch by
 *   itself.
 * - {@link Message} is an event over HTTP, in its binary, its structured or its batched
 *   {@link Mode}, and {@link received} reads a request or a response in whichever it came.
 * - {@link CloudEvent.withTrace} and {@link CloudEvent.trace} carry the W3C Trace Context of the
 *   span an event was made in, as the distributed tracing extension has it.
 * - {@link Limits} bound what a stranger sends, and a {@link CloudEventError} says why an event is
 *   not taken by a {@link Kind}, naming the attribute and never its value.
 */

export { Data, type DataKind } from './data.ts';
export {
    BATCH_JSON,
    EVENT_JSON,
    readBatch,
    readEachOfBatch,
    readEvent,
    writeBatch,
    writeEvent,
} from './document.ts';
export { CloudEventError, KINDS, type Kind, says } from './error.ts';
export { CloudEvent, type EventParts, SPEC_VERSION } from './event.ts';
export { Limits, MOST_BYTES, MOST_DEPTH, MOST_EVENTS, MOST_EXTENSIONS } from './limits.ts';
export {
    HEADER_PREFIX,
    MODES,
    Message,
    type Mode,
    type Received,
    modeOf,
    received,
} from './message.ts';
export { MOST_NAME_BYTES, type Value } from './value.ts';
