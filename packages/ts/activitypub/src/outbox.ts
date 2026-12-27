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
import { lossy, utf8 } from '@nightworksio/lunarlight-bytes';
import {
    type HttpRequest,
    type HttpResponse,
    exposedBody,
    headerIn,
    replacing,
    retryAfterOf,
    succeeded,
} from '@nightworksio/lunarlight-http';
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';

import { type Named, type Target, header, signed, signingString } from './cavage.ts';
import { written } from './date.ts';
import { digestField } from './digest.ts';
import { refused } from './error.ts';
import { type Ids, parsed } from './id.ts';
import { type Signing, algorithmOf, sign as signedBy } from './keys.ts';
import { ACTIVITY_JSON } from './media.ts';
import type { Body } from './read.ts';
import { identified } from './request.ts';

/** The most bytes of an inbox's answer read: only its status and its headers are used. */
export const MOST_ANSWER_BYTES = 65_536;

/**
 * The request delivering `activity`, an activity's JSON, to `inbox`, saying it is sent by `agent`,
 * still to be {@link sign}ed. An `inbox` that is no id `ids` take is refused as `bad_id`, so that
 * nothing is delivered to an inbox a follower's document could not have named. The request holds
 * its body as text, so bytes of it that are not UTF-8 are sent as U+FFFD, which no server reads as
 * JSON either. An `agent` that cannot be written as one header is http's `HeaderError`.
 */
export function delivery(inbox: string, activity: Body, ids: Ids, agent: string): HttpRequest {
    if (ids.origin(inbox) === undefined) {
        throw refused('bad_id');
    }
    const media = ['Content-Type', ACTIVITY_JSON] as const;
    return identified('POST', inbox, media, agent, MOST_ANSWER_BYTES).with({
        body: typeof activity === 'string' ? activity : lossy(activity),
    });
}

/**
 * `request` signed by `key`, whose id is `keyId`, dated the time `clock` tells: with its `Date`,
 * with the `Digest` of its body where it has one, and with its `Signature` over its target, its
 * host, its date, and its digest and its `Content-Type` where it has a body.
 *
 * A `GET` is signed the same way, over its target, its host and its date, as a server that answers
 * only signed fetches asks. A request whose URL is not one an id may be, with plain HTTP and a
 * port taken, is refused as `bad_id`, and then a key of a kind no delivery is signed with, as
 * `algorithm`.
 */
export async function sign(
    request: HttpRequest,
    keyId: string,
    key: Signing,
    clock: Clock,
): Promise<HttpRequest> {
    const now = clock.now();
    const url = parsed(request.url.expose());
    if (url === undefined || url.host === '') {
        throw refused('bad_id');
    }
    // A key of a kind no delivery is signed with is refused before anything is written.
    const name: Named = algorithmOf(key.kind) === 'RsaPkcs1Sha256' ? 'rsa-sha256' : 'hs2019';
    let dated = replacing(request, 'Date', SecretText.of(written(now)));
    const covered = ['(request-target)', 'host', 'date'];
    // A body is digested as the bytes it is sent as: a text as its UTF-8, bytes as they are.
    const sent = exposedBody(dated);
    const body = typeof sent === 'string' ? utf8(sent) : sent;
    if (body !== undefined && body.length > 0) {
        dated = replacing(dated, 'Digest', SecretText.of(await digestField('sha-256', body)));
        covered.push('digest');
        if (headerIn(dated, 'content-type') !== undefined) {
            covered.push('content-type');
        }
    }
    const target: Target = {
        method: dated.method,
        target: url.href,
        headers: replacing(dated, 'Host', SecretText.of(url.host)).headers.map(
            ([name, value]) => [name, value.expose()] as const,
        ),
    };
    // A header that cannot be written is found before anything is signed.
    const begun = header(keyId, name, covered);
    const signature = await signedBy(key, signingString(covered, name, target));
    return replacing(dated, 'Signature', SecretText.of(Secret.of(signed(begun, signature))));
}

/** What an inbox's answer to a delivery means. */
export type Outcome =
    /** It took the activity. */
    | { readonly kind: 'delivered' }
    /** The inbox is gone for good: nothing will ever take an activity there, so its follower can be let go. */
    | { readonly kind: 'gone' }
    /**
     * It could not take the activity now: deliver it again later, after the wait it names where it
     * names one, in nanoseconds, as http's `retryAfterOf` reads it.
     */
    | { readonly kind: 'later'; readonly retryAfter: bigint | undefined }
    /** It refused the activity, and delivering it again changes nothing. */
    | { readonly kind: 'refused'; readonly status: number };

/**
 * What `response`, an inbox's answer to a delivery, means: a success is delivered, `410` gone, a
 * timeout, a rate limit or a server's fault to be tried again, and any other status refused.
 */
export function outcome(response: HttpResponse): Outcome {
    const status = response.status;
    if (succeeded(response)) {
        return { kind: 'delivered' };
    }
    if (status === 410) {
        return { kind: 'gone' };
    }
    if ([408, 425, 429].includes(status) || (status >= 500 && status <= 599)) {
        return { kind: 'later', retryAfter: retryAfterOf(response) };
    }
    return { kind: 'refused', status };
}
