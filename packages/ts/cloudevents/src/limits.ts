// How much of an event is read.

import { counts } from '@nightworksio/lunarlight-shared';
import { Limits as JsonLimits } from '@nightworksio/lunarlight-json';

/** 1 MiB of a document, or of a message's body and its attributes together. */
export const MOST_BYTES: number = 1024 * 1024;

/** 128 arrays and objects open at once, those of the event and its batch among them. */
export const MOST_DEPTH = 128;

/** 64 extension attributes of one event. */
export const MOST_EXTENSIONS = 64;

/** 1 000 events of one batch. */
export const MOST_EVENTS = 1_000;

/**
 * How much of a document or a message is read: its bytes, its depth, the extension attributes of
 * one event and the events of one batch.
 *
 * CloudEvents asks a consumer to take an event of 64 KiB (the size limits of the specification),
 * and the default takes sixteen times that. `new Limits()` gives the defaults, and each method that
 * sets a bound answers new limits.
 */
export class Limits {
    readonly #bytes: number;
    readonly #depth: number;
    readonly #extensions: number;
    readonly #events: number;

    /** @throws {RangeError} where a bound is not a whole number, or is negative */
    constructor(
        bytes: number = MOST_BYTES,
        depth: number = MOST_DEPTH,
        extensions: number = MOST_EXTENSIONS,
        events: number = MOST_EVENTS,
    ) {
        [this.#bytes, this.#depth, this.#extensions, this.#events] = counts(
            bytes,
            depth,
            extensions,
            events,
        );
    }

    /**
     * The same limits, reading at most `bytes` bytes.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    bytes(bytes: number): Limits {
        return new Limits(bytes, this.#depth, this.#extensions, this.#events);
    }

    /**
     * The same limits, reading at most `depth` arrays and objects open at once.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    depth(depth: number): Limits {
        return new Limits(this.#bytes, depth, this.#extensions, this.#events);
    }

    /**
     * The same limits, reading at most `extensions` extension attributes of one event.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    extensions(extensions: number): Limits {
        return new Limits(this.#bytes, this.#depth, extensions, this.#events);
    }

    /**
     * The same limits, reading at most `events` events of one batch.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    events(events: number): Limits {
        return new Limits(this.#bytes, this.#depth, this.#extensions, events);
    }

    /** The most bytes read. */
    mostBytes(): number {
        return this.#bytes;
    }

    /** The most arrays and objects open at once. */
    mostDepth(): number {
        return this.#depth;
    }

    /** The most extension attributes of one event. */
    mostExtensions(): number {
        return this.#extensions;
    }

    /** The most events of one batch. */
    mostEvents(): number {
        return this.#events;
    }

    /** @internal These limits as the reader of JSON takes them. */
    json(): JsonLimits {
        return new JsonLimits(this.#bytes, this.#depth);
    }
}
