// How much a server, a session and a stream take on, as the Rust crate's `Limits` bound them.

import { counts } from '@nightworksio/lunarlight-shared';
import { Limits as JsonLimits } from '@nightworksio/lunarlight-json';

/** Each bound of {@link Limits}, by the name of the method that sets it. */
export interface Bounds {
    /** The most bytes of one message. */
    readonly bytes: number;
    /** The most arrays and objects open at once in one message. */
    readonly depth: number;
    /** The most tools, resources, templates and prompts a server lists, each counted apart. */
    readonly entries: number;
    /** How many entries one page of a list holds. */
    readonly page: number;
    /** The most bytes of a tool's, a prompt's or an argument's name. */
    readonly name: number;
    /** The most bytes of a resource's URI or a template's. */
    readonly uri: number;
    /** The most requests a session holds unanswered at once. */
    readonly pending: number;
    /** The most messages in one batch. */
    readonly batch: number;
    /** The most events a stream keeps to send again. */
    readonly events: number;
    /** The most bytes of the events a stream keeps, together. */
    readonly held: number;
}

/**
 * The most a server, a session and a stream take on. Each bound refuses what passes it, so a client
 * costs what the caller allowed and no more.
 *
 * `new Limits()` gives the bounds in the constants beside it, and each method that sets a bound
 * answers new limits.
 */
export class Limits {
    /**
     * The most bytes of one message: four mebibytes, which holds a tool's arguments with a file of
     * a few megabytes in them.
     */
    static readonly BYTES: number = 4 * 1024 * 1024;
    /** The most arrays and objects open at once in one message, as `json` reads. */
    static readonly DEPTH = 128;
    /** The most tools, resources, templates and prompts a server lists, each counted apart. */
    static readonly ENTRIES = 1024;
    /** How many entries one page of a list holds. */
    static readonly PAGE = 100;
    /** The most bytes of a tool's, a prompt's or an argument's name. */
    static readonly NAME = 128;
    /** The most bytes of a resource's URI or a template's. */
    static readonly URI = 2048;
    /** The most requests a session holds unanswered at once. */
    static readonly PENDING = 64;
    /**
     * The most messages in one batch: a few, as each may call a tool, and a server that counts its
     * requests sees one.
     */
    static readonly BATCH = 8;
    /** The most events a stream keeps to send again. */
    static readonly EVENTS = 256;
    /** The most bytes of the events a stream keeps, together: a mebibyte. */
    static readonly HELD: number = 1024 * 1024;

    readonly #bounds: Bounds;

    /**
     * The default limits, with each of `bounds` in its default's place. A page of none would never
     * reach the end of a list, so it holds one.
     *
     * @throws {RangeError} where a bound is not a whole number, or is negative
     */
    constructor(bounds: Partial<Bounds> = {}) {
        const held: Bounds = {
            bytes: Limits.BYTES,
            depth: Limits.DEPTH,
            entries: Limits.ENTRIES,
            page: Limits.PAGE,
            name: Limits.NAME,
            uri: Limits.URI,
            pending: Limits.PENDING,
            batch: Limits.BATCH,
            events: Limits.EVENTS,
            held: Limits.HELD,
            ...bounds,
        };
        counts(
            held.bytes,
            held.depth,
            held.entries,
            held.page,
            held.name,
            held.uri,
            held.pending,
            held.batch,
            held.events,
            held.held,
        );
        this.#bounds = { ...held, page: Math.max(held.page, 1) };
    }

    /** The same limits, reading at most `bytes` bytes of one message. */
    bytes(bytes: number): Limits {
        return new Limits({ ...this.#bounds, bytes });
    }

    /** The same limits, reading a message at most `depth` deep. */
    depth(depth: number): Limits {
        return new Limits({ ...this.#bounds, depth });
    }

    /** The same limits, listing at most `entries` of each kind. */
    entries(entries: number): Limits {
        return new Limits({ ...this.#bounds, entries });
    }

    /** The same limits, with `page` entries on one page of a list, and one where it is none. */
    page(page: number): Limits {
        return new Limits({ ...this.#bounds, page });
    }

    /** The same limits, taking a name of at most `name` bytes. */
    name(name: number): Limits {
        return new Limits({ ...this.#bounds, name });
    }

    /** The same limits, taking a URI of at most `uri` bytes. */
    uri(uri: number): Limits {
        return new Limits({ ...this.#bounds, uri });
    }

    /** The same limits, holding at most `pending` requests unanswered. */
    pending(pending: number): Limits {
        return new Limits({ ...this.#bounds, pending });
    }

    /** The same limits, taking at most `batch` messages in one batch. */
    batch(batch: number): Limits {
        return new Limits({ ...this.#bounds, batch });
    }

    /** The same limits, keeping at most `events` events of a stream. */
    events(events: number): Limits {
        return new Limits({ ...this.#bounds, events });
    }

    /** The same limits, keeping at most `held` bytes of a stream's events. */
    held(held: number): Limits {
        return new Limits({ ...this.#bounds, held });
    }

    /** The most bytes of one message. */
    mostBytes(): number {
        return this.#bounds.bytes;
    }

    /** The deepest a message is read. */
    mostDepth(): number {
        return this.#bounds.depth;
    }

    /** The most entries of each kind. */
    mostEntries(): number {
        return this.#bounds.entries;
    }

    /** The entries on one page of a list. */
    mostPage(): number {
        return this.#bounds.page;
    }

    /** The most bytes of a name. */
    mostName(): number {
        return this.#bounds.name;
    }

    /** The most bytes of a URI. */
    mostUri(): number {
        return this.#bounds.uri;
    }

    /** The most requests held unanswered. */
    mostPending(): number {
        return this.#bounds.pending;
    }

    /** The most messages in one batch. */
    mostBatch(): number {
        return this.#bounds.batch;
    }

    /** The most events a stream keeps. */
    mostEvents(): number {
        return this.#bounds.events;
    }

    /** The most bytes of the events a stream keeps. */
    mostHeld(): number {
        return this.#bounds.held;
    }

    /**
     * The limits `json` reads one message within.
     *
     * @internal
     */
    json(): JsonLimits {
        return new JsonLimits(this.#bounds.bytes, this.#bounds.depth);
    }
}
