// What this package answers for a vector of `vectors/sse/`, here and inside workerd, as the Rust
// crate's `tests/vectors.rs` describes them: each stream fed whole, a byte at a time, cut in two at
// every byte, and, where it is at most twelve bytes, cut in every way there is, every way giving
// the one answer; and each frame written, then read back as the frame it is.

import { utf8 } from '@nightworksio/lunarlight-shared';
import { fromBase64 } from '@nightworksio/lunarlight-encoding';

import { type Fields, fields, optional, sorted, text } from '../../tools/vectors.ts';
import { type Event, Frame, Limits, Parser, Reconnect, SseError } from '../src/index.ts';
import { carried } from '../src/reconnect.ts';

/** The longest stream fed cut in every way there is. */
const EVERY_WAY = 12;

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    switch (text(kind)) {
        case 'parse':
            return parsed(rest);
        case 'write':
            return written(rest);
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}

function parsed(input: Fields): unknown {
    const { stream, stream_base64, limits, last_event_id, retry } = fields(input, [
        'stream',
        'stream_base64',
        'limits',
        'last_event_id',
        'retry',
    ]);
    const bytes =
        stream !== undefined
            ? utf8(text(stream))
            : stream_base64 !== undefined
              ? fromBase64(text(stream_base64))
              : undefined;
    if (bytes === undefined) {
        throw new TypeError('give stream or stream_base64');
    }
    const given =
        limits === undefined
            ? undefined
            : (fields(limits, ['line', 'event', 'held']) as {
                  line: number;
                  event: number;
                  held: number;
              });
    const bounds =
        given === undefined
            ? new Limits()
            : new Limits().line(given.line).event(given.event).held(given.held);
    // An id to resume from that a header cannot carry is refused before the stream is read.
    let resumed = Reconnect.resuming(optional(last_event_id) ?? '');
    if (retry !== undefined) {
        resumed = resumed.withRetry(retry as number);
    }
    const whole = fed(bounds, resumed, [bytes]);
    const splits: Uint8Array[][] = [Array.from(bytes, (byte) => Uint8Array.of(byte))];
    for (let place = 0; place <= bytes.length; place++) {
        splits.push(cut(bytes, [place]));
    }
    if (bytes.length <= EVERY_WAY) {
        for (const places of everyWay(bytes.length)) {
            splits.push(cut(bytes, places));
        }
    }
    for (const chunks of splits) {
        const answered = fed(bounds, resumed, chunks);
        if (sorted(answered) !== sorted(whole)) {
            throw new Error(`fed as ${JSON.stringify(chunks.map((chunk) => [...chunk]))}`);
        }
    }
    if ('error' in whole) {
        throw new SseError(whole.error, whole.limit);
    }
    return whole.ok;
}

type Fed =
    | { readonly ok: unknown }
    | { readonly error: SseError['kind']; readonly limit: SseError['limit'] };

/** The answer to a stream fed in `chunks`, in the vectors' shape. */
function fed(limits: Limits, resumed: Reconnect, chunks: readonly Uint8Array[]): Fed {
    const parser = new Parser(limits, resumed);
    const events: Event[] = [];
    try {
        for (const chunk of chunks) {
            parser.feed(chunk, events);
        }
    } catch (error) {
        const refused = error as SseError;
        return { error: refused.kind, limit: refused.limit };
    }
    const reconnect = parser.finish();
    return {
        ok: {
            events: events.map((event) => ({
                name: event.name,
                data: event.data,
                id: event.id ?? null,
            })),
            last_event_id: reconnect.lastEventId ?? null,
            retry: reconnect.retry ?? null,
        },
    };
}

/** Every way of cutting `length` bytes into chunks, as the places they are cut. */
function* everyWay(length: number): Generator<number[]> {
    const places = Math.max(0, length - 1);
    for (let chosen = 0; chosen < 1 << places; chosen++) {
        const cuts: number[] = [];
        for (let place = 1; place < length; place++) {
            if ((chosen & (1 << (place - 1))) !== 0) {
                cuts.push(place);
            }
        }
        yield cuts;
    }
}

function cut(bytes: Uint8Array, places: readonly number[]): Uint8Array[] {
    const chunks: Uint8Array[] = [];
    let start = 0;
    for (const place of [...places, bytes.length]) {
        chunks.push(bytes.subarray(start, place));
        start = place;
    }
    return chunks;
}

/** The frame written, and read back as the frame it is. */
function written(input: Fields): unknown {
    const { comment, retry, id, name, data } = fields(input, [
        'comment',
        'retry',
        'id',
        'name',
        'data',
    ]);
    let frame = new Frame();
    if (comment !== undefined) {
        frame = frame.comment(text(comment));
    }
    if (retry !== undefined) {
        frame = frame.retry(retry as number);
    }
    if (id !== undefined) {
        frame = frame.id(text(id));
    }
    if (name !== undefined) {
        frame = frame.name(text(name));
    }
    if (data !== undefined) {
        frame = frame.data(text(data));
    }
    const wire = frame.write();
    const parser = new Parser();
    const events: Event[] = [];
    parser.feed(utf8(wire), events);
    const reconnect = parser.finish();
    const named = optional(name) ?? '';
    const expected =
        data === undefined
            ? []
            : [[named === '' ? 'message' : named, text(data).replaceAll(/\r\n|\r/gu, '\n')]];
    const read = events.map((event) => [event.name, event.data]);
    if (sorted(read) !== sorted(expected)) {
        throw new Error(`${wire} reads back as ${JSON.stringify(read)}`);
    }
    // An id a header cannot carry is not kept for the next connection.
    const kept = id === undefined || !carried(text(id)) ? undefined : text(id);
    if (kept !== undefined && (reconnect.lastEventId ?? '') !== kept) {
        throw new Error(`${wire} reads back with another id`);
    }
    if (reconnect.retry !== retry) {
        throw new Error(`${wire} reads back with another retry`);
    }
    return wire;
}
