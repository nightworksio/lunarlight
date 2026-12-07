// The requests this package writes and the answers it reads, as values: nothing here sends one,
// so the caller hands a request to its own client and the answer back.

import type { Secret, SecretText } from '@nightworksio/lunarlight-secret';
import { utf8 } from '@nightworksio/lunarlight-bytes';
import type { HttpResponse } from '@nightworksio/lunarlight-http';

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
 * What a token endpoint or a provider answered, as the caller's client received it: the
 * `HttpResponse` of `lunarlight-http`, the status, the headers in the order they arrived, and the
 * body, as bytes or text, or `null` where it was longer than the request reads.
 */
export type { HttpResponse };

/** The body of `response` as bytes, where it was read. */
export function bytesOf(response: HttpResponse): Uint8Array | null {
    return typeof response.body === 'string' ? utf8(response.body) : response.body;
}
