// An activity delivered to an inbox, as a signed request, and what the inbox's answer means.
//
// A delivery is signed as every server's inbox checks one: the `Signature` header of the draft
// RFC 9421 came of, over the request's target, its `Host`, its `Date`, its `Digest` and its
// `Content-Type`. An RSA key names its algorithm `rsa-sha256`, which every server reads; any other
// key names `hs2019`, which leaves the algorithm to what the inbox knows of the key.
//
// The `Host` a signature covers is the authority of the request's URL, so the request is sent
// without one and the client writes it from the URL, as every client does.

import type { Clock } from '@nightworksio/lunarlight-clock';

import { type Named, type Target, header, signingString } from './cavage.ts';
import { httpDate, written } from './date.ts';
import { digestField } from './digest.ts';
import { refused } from './error.ts';
import { type Ids, authorityOf } from './id.ts';
import { type Signing, sign as signed } from './keys.ts';
import { ACTIVITY_JSON } from './media.ts';
import { type Body, bytesOf } from './read.ts';
import { Request, type Response, all, succeeded, trim } from './request.ts';
import { canonical } from './url.ts';

/** The most bytes of an inbox's answer read: only its status and its headers are used. */
export const MOST_ANSWER = 65_536;

/**
 * The request delivering `activity`, an activity's JSON, to `inbox`, saying it is sent by `agent`,
 * still to be {@link sign}ed. An `inbox` that is no id `ids` take is refused as `bad_id`, so that
 * nothing is delivered to an inbox a follower's document could not have named.
 */
export function delivery(inbox: string, activity: Body, ids: Ids, agent: string): Request {
    if (ids.origin(inbox) === undefined) {
        throw refused('bad_id');
    }
    return new Request(
        'POST',
        inbox,
        [
            ['Content-Type', ACTIVITY_JSON],
            ['User-Agent', agent],
        ],
        bytesOf(activity),
        MOST_ANSWER,
    );
}

/**
 * `request` signed by `key`, whose id is `keyId`, dated the time `clock` tells: with its `Date`,
 * with the `Digest` of its body where it has one, and with its `Signature` over its target, its
 * host, its date, and its digest and its `Content-Type` where it has a body.
 *
 * A `GET` is signed the same way, over its target, its host and its date, as a server that answers
 * only signed fetches asks. A request whose URL is not one an id may be, with plain HTTP and a
 * port taken, is refused as `bad_id`.
 */
export async function sign(
    request: Request,
    keyId: string,
    key: Signing,
    clock: Clock,
): Promise<Request> {
    const now = clock.now();
    const split = canonical(request.url, true, true);
    if (split === undefined) {
        throw refused('bad_id');
    }
    const name: Named = key.kind === 'rsa' ? 'rsa-sha256' : 'hs2019';
    let dated = request.replacing('Date', written(now));
    const covered = ['(request-target)', 'host', 'date'];
    if (dated.body.length > 0) {
        dated = dated.replacing('Digest', await digestField('sha-256', dated.body));
        covered.push('digest');
        if (dated.header('content-type') !== undefined) {
            covered.push('content-type');
        }
    }
    const target: Target = {
        method: dated.method,
        target: dated.url,
        headers: dated.replacing('Host', authorityOf(split)).headers,
    };
    // A header that cannot be written is found before anything is signed.
    header(keyId, name, covered, new Uint8Array());
    const signature = await signed(key, signingString(covered, name, target));
    return dated.replacing('Signature', header(keyId, name, covered, signature));
}

/** What an inbox's answer to a delivery means. */
export type Outcome =
    /** It took the activity. */
    | { readonly kind: 'delivered' }
    /** The inbox is gone for good: nothing will ever take an activity there, so its follower can be let go. */
    | { readonly kind: 'gone' }
    /** It could not take the activity now: deliver it again later, after the wait in seconds it names where it names one. */
    | { readonly kind: 'later'; readonly after: number | undefined }
    /** It refused the activity, and delivering it again changes nothing. */
    | { readonly kind: 'refused'; readonly status: number };

/**
 * What `response`, an inbox's answer to a delivery, means: a success is delivered, `410` gone, a
 * timeout, a rate limit or a server's fault to be tried again, and any other status refused.
 */
export function outcome(response: Response): Outcome {
    const status = response.status;
    if (succeeded(status)) {
        return { kind: 'delivered' };
    }
    if (status === 410) {
        return { kind: 'gone' };
    }
    if ([408, 425, 429].includes(status) || (status >= 500 && status <= 599)) {
        return { kind: 'later', after: retryAfter(response) };
    }
    return { kind: 'refused', status };
}

/** The longest `Retry-After` read as a number of seconds. */
const MOST_SECONDS = 64;

/**
 * How many seconds the `Retry-After` of `response` asks to wait: the seconds it names, decimal
 * digits with a fraction where a service writes one, or the time from the response's `Date` to the
 * date it names, where that is not before it.
 */
export function retryAfter(response: Response): number | undefined {
    const [value] = all(response.headers, 'retry-after');
    if (value === undefined) {
        return undefined;
    }
    const after = trim(value);
    const seconds = after.replace(/^[ \t]+|[ \t]+$/g, '');
    if (/^\d+(?:\.\d+)?$/.test(seconds)) {
        // A wait past what a duration holds is no wait.
        const wait = Number(seconds);
        return seconds.length <= MOST_SECONDS && wait < 2 ** 64 ? wait : undefined;
    }
    const [sent] = all(response.headers, 'date');
    const from = sent === undefined ? undefined : httpDate(sent);
    const at = httpDate(after);
    return from === undefined || at === undefined || at < from ? undefined : (at - from) / 1000;
}
