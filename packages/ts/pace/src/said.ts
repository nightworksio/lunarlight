// What an answer says of the service: the one reading a Retry and a Breaking both take theirs from.

import {
    type HttpResponse,
    rateLimitWait,
    rateLimited,
    retryAfterOf,
} from '@nightworksio/lunarlight-http';

import type { Hint } from './hint.ts';

/**
 * What an answer says, as {@link heard} reads it: refused for the rate limit, naming its wait in
 * nanoseconds or not, and whether a hint read the refusal in its body; a failure that may pass,
 * naming its wait or not; a `403` that refuses the credential, which no wait cures; or any other
 * answer. A service that refuses in its body names no reset, so a refusal it names no wait for is
 * backed off, where one its status says is not asked again.
 */
export type Said =
    | { readonly kind: 'limited'; readonly wait: bigint | undefined; readonly inBody: boolean }
    | { readonly kind: 'failing'; readonly wait: bigint | undefined }
    | { readonly kind: 'forbidden' }
    | { readonly kind: 'answered' };

/**
 * What `response` says, reading a refusal for the rate limit and the wait it names from its body
 * through `hints`, and when its rate limit resets where `reset` says to.
 *
 * A refusal for the rate limit is any answer a hint reads as one, a `429`, a `403` that the http
 * package reads as one, naming a wait or no requests left, and a `403` whose wait a hint reads. It
 * names its wait as the first of the hints that reads one, its `Retry-After`, or, where `reset`,
 * when the limit resets. Any other `403` refuses the credential. A failure of the server's own, any
 * of the 500s but `501`, which says the server does not do what was asked, and a `408`, the server
 * giving up a request that was slow to arrive, may pass, and name their wait as a hint or their
 * `Retry-After` does.
 */
export function heard(response: HttpResponse, hints: readonly Hint[], reset: boolean): Said {
    const hinted = hintedWait(response, hints);
    const limited = (inBody: boolean): Said => ({
        kind: 'limited',
        wait: hinted ?? (reset ? rateLimitWait(response) : retryAfterOf(response)),
        inBody,
    });
    if (hints.some((hint) => hint.limits(response))) {
        return limited(true);
    }
    if (rateLimited(response)) {
        return limited(false);
    }
    const { status } = response;
    if (status === 403) {
        return hinted === undefined
            ? { kind: 'forbidden' }
            : { kind: 'limited', wait: hinted, inBody: false };
    }
    return failing(status)
        ? { kind: 'failing', wait: hinted ?? retryAfterOf(response) }
        : { kind: 'answered' };
}

/** The wait the first of `hints` that reads one reads in `response`'s body, in nanoseconds. */
function hintedWait(response: HttpResponse, hints: readonly Hint[]): bigint | undefined {
    for (const hint of hints) {
        const read = hint.read(response);
        if (read !== undefined) {
            return read;
        }
    }
    return undefined;
}

/**
 * Whether `status` is a failure that may pass: any of the 500s but `501`, which says the server does
 * not do what was asked, and a `408`.
 */
function failing(status: number): boolean {
    return status === 408 || (status >= 500 && status < 600 && status !== 501);
}
