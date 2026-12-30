// One stream of events, and what it keeps to be resumed.

import { byteLength, counted as whole } from '@nightworksio/lunarlight-shared';
import { type Document, NewValue, parseUnique } from '@nightworksio/lunarlight-json';
import { inspectedAs } from '@nightworksio/lunarlight-secret';
import { Frame, SseError } from '@nightworksio/lunarlight-sse';

import { McpError } from '../error.ts';
import { Limits } from '../limits.ts';
import { member } from '../read.ts';
import { NOVEMBER_2025, type Revision } from '../revision.ts';
import { MOST_COUNTED, counted } from '../wire.ts';
import { EventId, MOST_STREAM } from './id.ts';

/**
 * One stream of events: the answer to a post, or what a client listens on. It numbers its events,
 * and keeps the last of them, so a client that lost the connection is sent what it missed.
 *
 * It is a value and no more: the application keeps it, by its session and its number, where and for
 * as long as it sees fit, and writes it with {@link Stream.expose} to keep it elsewhere than in
 * memory. Its JSON and what Node's inspector prints say its number and how much it keeps, never a
 * message.
 */
export class Stream {
    readonly #number: number;
    /** The place of the next event, counted from one. */
    #next = 1;
    /**
     * The place of the last event kept no more: a client that saw less cannot be sent all it
     * missed.
     */
    #floor = 0;
    /** The messages kept, each with its place, in order. */
    #kept: (readonly [number, string])[] = [];
    /** The bytes of the messages kept. */
    #bytes = 0;
    readonly #mostEvents: number;
    readonly #mostBytes: number;

    /**
     * The stream `number` of a session, with no event yet, keeping as many events and as many bytes
     * of them as `limits` take.
     *
     * @throws {RangeError} where `number` is not a whole number from 0 to 4,294,967,295
     */
    constructor(number: number, limits: Limits = new Limits()) {
        this.#number = whole(number, "a stream's number", MOST_STREAM);
        this.#mostEvents = limits.mostEvents();
        this.#mostBytes = limits.mostHeld();
    }

    /** The stream's number, which each of its event ids begins with. */
    number(): number {
        return this.#number;
    }

    /** How many messages it keeps. */
    kept(): number {
        return this.#kept.length;
    }

    /**
     * The event a stream opens with from `2025-11-25` on: an id and no data, so a client has an id
     * to resume by before any message. Nothing in a revision before.
     *
     * @throws {McpError} as {@link Stream.event}
     */
    prime(revision: Revision): string | undefined {
        return revision < NOVEMBER_2025 ? undefined : this.#framed(this.#place(), '');
    }

    /**
     * `message` as the stream's next event, which is kept for a client that resumes, with the
     * oldest forgotten where the stream then keeps more than its limits take.
     *
     * @throws {McpError} `too_many` where the stream has had as many events as an id can count
     */
    event(message: string): string {
        const place = this.#place();
        const held = [...this.#kept, [place, message] as const];
        let left = held.length;
        let bytes = this.#bytes + byteLength(message);
        // From the oldest on, until what is left is within the limits.
        for (const [gone, forgotten] of held) {
            if (left <= this.#mostEvents && bytes <= this.#mostBytes) {
                break;
            }
            left -= 1;
            bytes -= byteLength(forgotten);
            this.#floor = gone;
        }
        this.#kept = held.slice(held.length - left);
        this.#bytes = bytes;
        return this.#framed(place, message);
    }

    /**
     * The events after `last`, the last a client saw, as it is sent them when it resumes.
     *
     * @throws {McpError} `forgotten` where `last` is of another stream, is no event this stream has
     * had, or is before one it keeps no more, so the client would miss a message and not know
     */
    replay(last: EventId): string[] {
        const seen = last.sequence;
        if (last.stream !== this.#number || seen < this.#floor || seen >= this.#next) {
            throw new McpError('forgotten');
        }
        return this.#kept
            .filter(([place]) => place > seen)
            .map(([place, message]) => this.#framed(place, message));
    }

    /**
     * The stream as JSON, to keep and to {@link Stream.restore}. It holds the messages kept, whole,
     * so it is kept as they are.
     */
    expose(): string {
        const kept = this.#kept.map(([place, message]) =>
            NewValue.array([NewValue.number(String(place)), NewValue.string(message)]),
        );
        return NewValue.object([
            ['stream', NewValue.number(String(this.#number))],
            ['next', NewValue.number(String(this.#next))],
            ['floor', NewValue.number(String(this.#floor))],
            ['kept', NewValue.array(kept)],
        ]).compact();
    }

    /**
     * The stream `state` writes, as {@link Stream.expose} wrote it, keeping as much as `limits`
     * take.
     *
     * @throws {McpError} `bad_state` where it is not what a stream writes: no JSON within the
     * limits, a member missing or of another kind, places that do not rise between the floor and
     * the next, or more kept than the limits take
     */
    static restore(state: string, limits: Limits = new Limits()): Stream {
        let document: Document;
        try {
            document = parseUnique(state, limits.json());
        } catch {
            throw new McpError('bad_state');
        }
        const root = document.root();
        const counts = (name: string, most: number): number | undefined => {
            const written = member(root, name);
            return written?.kind === 'number' ? counted(String(written.said), most) : undefined;
        };
        const number = counts('stream', MOST_STREAM);
        const next = counts('next', MOST_COUNTED + 1);
        const floor = counts('floor', MOST_COUNTED);
        const kept = member(root, 'kept');
        if (
            number === undefined ||
            next === undefined ||
            floor === undefined ||
            kept?.kind !== 'array' ||
            root.children.length !== 4
        ) {
            throw new McpError('bad_state');
        }
        const stream = new Stream(number, limits);
        let last = floor;
        for (const pair of kept.children) {
            const [at, said] = pair.children;
            const place =
                at?.kind === 'number' ? counted(String(at.said), MOST_COUNTED) : undefined;
            const paired = pair.kind === 'array' && pair.children.length === 2;
            if (place === undefined || place <= last || said?.kind !== 'string' || !paired) {
                throw new McpError('bad_state');
            }
            const message = String(said.said);
            stream.#kept.push([place, message]);
            stream.#bytes += byteLength(message);
            last = place;
        }
        const within =
            stream.#kept.length <= stream.#mostEvents && stream.#bytes <= stream.#mostBytes;
        if (last >= next || !within) {
            throw new McpError('bad_state');
        }
        stream.#next = next;
        stream.#floor = floor;
        return stream;
    }

    /** Its number, the place of its next event and of the last it forgot, and how many it keeps. */
    toJSON(): {
        readonly number: number;
        readonly next: number;
        readonly floor: number;
        readonly kept: number;
    } {
        return {
            number: this.#number,
            next: this.#next,
            floor: this.#floor,
            kept: this.#kept.length,
        };
    }

    /** The place of the next event, taken. */
    #place(): number {
        const place = this.#next;
        if (place > MOST_COUNTED) {
            throw new McpError('too_many');
        }
        this.#next = place + 1;
        return place;
    }

    /** The event at `place` with `data`, as a stream of events writes it. */
    #framed(place: number, data: string): string {
        // An id of digits and a `-` breaks no line, so the frame takes it.
        return Frame.message(data).id(new EventId(this.#number, place).toString()).write();
    }
}

inspectedAs(Stream, 'Stream', (one) => one.toJSON());

/**
 * The event that tells a client how long to wait before it connects again, in `milliseconds`, as a
 * server sends before it closes a stream it means the client to resume.
 *
 * @throws {McpError} `bad_retry` where the wait is longer than an event can say
 * @throws {RangeError} where it is negative or not a whole number
 */
export function retry(milliseconds: number): string {
    try {
        return new Frame().retry(milliseconds).write();
    } catch (error) {
        if (error instanceof SseError) {
            throw new McpError('bad_retry');
        }
        throw error;
    }
}
