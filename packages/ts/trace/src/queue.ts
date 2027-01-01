// What holds a tracer's spans and a logger's records once they end, in a queue of a bounded length,
// and sends them to the collector a batch at a time.

import { byteLength, least, thrownAs } from '@nightworksio/lunarlight-shared';
import { HttpError, type HttpResponse, type Send } from '@nightworksio/lunarlight-http';

import type { Attribute, Held } from './attribute.ts';
import {
    type Counting,
    type Counts,
    type Endpoint,
    type Export,
    ExportError,
    noCounts,
    settleCounts,
    settled,
} from './export.ts';
import type { Limits } from './limits.ts';
import type { Resource, Scope } from './otlp.ts';
import type { Signal } from './signal.ts';

/**
 * How many bytes a record counts for before anything it says, an attribute beside its key and its
 * text, and an item beside its text: a value of a list or a member of a `tracestate`. The crate's
 * numbers, so that each drops the same record.
 */
export const WEIGHTS = { record: 256, attribute: 64, item: 24 } as const;

/** How a queue's records are sent: what they are records of, when each ended, how much each takes, and how a batch of them is written. */
export interface Queued<R> {
    /** What they are records of. */
    readonly signal: Signal;
    /** When `record` ended, in nanoseconds since the Unix epoch, which its wait is counted from. */
    endedAt(record: R): bigint;
    /** How many bytes `record` counts for, as {@link weightOf} counts its texts and its attributes. */
    weight(record: R): number;
    /** `records`, written as one export of the service `resource` says, made by `scope`, in the encoding `endpoint` takes. */
    written(
        endpoint: Endpoint,
        resource: Resource,
        scope: Scope,
        records: readonly R[],
    ): Uint8Array<ArrayBuffer>;
}

/** How many bytes a record of `texts` and `attributes` counts for in a queue. */
export function weightOf(texts: readonly string[], attributes: readonly Attribute[]): number {
    return (
        WEIGHTS.record +
        summed(texts, byteLength) +
        summed(
            attributes,
            (each) => WEIGHTS.attribute + byteLength(each.key) + weightOfValue(each.held()),
        )
    );
}

/** How many bytes `value` counts for: its text, or each value of a list and its text. */
function weightOfValue(value: Held): number {
    if (value.kind === 'list') {
        return summed(value.value, (each) => WEIGHTS.item + weightOfValue(each));
    }
    return value.kind === 'text' ? byteLength(value.value) : 0;
}

/** What `count` says of each of `items`, together. */
export function summed<T>(items: readonly T[], count: (item: T) => number): number {
    return items.reduce((sum, item) => sum + count(item), 0);
}

/** The records that have ended and are not sent yet, oldest first, and what came of every record so far. */
export class Queue<R> {
    readonly #records: R[] = [];
    /** What the records held count for together. */
    #bytes = 0;
    readonly #counts: Counting = noCounts();
    readonly #queued: Queued<R>;
    readonly #limits: Limits;
    readonly #endpoint: Endpoint;
    readonly #resource: Resource;
    readonly #scope: Scope;

    /** An empty queue, keeping as much as `limits` say, its records sent to `endpoint` as the service `resource` says, made by `scope`. */
    constructor(
        queued: Queued<R>,
        limits: Limits,
        endpoint: Endpoint,
        resource: Resource,
        scope: Scope,
    ) {
        this.#queued = queued;
        this.#limits = limits;
        this.#endpoint = endpoint;
        this.#resource = resource;
        this.#scope = scope;
    }

    /**
     * Keeps `record` to be sent, where there is room for it, and counts it as dropped where there is
     * none.
     *
     * So the newest goes first: what is held is what led up to the moment the queue filled, which is
     * when something went wrong. One too large for the room left is dropped alone, and a smaller one
     * after it kept.
     */
    kept(record: R): void {
        const bytes = this.#bytes + this.#queued.weight(record);
        if (
            this.#records.length < this.#limits.mostRecords() &&
            bytes <= this.#limits.mostBytes()
        ) {
            this.#records.push(record);
            this.#bytes = bytes;
            this.#counts.ended += 1;
        } else {
            this.#counts.dropped += 1;
        }
    }

    /** Counts a span that was not begun, as the host gave no random bytes to draw its id from. */
    undrawn(): void {
        this.#counts.undrawn += 1;
    }

    /** What came of every record so far. */
    counts(): Counts {
        return { ...this.#counts };
    }

    /** What came of its records so far, and how many it holds. */
    toJSON(): object {
        return { counts: this.counts(), pending: this.pending() };
    }

    /** How many records have ended and are held, not sent yet. */
    pending(): number {
        return this.#records.length;
    }

    /**
     * Whether what is held is due to be sent at `now`: a whole batch of it, records that take half of
     * the bytes there are, so that a few large ones are sent before others are dropped for them, or a
     * record that has waited as long as the limits let it.
     */
    due(now: bigint): boolean {
        const wait = BigInt(this.#limits.mostWait()) * 1_000_000n;
        const [oldest] = this.#records;
        return (
            oldest !== undefined &&
            (this.#records.length >= this.#limits.mostBatch() ||
                this.#bytes * 2 >= this.#limits.mostBytes() ||
                waited(now, this.#queued.endedAt(oldest)) >= wait)
        );
    }

    /** The oldest records held, a batch of them at most, taken out and written as the request that sends them to the collector; none where none is held. */
    take(): Export | undefined {
        const records = this.#records.splice(0, this.#limits.mostBatch());
        this.#bytes -= summed(records, (record) => this.#queued.weight(record));
        if (records.length === 0) {
            return undefined;
        }
        const body = this.#queued.written(this.#endpoint, this.#resource, this.#scope, records);
        return this.#endpoint.exported(this.#queued.signal, records.length, body);
    }

    /**
     * Counts what `answer` says came of the `records` records an export sent, and gives how many
     * the collector took.
     *
     * @throws {@link ExportError} where the collector did not answer, or answered with a status
     *     other than a success
     */
    settle(records: number, answer: HttpResponse | HttpError): number {
        let taken: number;
        try {
            taken = settled(this.#queued.signal, records, answer);
        } catch (error) {
            settleCounts(this.#counts, records, thrownAs(error, ExportError));
            throw error;
        }
        settleCounts(this.#counts, records, taken);
        return taken;
    }

    /**
     * Sends what is held, a batch at a time, through `send`, until what was held as it was called is
     * sent, and gives how many records the collector took. A send that throws anything but an
     * `HttpError`, as one that is given up does, counts its records as failed, as they are taken
     * from the queue for good, and throws it on.
     *
     * @throws {@link ExportError} as {@link Queue.settle} says, at the first batch that failed; what
     *     is held after it is left for the next call
     */
    async flush(send: Send): Promise<number> {
        let sent = 0;
        for (
            let rounds = Math.ceil(this.pending() / this.#limits.mostBatch());
            rounds > 0;
            rounds--
        ) {
            // What another flush took while this one waited is that one's to send.
            const taken = this.take();
            if (taken === undefined) {
                break;
            }
            sent += this.settle(taken.records, await answered(send, taken, this.#counts));
        }
        return sent;
    }
}

/**
 * What `send` answered `taken` with, or the `HttpError` it threw; anything else it throws counts the
 * records taken as failed in `counts`, and is thrown on.
 */
export async function answered(
    send: Send,
    taken: Export,
    counts: Counting,
): Promise<HttpResponse | HttpError> {
    try {
        return await send(taken.request);
    } catch (error) {
        if (error instanceof HttpError) {
            return error;
        }
        counts.failed += taken.records;
        throw error;
    }
}

/** How long a record that ended at `ended` has waited at `now`: none where the clock reads earlier. */
function waited(now: bigint, ended: bigint): bigint {
    return now - least(now, ended);
}
