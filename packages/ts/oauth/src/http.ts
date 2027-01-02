// The answers this package reads, as values: nothing here sends a request, so the caller hands it
// to its own client and the answer back.

import { utf8 } from '@nightworksio/lunarlight-shared';
import type { HttpResponse } from '@nightworksio/lunarlight-http';

/**
 * What a token endpoint or a provider answered, as the caller's client received it: the
 * `HttpResponse` of `lunarlight-http`, the status, the headers in the order they arrived, and the
 * body, as bytes or text, or `null` where it was longer than the request reads.
 */
export type { HttpResponse };

/** The body of `response` as bytes, where it was read. */
export function bytesOf(response: HttpResponse): Uint8Array | null {
    return typeof response.body === 'string' ? utf8(response.body) : response.body;
}
