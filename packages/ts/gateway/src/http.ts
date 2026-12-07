// The request for a Slack connection and its answer, as values: nothing here sends one, so the
// caller hands the request to its own client and the answer back.

import type { SecretText } from '@nightworksio/lunarlight-secret';
import { lower, textOf } from '@nightworksio/lunarlight-bytes';

import { httpDate } from './http-date.ts';

/**
 * A request to send. Its headers are `SecretText`, so the token it carries is not shown where the
 * request is printed. The client reads at most `mostBytes` of the answer, and hands over an
 * {@link HttpResponse} without its body where the answer is longer.
 */
export interface HttpRequest {
    readonly method: 'POST';
    readonly url: string;
    /** Each name and value, in the order they are sent. */
    readonly headers: readonly (readonly [string, SecretText])[];
    /** The most bytes of the answer that are read. */
    readonly mostBytes: number;
}

/**
 * What the request came to, as the caller's client received it: the status, the headers in the
 * order they arrived, and the body, as bytes or text, or `null` where it was longer than the
 * request reads.
 */
export interface HttpResponse {
    readonly status: number;
    readonly headers: readonly (readonly [string, string])[];
    readonly body: Uint8Array | string | null;
}

/**
 * Why nothing answered, by the name it has in every language: the request may not reach its host
 * (`refused`), no connection was made (`unconnected`), the connection broke off (`broken`), or the
 * host did not answer in time (`timed_out`).
 */
export interface Unanswered {
    readonly unanswered: 'refused' | 'unconnected' | 'broken' | 'timed_out';
}

/** The characters Rust's `str::trim` takes from either end: Unicode's white space. */
const WHITE =
    '[\\u0009-\\u000d\\u0020\\u0085\\u00a0\\u1680\\u2000-\\u200a\\u2028\\u2029\\u202f\\u205f\\u3000]';
const TRIMMED = new RegExp(`^${WHITE}+|${WHITE}+$`, 'g');

/** The most a wait can be in Rust, 2^64 seconds and less, which the crate refuses past. */
const LONGEST = 18_446_744_073_709_551_616;

/** The first value of the header `name` of `response`, in any case, where it was sent. */
function header(response: HttpResponse, name: string): string | undefined {
    return response.headers.find(([named]) => lower(named) === lower(name))?.[1];
}

/** The body of `response` as text, where it was read and is UTF-8. */
export function bodyText(response: HttpResponse): string | undefined {
    const { body } = response;
    return typeof body === 'string' || body === null ? (body ?? undefined) : textOf(body);
}

/**
 * How long the `Retry-After` of `response` asks to wait, in milliseconds: the seconds it names, or
 * the time from the response's `Date` to the date it names.
 *
 * The seconds are decimal digits, with a fraction where a service writes one: `120`, `1.5`. No
 * sign, exponent or word is read as a number, so every language that reads the field reads the
 * same wait. The wait is the service's own word and has no ceiling.
 */
export function retryAfter(response: HttpResponse): number | undefined {
    const after = header(response, 'retry-after')
        ?.replace(TRIMMED, '')
        .replace(/^[ \t]+|[ \t]+$/g, '');
    if (after === undefined) {
        return undefined;
    }
    if (after.length <= 64 && /^[0-9]+(?:\.[0-9]+)?$/.test(after)) {
        const seconds = Number(after);
        return seconds < LONGEST ? seconds * 1000 : undefined;
    }
    const at = httpDate(after);
    const date = httpDate(header(response, 'date') ?? '');
    return at === undefined || date === undefined || at < date ? undefined : (at - date) * 1000;
}
