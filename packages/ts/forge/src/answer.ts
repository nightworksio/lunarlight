// What a forge answered: a body to read, or a refusal told by its kind.

import { lower } from '@nightworksio/lunarlight-shared';
import {
    type HttpResponse,
    rateLimitWait,
    rateLimited,
    succeeded,
} from '@nightworksio/lunarlight-http';
import type { Node } from '@nightworksio/lunarlight-json';

import { excerpt } from '@nightworksio/lunarlight-secret';

import { compact } from './compact.ts';
import { ForgeError, type Kind } from './error.ts';
import type { Forge } from './forge.ts';
import { bodyText, maybe, members, root, textIn } from './read.ts';

/** The most characters of what a forge said of a refusal that are kept: a sentence or two, and never a page. */
export const MOST_SAID = 512;

/**
 * The body of `response`, as text, where it answered what was asked, a success read whole.
 *
 * @throws {ForgeError} the refusal it is, or `too_long` where the body was longer than was read,
 *   naming the limit that held
 */
export function checked(forge: Forge, response: HttpResponse): string {
    return bodyText(checkedBody(forge, response));
}

/**
 * The body of `response`, as it was handed over, where it answered what was asked: for bytes that
 * are not text, as a file's are.
 *
 * @throws {ForgeError} as {@link checked} does
 */
export function checkedBody(forge: Forge, response: HttpResponse): Uint8Array | string {
    if (!succeeded(response)) {
        throw refused(forge, response);
    }
    if (response.body === null) {
        throw new ForgeError('too_long', { mostBytes: response.mostBytes });
    }
    return response.body;
}

/**
 * The body of `response` to a write that is compared with what the branch holds, where it
 * succeeded.
 *
 * A conflict is told by each forge's own statuses: `409` and `412` on every forge; `422` on GitHub
 * and Forgejo, which GitHub answers a file made where one is, or a branch moved on from the head a
 * commit was made on, and Forgejo a sha that is not the file's; and `400` on GitLab, which it
 * answers a file made where one is or changed since the commit named, and on Forgejo, which
 * answers it a file removed at another sha. A `404` is what the write names not there.
 *
 * @throws {ForgeError} `conflict` and `missing` as above, and as {@link checked} throws otherwise
 */
export function written(forge: Forge, response: HttpResponse): string {
    const { status } = response;
    let kind: Kind | undefined;
    if (
        status === 409 ||
        status === 412 ||
        (status === 422 && forge !== 'gitlab') ||
        (status === 400 && forge !== 'github')
    ) {
        kind = 'conflict';
    } else if (status === 404) {
        kind = 'missing';
    }
    if (kind === undefined) {
        return checked(forge, response);
    }
    throw new ForgeError(kind, { status, answered: saidIn(response) });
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
        return new ForgeError('rate_limited', {
            status,
            retryAfter: rateLimitWait(response),
            answered: said,
        });
    }
    let kind: Kind = 'answered';
    if (status === 401) {
        kind = 'unauthorized';
    } else if (status === 403) {
        kind = 'forbidden';
    }
    return new ForgeError(kind, { status, answered: said });
}

/**
 * Whether `response` says the forge's rate limit was reached: a `429` on every forge, and a `403`
 * asking to retry after a while, saying no request is left, or on GitHub saying in its message
 * that a rate limit was exceeded, as GitHub, GitHub Enterprise Server and GHE.com send their
 * primary and secondary limits. A `403` that says none of these is a token without the
 * permission.
 */
function limited(forge: Forge, response: HttpResponse, said: string | undefined): boolean {
    const told = response.status === 403 && said !== undefined && tellsLimit(forge, said);
    return rateLimited(response) || told;
}

/** What GitHub's message says where a rate limit was exceeded, in lower case. */
const LIMIT_TOLD = 'rate limit';

/**
 * Whether `said`, what `forge` said of a refusal, says that a rate limit was exceeded: on GitHub
 * alone, whose messages of its primary and secondary limits do, in any case.
 */
export function tellsLimit(forge: Forge, said: string): boolean {
    return forge === 'github' && lower(said).includes(LIMIT_TOLD);
}

/**
 * The rate limit reached, which the forge wrote in a body it answered beside `response`'s status, a
 * success's, saying `text`: `rate_limited`, what it said kept as a refusal's is, with how long until
 * the limit resets where the forge said, by its `Retry-After` or else its reset.
 */
export function limitedInBody(response: HttpResponse, text: string): ForgeError {
    return new ForgeError('rate_limited', {
        status: response.status,
        retryAfter: rateLimitWait(response),
        answered: kept(text),
    });
}

/**
 * What `response`'s body says of the refusal, where it says anything: its `message`, or else its
 * `error`, as GitLab names an OAuth refusal; a message that is not a text, such as GitLab's fields
 * and what is wrong with each, written as its JSON. At most {@link MOST_SAID} characters of it are
 * kept, withheld before they are cut.
 *
 * @internal
 */
export function saidIn(response: HttpResponse): string | undefined {
    if (response.body === null) {
        return undefined;
    }
    // What says nothing is the empty text, which is kept as nothing.
    let words: string;
    try {
        const found = members(root(bodyText(response.body)));
        const [message, error] = [maybe(found, 'message'), maybe(found, 'error')];
        const value = message ?? error;
        words = value === undefined ? '' : wordsOf(value);
    } catch {
        // Whatever is not read as what the forge said is no words of its.
        return undefined;
    }
    return kept(words);
}

/** What `value` says: a string its text, and anything else written as compact JSON. */
function wordsOf(value: Node): string {
    return value.kind === 'string' ? textIn(value) : compact(value);
}

/**
 * At most {@link MOST_SAID} characters of `text`, withheld before they are cut, where it says
 * anything.
 *
 * @internal
 */
export function kept(text: string): string | undefined {
    const cut = excerpt(text, MOST_SAID);
    return /^\p{White_Space}*$/u.test(cut) ? undefined : cut;
}

/**
 * A refusal the forge wrote in a body it answered beside `status`, a success's, saying `text`:
 * `declined`, what it said kept as a refusal's is.
 */
export function declined(status: number, text: string): ForgeError {
    return new ForgeError('declined', { status, answered: kept(text) });
}
