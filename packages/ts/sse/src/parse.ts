// An event stream read a chunk at a time.

import { counts, joined, lossy, thrownAs, utf8 } from '@nightworksio/lunarlight-shared';

import { SseError } from './error.ts';
import { carried, MOST_RETRY, Reconnect } from './reconnect.ts';

/** Sixteen MiB, the default for a line and for an event. */
export const SIXTEEN_MIB: number = 16 * 1024 * 1024;

/**
 * What a {@link Parser} holds at most, in bytes of the stream: one line, its end not counted; one
 * event's data, its lines joined with `\n`; and what it holds at once, which is the line being
 * read and the data and name of the event being gathered.
 *
 * Sixteen MiB for a line and for an event, and thirty-two held at once, as in Rust: an event of
 * megabytes arrives, and a stream that never ends a line is refused long before it fills the
 * memory of a small host. `new Limits()` gives those, and each method that sets a bound answers
 * new limits.
 */
export class Limits {
    readonly #line: number;
    readonly #event: number;
    readonly #held: number;

    /**
     * At most `line` bytes in a line, `event` in an event's data and `held` at once.
     *
     * @throws {RangeError} where one is negative or not whole
     */
    constructor(
        line: number = SIXTEEN_MIB,
        event: number = SIXTEEN_MIB,
        held: number = 2 * SIXTEEN_MIB,
    ) {
        [this.#line, this.#event, this.#held] = counts(line, event, held);
    }

    /**
     * The same limits, with at most `line` bytes in one line, its end not counted.
     *
     * @throws {RangeError} where it is negative or not whole
     */
    line(line: number): Limits {
        return new Limits(line, this.#event, this.#held);
    }

    /**
     * The same limits, with at most `event` bytes of data in one event, its lines joined with `\n`.
     *
     * @throws {RangeError} where it is negative or not whole
     */
    event(event: number): Limits {
        return new Limits(this.#line, event, this.#held);
    }

    /**
     * The same limits, holding at most `held` bytes at once: the line being read and the data and
     * name of the event being gathered.
     *
     * @throws {RangeError} where it is negative or not whole
     */
    held(held: number): Limits {
        return new Limits(this.#line, this.#event, held);
    }

    /** The most bytes a line may have. */
    mostLine(): number {
        return this.#line;
    }

    /** The most bytes an event's data may have. */
    mostEvent(): number {
        return this.#event;
    }

    /** The most bytes held at once. */
    mostHeld(): number {
        return this.#held;
    }
}

const BOM = Uint8Array.of(0xef, 0xbb, 0xbf);
const LF = 0x0a;
const CR = 0x0d;
const COLON = 0x3a;
const SPACE = 0x20;
const NONE = new Uint8Array(0);

/** The name of an event whose stream named none. */
const MESSAGE = 'message';

/**
 * One event as the stream dispatched it.
 *
 * An event carries whatever the server put in it, a token included, so its data is a private
 * field: nothing that walks the event's properties, an inspector or `JSON.stringify` among them,
 * shows it.
 */
export class Event {
    /** What its last `event` field said, or `message` where none did or it said nothing. */
    readonly name: string;
    /**
     * The last event id when it was dispatched, which an `id` field of this event or of any before
     * it set; nothing where none did, or the last set it to nothing.
     */
    readonly id: string | undefined;
    readonly #data: string;

    /** @internal */
    constructor(name: string, data: string, id: string | undefined) {
        this.name = name;
        this.#data = data;
        this.id = id;
    }

    /** Each of its `data` lines, joined with `\n`. */
    get data(): string {
        return this.#data;
    }
}

/**
 * Reads the bytes of one connection's stream, in whatever chunks they arrive, into events, as the
 * Rust crate `lunarlight-sse` reads them.
 *
 * A chunk may end inside a line, inside a character, inside `\r\n` or inside the byte order mark,
 * so the start of a line is held until its end arrives, and an event until a blank line ends it.
 * A carriage return ends its line at once; a line feed right after it, in this chunk or the next,
 * is the same line end and is passed over. A line is decoded as UTF-8 once it is whole, a sequence
 * that is not UTF-8 as U+FFFD, as the standard's decoder does: no line end is inside a character,
 * so this is the text the whole stream decodes to.
 *
 * It holds at most its {@link Limits}, each counted in the stream's own bytes at the place in the
 * stream where it is passed, so where a chunk ends changes nothing. Past one, it refuses and reads
 * nothing more. When the stream ends, an event that no blank line completed is dropped, as the
 * standard says: {@link Parser.finish} hands back what the next connection needs.
 */
export class Parser {
    readonly #line: number;
    readonly #event: number;
    readonly #held: number;
    /**
     * The start of a line whose end has not arrived, or, while opening, the first bytes: the copies
     * of the pieces it came in, joined once when the line ends, so a line that trickles in is not
     * copied again for every piece.
     */
    #pending: Uint8Array[] = [];
    /** The bytes `#pending` holds. */
    #pendingLength = 0;
    /** Whether the stream's first bytes may still be a byte order mark. */
    #opening = true;
    /**
     * Whether the last byte read was a carriage return, which a line feed after it belongs to:
     * nothing before the first line end.
     */
    #afterReturn: boolean | undefined;
    /** The data buffer: each `data` value, and `\n` after each. */
    #data: Uint8Array[] = [];
    #dataLength = 0;
    /** The event type buffer. */
    #name: Uint8Array = NONE;
    /** The last event id buffer, which outlives the event that set it. */
    #id: Uint8Array;
    /** The last event id dispatched, which the next connection sends back. */
    #lastEventId: string;
    /** The reconnection time asked for, in milliseconds. */
    #retry: number | undefined;
    #refused: SseError | undefined;

    /**
     * A parser for a connection: a first one, or one that resumes from `reconnect`. An event with
     * no `id` of its own carries the id the last connection dispatched, as a browser's
     * `EventSource` gives it.
     */
    constructor(limits: Limits = new Limits(), reconnect: Reconnect = new Reconnect()) {
        this.#line = limits.mostLine();
        this.#event = limits.mostEvent();
        this.#held = limits.mostHeld();
        this.#lastEventId = reconnect.lastEventId ?? '';
        this.#id = utf8(this.#lastEventId);
        this.#retry = reconnect.retry;
    }

    /**
     * Reads `chunk`, the next bytes of the stream, and pushes each event it completes onto
     * `events`, in order.
     *
     * @throws {SseError} where the stream passes one of the {@link Limits}. The events the stream
     * completed before that place are on `events`, and nothing after it is read: each later call
     * throws the same refusal.
     */
    feed(chunk: Uint8Array, events: Event[]): void {
        if (this.#refused !== undefined) {
            throw new SseError(this.#refused.kind, this.#refused.limit);
        }
        try {
            this.#read(chunk, events);
        } catch (error) {
            this.#refused = thrownAs(error, SseError);
            this.#pending = [];
            this.#pendingLength = 0;
            this.#data = [];
            this.#dataLength = 0;
            this.#name = NONE;
            throw error;
        }
    }

    /** What the next connection needs: the last event id and the wait asked for, as they are now. */
    reconnect(): Reconnect {
        return new Reconnect(this.#lastEventId, this.#retry);
    }

    /**
     * The stream has ended: an event that no blank line completed is dropped, and what the next
     * connection needs is handed back.
     */
    finish(): Reconnect {
        return this.reconnect();
    }

    #read(chunk: Uint8Array, events: Event[]): void {
        if (!this.#opening) {
            this.#lines(chunk, events);
            return;
        }
        const opened = joined([...this.#pending, chunk]);
        // Held while it is the byte order mark or a start of it, which only the next byte settles.
        if (startsWith(BOM, opened)) {
            this.#pending = [opened];
            this.#pendingLength = opened.length;
            return;
        }
        this.#opening = false;
        this.#pending = [];
        this.#pendingLength = 0;
        this.#lines(startsWith(opened, BOM) ? opened.subarray(BOM.length) : opened, events);
    }

    #lines(chunk: Uint8Array, events: Event[]): void {
        let rest = chunk;
        if (this.#afterReturn && rest.length > 0) {
            this.#afterReturn = false;
            rest = rest[0] === LF ? rest.subarray(1) : rest;
        }
        for (let end = lineEnd(rest); end < rest.length; end = lineEnd(rest)) {
            // A copy, so what the line sets outlives the chunk, which its caller may fill again.
            const line = joined([...this.#pending, rest.subarray(0, end)]);
            this.#pending = [];
            this.#pendingLength = 0;
            this.#within(line.length);
            this.#take(line, events);
            // What follows the byte that ended the line.
            let after = rest.subarray(end + 1);
            if (rest[end] === CR && after.length === 0) {
                this.#afterReturn = true;
            } else if (rest[end] === CR && after[0] === LF) {
                after = after.subarray(1);
            }
            rest = after;
        }
        // A copy, as its caller may fill the chunk again: a `Buffer` slices itself without one.
        this.#pending.push(new Uint8Array(rest));
        this.#pendingLength += rest.length;
        this.#within(this.#pendingLength);
    }

    /**
     * Whether a line of `length` bytes, whole or still arriving, is within the limits.
     *
     * A line grows a byte at a time however it is cut into chunks, so of two limits it passes, the
     * one it passed first is named: the one with less room for it, and the line's own where they
     * have the same. That way the refusal is the same for every split of the stream.
     */
    #within(length: number): void {
        const room = Math.max(0, this.#held - this.#dataLength - this.#name.length);
        const tooLong = length > this.#line;
        const tooMuch = length > room;
        if (tooLong && (!tooMuch || room >= this.#line)) {
            throw new SseError('line_too_long', this.#line);
        }
        if (tooMuch) {
            throw new SseError('held_too_much', this.#held);
        }
    }

    /** One whole line, its end taken off. */
    #take(line: Uint8Array, events: Event[]): void {
        if (line.length === 0) {
            this.#dispatch(events);
            return;
        }
        // A comment's field is the empty name, which no field has.
        const colon = line.indexOf(COLON);
        const field = lossy(colon === -1 ? line : line.subarray(0, colon));
        let value = colon === -1 ? NONE : line.subarray(colon + 1);
        if (value[0] === SPACE) {
            value = value.subarray(1);
        }
        if (field === 'event') {
            this.#name = value;
        } else if (field === 'data') {
            this.#gather(value);
        } else if (field === 'id' && !value.includes(0)) {
            this.#id = value;
        } else if (field === 'retry') {
            this.#retry = milliseconds(value) ?? this.#retry;
        }
    }

    /** A `data` value, added to the data joined so far with a `\n` after it. */
    #gather(value: Uint8Array): void {
        if (this.#dataLength + value.length > this.#event) {
            throw new SseError('event_too_large', this.#event);
        }
        this.#data.push(value, Uint8Array.of(LF));
        this.#dataLength += value.length + 1;
    }

    /**
     * A blank line: the last event id is set, kept for the next connection where a header can carry
     * it, and an event dispatched where any data was gathered.
     */
    #dispatch(events: Event[]): void {
        const id = lossy(this.#id);
        if (carried(id)) {
            this.#lastEventId = id;
        }
        const name = this.#name;
        const data = joined(this.#data);
        this.#name = NONE;
        this.#data = [];
        this.#dataLength = 0;
        if (data.length === 0) {
            return;
        }
        events.push(
            new Event(
                name.length === 0 ? MESSAGE : lossy(name),
                lossy(data.subarray(0, -1)),
                id === '' ? undefined : id,
            ),
        );
    }
}

/** Where the first `\r` or `\n` of `bytes` is, or its length where it has none. */
function lineEnd(bytes: Uint8Array): number {
    const end = bytes.findIndex((byte) => byte === LF || byte === CR);
    return end === -1 ? bytes.length : end;
}

/** Whether `bytes` start with `prefix`: a byte of `prefix` past the end of `bytes` is none of them. */
function startsWith(bytes: Uint8Array, prefix: Uint8Array): boolean {
    return prefix.every((byte, at) => bytes[at] === byte);
}

/**
 * A `retry` value as milliseconds: ASCII digits and nothing else, at least one, and no more than
 * {@link MOST_RETRY}. Anything else is ignored.
 */
function milliseconds(value: Uint8Array): number | undefined {
    let sum = 0;
    for (const byte of value) {
        if (byte < 0x30 || byte > 0x39) {
            return undefined;
        }
        // Once past the most, it stays past it, however many digits follow.
        sum = sum * 10 + (byte - 0x30);
    }
    return value.length === 0 || sum > MOST_RETRY ? undefined : sum;
}
