// What a request came to, as the caller's client received it, and what its headers say.

import { noneLeft, rateLimitReset } from './ratelimit.ts';
import { type Headers, header, retryAfter } from './retry.ts';

/**
 * What a request came to, as the caller's client received it: the status, the headers in the
 * order they arrived, and the body, as bytes or text, or `null` where it was longer than the
 * client reads. Nothing here sends a request, so a package that asks a service hands the caller a
 * request and takes this back.
 */
export interface HttpResponse {
    readonly status: number;
    readonly headers: Headers;
    readonly body: Uint8Array | string | null;
}

/** Whether the status of `response` is a success, `2xx`. */
export function succeeded(response: HttpResponse): boolean {
    return response.status >= 200 && response.status < 300;
}

/** The first value of the header `name` of `response`, in any case of ASCII, where it was sent. */
export function headerOf(response: HttpResponse, name: string): string | undefined {
    return header(response.headers, name);
}

/** How long the `Retry-After` of `response` asks to wait, in seconds, as {@link retryAfter} reads it. */
export function retryAfterOf(response: HttpResponse): number | undefined {
    return retryAfter(response.headers);
}

/**
 * Whether `response` refuses the request for the service's rate limit: a `429`, or a `403` that
 * asks to be retried after a while or says that no request is left.
 *
 * Several services answer a rate limit reached with `403`, the status they also refuse a
 * credential with, and the two call for opposite things: a wait cures the one and never the other.
 * A `403` that says nothing of a wait or of the requests left refuses the credential. A service
 * that says it in its body as well, as GitHub's message does, is read by the caller, who knows the
 * service. The requests left are `RateLimit-Remaining`, or else `X-RateLimit-Remaining`, where it
 * is a count.
 */
export function rateLimited(response: HttpResponse): boolean {
    switch (response.status) {
        case 429:
            return true;
        case 403:
            return retryAfterOf(response) !== undefined || noneLeft(response.headers);
        default:
            return false;
    }
}

/**
 * How long to wait before asking again, in seconds, where a rate limit refuses the request: the
 * `Retry-After` of `response`, or else how long until the limit resets. Nothing where it says
 * neither.
 *
 * The reset is the first of `RateLimit-Reset`, `X-RateLimit-Reset-After` and `X-RateLimit-Reset`
 * that can be read: the seconds to wait, or the moment the limit resets, as seconds since 1970, an
 * RFC 3339 timestamp or an HTTP date, measured from the response's `Date`. A count of seconds of a
 * billion or more is a moment, and a smaller one a wait: no service asks for a wait of 31 years,
 * and no reset is due before 2001.
 *
 * The wait is asked for whatever the status: a caller reads it where {@link rateLimited} says the
 * answer is a refusal for the limit, or where it knows another way that it is.
 */
export function rateLimitWait(response: HttpResponse): number | undefined {
    return retryAfterOf(response) ?? rateLimitReset(response.headers);
}
