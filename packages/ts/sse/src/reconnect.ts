// What outlives a connection: the last event id and the wait asked for.

import { SseError } from './error.ts';

/**
 * The longest `retry` taken, in milliseconds: 2^53 − 1, the largest integer every language holds
 * exactly, so a reader in each answers the same. It is some 285,000 years; a longer one is
 * ignored, as one that is not digits is.
 */
export const LONGEST_RETRY: number = Number.MAX_SAFE_INTEGER;

/**
 * What a stream leaves for the connection after it: the last event id it dispatched and the
 * reconnection time it asked for.
 *
 * The standard keeps both on the event source rather than on one connection, so a server that
 * resumes from an id is handed the id the client last saw however many times the connection
 * dropped. A {@link Parser} keeps one up to date, and a parser made with it starts the next
 * connection from it.
 */
export class Reconnect {
    /** The header a reconnection sends the last event id in. */
    static readonly HEADER = 'Last-Event-ID';

    readonly #lastEventId: string;
    readonly #retry: number | undefined;

    /**
     * The id kept and the wait asked for, in milliseconds: no id and no wait for a first
     * connection.
     *
     * @throws {SseError} `id_breaks_line` or `id_holds_null` where the id holds what no stream can
     * set one to, since sent as a header a line break would end it and start another;
     * `retry_too_long` where the wait is longer than {@link LONGEST_RETRY}, which no stream can
     * ask for
     * @throws {RangeError} where the wait is negative or not whole
     */
    constructor(lastEventId = '', retry?: number) {
        if (/[\r\n]/u.test(lastEventId)) {
            throw new SseError('id_breaks_line');
        }
        if (lastEventId.includes('\0')) {
            throw new SseError('id_holds_null');
        }
        if (retry !== undefined) {
            milliseconds(retry);
        }
        this.#lastEventId = lastEventId;
        this.#retry = retry;
    }

    /**
     * Resuming from an id the caller kept, as from a store across a restart, with no wait asked
     * for.
     *
     * @throws {SseError} as the constructor does
     */
    static resuming(lastEventId: string): Reconnect {
        return new Reconnect(lastEventId);
    }

    /**
     * The same state, with the wait a stream asked for before, in milliseconds, as the caller kept
     * it.
     *
     * @throws {SseError} `retry_too_long` where it is longer than {@link LONGEST_RETRY}
     * @throws {RangeError} where it is negative or not whole
     */
    withRetry(milliseconds: number): Reconnect {
        return new Reconnect(this.#lastEventId, milliseconds);
    }

    /** The last event id the stream dispatched, or nothing where it set none or set it to nothing. */
    get lastEventId(): string | undefined {
        return this.#lastEventId === '' ? undefined : this.#lastEventId;
    }

    /**
     * The `Last-Event-ID` header a reconnection sends, its name and its value, or nothing where
     * there is no id to send: the standard sends the header only with one.
     */
    header(): readonly [string, string] | undefined {
        return this.#lastEventId === '' ? undefined : [Reconnect.HEADER, this.#lastEventId];
    }

    /** The reconnection time the stream asked for with `retry`, in milliseconds, where it asked. */
    get retry(): number | undefined {
        return this.#retry;
    }

    /**
     * How long to wait before reconnecting, in milliseconds: what the stream asked for, or
     * `otherwise`, the caller's own, where it asked for nothing. The standard leaves the first
     * value to the client, and lets it wait longer, as a backoff after failures does.
     */
    wait(otherwise: number): number {
        return this.#retry ?? otherwise;
    }
}

/**
 * Refuses `wait` where a reader would not take it.
 *
 * @internal
 */
export function milliseconds(wait: number): void {
    if (!Number.isInteger(wait) || wait < 0) {
        throw new RangeError('a wait is a whole number of milliseconds, and not negative');
    }
    if (wait > LONGEST_RETRY) {
        throw new SseError('retry_too_long');
    }
}
