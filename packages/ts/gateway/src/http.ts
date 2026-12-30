// The answer to the request for a Slack connection, read: nothing here sends the request, so the
// caller hands it to its own client and the answer back.

import { textOf } from '@nightworksio/lunarlight-shared';
import { type HttpResponse, retryAfterOf } from '@nightworksio/lunarlight-http';
import { wholeMilliseconds } from '@nightworksio/lunarlight-units';

/**
 * What the request came to, as the caller's client received it: the `HttpResponse` of
 * `lunarlight-http`, the status, the headers in the order they arrived, and the body, as bytes or
 * text, or `null` where it was longer than the request reads.
 */
export type { HttpResponse };

/** The body of `response` as text, where it was read and is UTF-8. */
export function bodyText(response: HttpResponse): string | undefined {
    const { body } = response;
    return typeof body === 'string' || body === null ? (body ?? undefined) : textOf(body);
}

/**
 * How long the `Retry-After` of `response` asks to wait, in whole milliseconds, as `lunarlight-http`
 * reads it to the nanosecond: the seconds it names, or the time from the response's `Date` to the
 * date it names. A part of a millisecond is left out, as the crate's deadline, read in
 * milliseconds, leaves it out.
 */
export function retryAfter(response: HttpResponse): number | undefined {
    const nanos = retryAfterOf(response);
    return nanos === undefined ? undefined : wholeMilliseconds(nanos);
}
