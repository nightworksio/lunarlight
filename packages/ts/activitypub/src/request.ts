// A request made with the headers every one this package makes carries, and the headers a request
// carries, read: every value of one.
//
// Nothing here sends a request. A request reaches a host a stranger named, so send it through a
// client that reaches only public addresses.

import { lower } from '@nightworksio/lunarlight-bytes';
import { type Headers, type HttpRequest, httpRequest } from '@nightworksio/lunarlight-http';
import { SecretText } from '@nightworksio/lunarlight-secret';

/**
 * A request of `method` to `url`, with no body yet, carrying the header `named` with `value` and
 * then saying it is sent by `agent`, and reading at most `mostBytes` of the answer. It is made
 * through http's `httpRequest`, so an `agent` that cannot be written as one header, which would end
 * the header and add another, is a `HeaderError`, as it is in every language.
 */
export function identified(
    method: 'GET' | 'POST',
    url: string,
    [named, value]: readonly [string, string],
    agent: string,
    mostBytes: number,
): HttpRequest {
    return httpRequest({
        method,
        url: SecretText.of(url),
        headers: [
            [named, SecretText.of(value)],
            ['User-Agent', SecretText.of(agent)],
        ],
        mostBytes,
    });
}

/** Every value of the header `name`, in any case, in the order they were sent. */
export function all(headers: Headers, name: string): string[] {
    const wanted = lower(name);
    return headers.filter(([held]) => lower(held) === wanted).map(([, value]) => value);
}
