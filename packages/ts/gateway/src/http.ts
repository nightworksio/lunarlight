// The request for a Slack connection and its answer, as values: nothing here sends one, so the
// caller hands the request to its own client and the answer back.

import type { SecretText } from '@nightworksio/lunarlight-secret';
import { textOf } from '@nightworksio/lunarlight-bytes';
import { type HttpResponse, retryAfterOf } from '@nightworksio/lunarlight-http';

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
 * What the request came to, as the caller's client received it: the `HttpResponse` of
 * `lunarlight-http`, the status, the headers in the order they arrived, and the body, as bytes or
 * text, or `null` where it was longer than the request reads.
 */
export type { HttpResponse };

/**
 * Why nothing answered, by the name it has in every language: the request may not reach its host
 * (`refused`), no connection was made (`unconnected`), the connection broke off (`broken`), or the
 * host did not answer in time (`timed_out`).
 */
export interface Unanswered {
    readonly unanswered: 'refused' | 'unconnected' | 'broken' | 'timed_out';
}

/** The body of `response` as text, where it was read and is UTF-8. */
export function bodyText(response: HttpResponse): string | undefined {
    const { body } = response;
    return typeof body === 'string' || body === null ? (body ?? undefined) : textOf(body);
}

/**
 * How long the `Retry-After` of `response` asks to wait, in milliseconds, as `lunarlight-http`
 * reads it: the seconds it names, or the time from the response's `Date` to the date it names.
 */
export function retryAfter(response: HttpResponse): number | undefined {
    const seconds = retryAfterOf(response);
    return seconds === undefined ? undefined : seconds * 1000;
}
