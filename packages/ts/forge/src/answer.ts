// What a forge answered: a body to read, or a refusal told by its kind.

import {
    type HttpResponse,
    rateLimitWait,
    rateLimited,
    succeeded,
} from '@nightworksio/lunarlight-http';

import { compact } from './compact.ts';
import { ForgeError, type Kind } from './error.ts';
import type { Forge } from './forge.ts';
import { bodyText, maybe, members, root, textIn } from './read.ts';

/** The most characters of what a forge said of a refusal that are kept: a sentence or two, and never a page. */
export const MOST_SAID = 512;

/**
 * The body of `response`, as text, where it answered what was asked, a success read whole.
 *
 * @throws {ForgeError} the refusal it is, or `too_long` where the body was longer than the request
 *   reads
 */
export function checked(forge: Forge, response: HttpResponse): string {
    if (!succeeded(response)) {
        throw refused(forge, response);
    }
    if (response.body === null) {
        throw new ForgeError('too_long');
    }
    return bodyText(response.body);
}

/**
 * The refusal `response` is, which did not succeed: the rate limit reached, with how long until
 * it resets where the forge said, by its `Retry-After` or else its reset; a token missing or
 * refused; one without the permission; or any other status. Each keeps what the forge said.
 */
export function refused(forge: Forge, response: HttpResponse): ForgeError {
    const { status } = response;
    const said = saidIn(response);
    if (limited(forge, response, said)) {
        return new ForgeError('rate_limited', { status, wait: rateLimitWait(response), said });
    }
    let kind: Kind = 'answered';
    if (status === 401) {
        kind = 'unauthorized';
    } else if (status === 403) {
        kind = 'forbidden';
    }
    return new ForgeError(kind, { status, said });
}

/**
 * Whether `response` says the forge's rate limit was reached: a `429` on every forge, and a `403`
 * asking to retry after a while, saying no request is left, or on GitHub saying in its message
 * that a rate limit was exceeded, as GitHub, GitHub Enterprise Server and GHE.com send their
 * primary and secondary limits. A `403` that says none of these is a token without the
 * permission.
 */
function limited(forge: Forge, response: HttpResponse, said: string | undefined): boolean {
    const told =
        forge === 'github' &&
        response.status === 403 &&
        said?.replace(/[A-Z]+/g, (capitals) => capitals.toLowerCase()).includes('rate limit') ===
            true;
    return rateLimited(response) || told;
}

/**
 * What `response`'s body says of the refusal, where it says anything: its `message`, or else its
 * `error`, as GitLab names an OAuth refusal; a message that is not a text, such as GitLab's fields
 * and what is wrong with each, written as its JSON.
 */
function saidIn(response: HttpResponse): string | undefined {
    if (response.body === null) {
        return undefined;
    }
    let written: string | undefined;
    try {
        const found = members(root(bodyText(response.body)), ['message', 'error']);
        const value = maybe(found, 'message') ?? maybe(found, 'error');
        if (value !== undefined) {
            written = value.kind === 'string' ? textIn(value) : compact(value);
        }
    } catch {
        // Whatever is not read as what the forge said is no words of its.
        return undefined;
    }
    if (written === undefined) {
        return undefined;
    }
    const kept = Array.from(written).slice(0, MOST_SAID).join('');
    return /^\p{White_Space}*$/u.test(kept) ? undefined : kept;
}
