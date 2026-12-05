import { withoutCredentials } from '@nightworksio/lunarlight-problem';

import type { Body } from './body.ts';
import { same } from './bytes.ts';

/** A header, as its name and its value. */
export type Header = readonly [name: string, value: string];

/**
 * How far a request got that nothing answered, as the format spells it: no connection was allowed,
 * none was made, it broke, or the answer took too long.
 */
export type Failure = 'refused' | 'unconnected' | 'broken' | 'timed_out';

/** Every way a request goes unanswered. */
export const FAILURES: readonly Failure[] = Object.freeze([
    'refused',
    'unconnected',
    'broken',
    'timed_out',
]);

/** A request, as the code that called the client sent it. */
export interface Asked {
    /** The method, as HTTP spells it. */
    readonly method: string;
    /** The absolute URL as it was sent, without a login or a fragment. */
    readonly url: string;
    /** Each header that was kept, in order. */
    readonly headers: readonly Header[];
    readonly body: Body;
}

/** A response, as the client handed it to the code that called it. */
export interface Answered {
    readonly status: number;
    /** Each header that was kept, in order. */
    readonly headers: readonly Header[];
    readonly body: Body;
}

/** One request, and what came of it. */
export interface Exchange {
    readonly request: Asked;
    /** The response, or how far the request got that nothing answered. */
    readonly answer: Answered | Failure;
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

/** Whether `one` and `other` are the same exchange, however long either took. */
export function sameExchange(one: Exchange, other: Exchange): boolean {
    const [mine, theirs] = [one.answer, other.answer];
    const answered =
        typeof mine === 'string' || typeof theirs === 'string'
            ? mine === theirs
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

/** `url` as a cassette holds it: without a login, which is a credential, and without a fragment. */
export function address(url: string): string {
    const [unfragmented = ''] = url.split('#', 1);
    const scheme = unfragmented.indexOf('://');
    if (scheme < 0) {
        return unfragmented;
    }
    const rest = unfragmented.slice(scheme + 3);
    const ends = rest.search(/[/?]/u);
    const [host, path] = ends < 0 ? [rest, ''] : [rest.slice(0, ends), rest.slice(ends)];
    return `${unfragmented.slice(0, scheme)}://${host.slice(host.lastIndexOf('@') + 1)}${path}`;
}
