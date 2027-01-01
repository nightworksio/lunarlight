import { cut, same } from '@nightworksio/lunarlight-shared';
import { type Unanswered, type Unconnected, withoutLogin } from '@nightworksio/lunarlight-http';
import { inspectedAs, withoutCredentials } from '@nightworksio/lunarlight-secret';

import type { Body } from './body.ts';

/** A header, as its name and its value. */
export type Header = readonly [name: string, value: string];

/**
 * A request, as the code that called the client sent it.
 *
 * A cassette that was written elsewhere may not be scrubbed, so its URL and its headers are held in
 * private fields and read through their accessors, as its {@link Held} body holds its bytes: a log
 * of a request, JSON and `structuredClone` among the ways, shows its URL without credentials, a
 * header by its name and the body by its length.
 */
export class Asked {
    /** The method, as HTTP spells it. */
    readonly method: string;
    readonly #url: string;
    readonly #headers: readonly Header[];
    readonly #body: Body;

    constructor(method: string, url: string, headers: readonly Header[], body: Body) {
        this.method = method;
        this.#url = url;
        this.#headers = Object.freeze([...headers]);
        this.#body = body;
    }

    /** The absolute URL as it was sent, without a login or a fragment. */
    get url(): string {
        return this.#url;
    }

    /** Each header that was kept, in order. */
    get headers(): readonly Header[] {
        return this.#headers;
    }

    get body(): Body {
        return this.#body;
    }
}

inspectedAs(Asked, 'Asked', (asked) => ({
    method: asked.method,
    url: withoutCredentials(asked.url),
    headers: asked.headers.map(([name]) => name),
    body: asked.body,
}));

/**
 * A response, as the client handed it to the code that called it.
 *
 * What issues a credential issues it in a header, such as `Set-Cookie`, so the headers are held in
 * a private field and read through {@link Answered.headers}, as its {@link Held} body holds its
 * bytes: a log of a response shows a header by its name and the body by its length.
 */
export class Answered {
    readonly status: number;
    readonly #headers: readonly Header[];
    readonly #body: Body;

    constructor(status: number, headers: readonly Header[], body: Body) {
        this.status = status;
        this.#headers = Object.freeze([...headers]);
        this.#body = body;
    }

    /** Each header that was kept, in order. */
    get headers(): readonly Header[] {
        return this.#headers;
    }

    get body(): Body {
        return this.#body;
    }
}

inspectedAs(Answered, 'Answered', (answered) => ({
    status: answered.status,
    headers: answered.headers.map(([name]) => name),
    body: answered.body,
}));

/**
 * A way to go unanswered that the format names: each the http package names but `unsendable`, as a
 * request no client sends is never sent, and so is no exchange.
 */
export type Failure = Exclude<Unanswered, 'unsendable'>;

/** Every {@link Failure}, in the order the Rust crate lists them. */
export const FAILURES: readonly Failure[] = Object.freeze([
    'refused',
    'unconnected',
    'broken',
    'timed_out',
]);

/** One request, and what came of it. */
export interface Exchange {
    readonly request: Asked;
    /** The response, or how far the request got that nothing answered. */
    readonly answer: Answered | Failure;
    /**
     * Why no connection was made, where the request went unanswered as `unconnected` and the client
     * that sent it told why. Nothing where it did not: `other` says no more than that, so it is not
     * written, and a file that holds it is read as one that holds none.
     */
    readonly unconnected?: Unconnected | undefined;
    /** How many milliseconds the answer took, where the recorder was told to keep that. */
    readonly latencyMs?: number | undefined;
}

/** Recorded HTTP exchanges. */
export interface Recording {
    /**
     * When the recording was made, in whole seconds. A replay of what is valid for minutes sets
     * its clock to it. Nothing where the file was written by hand.
     */
    readonly recordedAt?: Date | undefined;
    /** Every exchange, in the order the requests were made. */
    readonly exchanges: readonly Exchange[];
}

/** Whether `one` and `other` are the same body. */
function sameBody(one: Body, other: Body): boolean {
    return 'omitted' in one || 'omitted' in other
        ? 'omitted' in one && 'omitted' in other && one.omitted === other.omitted
        : one.scrubbed === other.scrubbed && same(one.bytes, other.bytes);
}

/** Whether `one` and `other` are the same message: headers and body. */
function sameMessage(one: Asked | Answered, other: Asked | Answered): boolean {
    return (
        JSON.stringify(one.headers) === JSON.stringify(other.headers) &&
        sameBody(one.body, other.body)
    );
}

/**
 * Why no connection was made in `exchange`, as the format says it: where no connection was the
 * failure, and for a reason that tells something.
 */
export function why({ answer, unconnected }: Exchange): Unconnected | undefined {
    return answer === 'unconnected' && unconnected !== 'other' ? unconnected : undefined;
}

/** Whether `one` and `other` are the same exchange, however long either took. */
export function sameExchange(one: Exchange, other: Exchange): boolean {
    const [mine, theirs] = [one.answer, other.answer];
    const answered =
        typeof mine === 'string' || typeof theirs === 'string'
            ? mine === theirs && one.unconnected === other.unconnected
            : mine.status === theirs.status && sameMessage(mine, theirs);
    return (
        one.request.method === other.request.method &&
        one.request.url === other.request.url &&
        sameMessage(one.request, other.request) &&
        answered
    );
}

/**
 * This recording, or the one that was `written` before where both hold the same exchanges.
 *
 * For the file a recording is written to again: the time it was made and the time each answer took
 * are no reason for a diff.
 */
export function over<R extends Recording>(recording: R, written: R): R {
    const { exchanges } = recording;
    const unchanged =
        exchanges.length === written.exchanges.length &&
        exchanges.every((exchange, at) => {
            const before = written.exchanges[at];
            return before !== undefined && sameExchange(exchange, before);
        });
    return unchanged ? written : recording;
}

/** The request in a line, without the credentials in its URL. */
export function shown(asked: Asked): string {
    return `${asked.method} ${withoutCredentials(asked.url)}`;
}

/**
 * `url` as a cassette holds it: without a login, which is a credential, and without a fragment.
 *
 * The login is the one the http package finds in either reading of a URL, and it is left out as
 * that package leaves one out. Where it cannot be, so that every reader finds the one host after
 * it, the URL keeps it: no cassette holds an address with a login, so a recording of it is
 * refused, and a request for it matches nothing recorded.
 */
export function address(url: string): string {
    const unfragmented = cut(url, '#')?.[0] ?? url;
    return withoutLogin(unfragmented) ?? unfragmented;
}
