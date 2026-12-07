// The requests this package writes and the answers it reads, as values: nothing here sends one,
// so the caller hands a request to its own client and the answer back.

import type { Secret, SecretText } from '@nightworksio/lunarlight-secret';
import { lower, utf8 } from '@nightworksio/lunarlight-bytes';

import { httpDate } from './http-date.ts';

/**
 * A request to send. A header that carries a credential is a `SecretText`, and a body a `Secret`,
 * so neither is shown where the request is printed. The client reads at most `mostBytes` of the
 * answer, and hands over an {@link HttpResponse} without its body where the answer is longer.
 */
export interface HttpRequest {
    /** `GET` or `POST`. */
    readonly method: 'GET' | 'POST';
    readonly url: string;
    /** Each name and value, in the order they are sent. */
    readonly headers: readonly (readonly [string, SecretText])[];
    /** The body, where it has one: a form, which carries credentials. */
    readonly body: Secret | undefined;
    /** The most bytes of the answer that are read. */
    readonly mostBytes: number;
}

/**
 * What a token endpoint or a provider answered, as the caller's client received it: the status,
 * the headers in the order they arrived, and the body, as bytes or text, or `null` where it was
 * longer than the request reads.
 */
export interface HttpResponse {
    readonly status: number;
    readonly headers: readonly (readonly [string, string])[];
    readonly body: Uint8Array | string | null;
}

/** The characters Rust's `str::trim` takes from either end: Unicode's white space. */
const WHITE =
    '[\\u0009-\\u000d\\u0020\\u0085\\u00a0\\u1680\\u2000-\\u200a\\u2028\\u2029\\u202f\\u205f\\u3000]';
const TRIMMED = new RegExp(`^${WHITE}+|${WHITE}+$`, 'g');

/** The most a wait can be in Rust, 2^64 seconds and less, which the crate refuses past. */
const LONGEST = 18_446_744_073_709_551_616;

/** The first value of the header `name` of `response`, in any case, where it was sent. */
export function header(response: HttpResponse, name: string): string | undefined {
    return response.headers.find(([named]) => lower(named) === lower(name))?.[1];
}

/** The body of `response` as bytes, where it was read. */
export function bytesOf(response: HttpResponse): Uint8Array | null {
    return typeof response.body === 'string' ? utf8(response.body) : response.body;
}

/**
 * How long the `Retry-After` of `response` asks to wait, in seconds: the seconds it names, or the
 * time from the response's `Date` to the date it names.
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
    if (utf8(after).length <= 64 && /^[0-9]+(?:\.[0-9]+)?$/.test(after)) {
        const seconds = Number(after);
        return seconds < LONGEST ? seconds : undefined;
    }
    const at = httpDate(after);
    const date = httpDate(header(response, 'date') ?? '');
    return at === undefined || date === undefined || at < date ? undefined : at - date;
}
