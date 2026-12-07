// What a request came to, as the caller's client received it, and what its headers say.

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
