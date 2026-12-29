// What an inbox checks of a delivery before anything reads its body.
//
// Every server signs a delivery with the `Signature` header of the draft RFC 9421 came of, over its
// target, its `Host`, its `Date` and, where it has a body, its digest: the `Digest` header of
// RFC 3230, or the `Content-Digest` of RFC 9530. An inbox takes a delivery as its sender's only
// where all of these hold:
//
// 1. the signature covers the request's target, its `Host` and its `Date`, and a digest where it
//    has a body, so that it is for this method and path, on this server, now, and of this body;
// 2. it was signed within the window either side of the inbox's clock, so that a delivery
//    overheard cannot be sent again later;
// 3. its `Host` is the host the inbox serves, as the inbox knows itself and not as the sender says;
// 4. each digest it carries names its body;
// 5. the key it names is fetched from the key's document, and is held by the actor whose document
//    lists it;
// 6. the signature is that key's;
// 7. the activity names that actor as its own, and has its own id, where it has one, on that
//    actor's origin.
//
// `Inbox.check` holds the first four, with no fetch, so a delivery that fails them costs nothing
// more; it answers the `Signed` delivery, which names the key to fetch, and once the key is known,
// `Signed.verify` holds the rest.
//
// Within the window a delivery overheard holds once more, as it is, so an inbox that acts on each
// once remembers its `Verified.name`.
//
// A key that is kept from an earlier delivery may be used without fetching it again, as
// `Owned.kept` holds one. Where a delivery does not hold under a kept key, the actor may have
// changed its key since: fetch it again before the delivery is refused, unless it was fetched a
// moment ago.

import { type Bytes, lower, trimmedWhite } from '@nightworksio/lunarlight-bytes';
import type { Clock } from '@nightworksio/lunarlight-clock';
import { Parts } from '@nightworksio/lunarlight-crypto';
import { type Headers, type HttpRequest, headerValues } from '@nightworksio/lunarlight-http';

import { Activity } from './activity.ts';
import type { Owned } from './actor.ts';
import { BOUNDS, type Bounds, type Met, Presented, type Target, refusal } from './cavage.ts';
import { checkContentDigest, checkDigest } from './digest.ts';
import { ActivityPubError, refused } from './error.ts';
import { fetch } from './fetch.ts';
import * as messages from './messages.ts';
import * as signature from './signature.ts';
import { type Body, type Rules, bytesOf } from './read.ts';

/** The names every delivery's signature covers, beside a digest where it has a body. */
export const COVERED: readonly string[] = ['(request-target)', 'host', 'date'];

/** The most bytes of a `Digest` or a `Content-Digest` header read. */
export const MOST_DIGEST = 1024;

/** What a delivery's name is a digest of: this, and then its signing string. @internal */
export const NAME = 'activitypub/delivery/1';

/** A delivery to an inbox, as it was received: its method and its path and query as they were sent, its headers, and its body before anything reads it. */
export interface Delivery {
    readonly method: string;
    readonly path: string;
    readonly headers: Headers;
    readonly body: Body;
}

/** An inbox, and what it demands of a delivery. */
export class Inbox {
    readonly #host: string;
    readonly #covered: readonly string[];
    readonly #window: number;
    readonly #bounds: Bounds;

    /**
     * The inbox of the server that serves `host`, its name and any port, as a delivery's `Host`
     * names it. It demands that a signature covers {@link COVERED}, and a digest where a delivery
     * has a body; that it was signed within five minutes of now either way; and reads a `Signature`
     * header within 8192 bytes, covering 16 names.
     */
    constructor(
        host: string,
        covered: readonly string[] = COVERED,
        window = 300_000,
        bounds: Bounds = BOUNDS,
    ) {
        this.#host = host;
        this.#covered = covered;
        this.#window = window;
        this.#bounds = bounds;
    }

    /** The inbox, demanding that a signature covers `covered`, names in any case, in place of {@link COVERED}, and a digest still where a delivery has a body. */
    covering(covered: readonly string[]): Inbox {
        return new Inbox(
            this.#host,
            covered.map((name) => lower(name)),
            this.#window,
            this.#bounds,
        );
    }

    /** The inbox, taking a delivery signed within `milliseconds` of now either way. */
    within(milliseconds: number): Inbox {
        return new Inbox(this.#host, this.#covered, Math.abs(milliseconds), this.#bounds);
    }

    /** The inbox, reading a `Signature` header within `bounds`. */
    bounded(bounds: Bounds): Inbox {
        return new Inbox(this.#host, this.#covered, this.#window, bounds);
    }

    /** The host it serves. */
    host(): string {
        return this.#host;
    }

    /** The delivery, signed as the inbox demands at the time `clock` tells, before any key is fetched. */
    async check(delivery: Delivery, clock: Clock): Promise<Signed> {
        const presented = Presented.find(delivery.headers, this.#bounds);
        // An HMAC is keyed by a secret both sides hold, and an actor publishes none.
        if (presented.algorithm === 'hmac-sha256') {
            throw refused('algorithm');
        }
        const body = bytesOf(delivery.body);
        const bodied = body.length > 0;
        const covered = [...this.#covered];
        if (bodied) {
            // A body is covered through either digest: the one the signature covers is demanded,
            // and `Digest`, which every server sends, where it covers neither.
            covered.push(presented.covers('content-digest') ? 'content-digest' : 'digest');
        }
        const request: Target = {
            method: delivery.method,
            target: `https://${this.#host}${delivery.path}`,
            headers: delivery.headers,
        };
        // Only a signature that meets the demands is verified, once its key is fetched.
        const met = presented.meets(covered, this.#window, 0, request, clock.now().getTime());
        const [host] = headerValues(delivery.headers, 'host');
        if (host === undefined) {
            throw refusal('missing', signature.draftMissing('host'));
        }
        if (lower(trimmedWhite(host)) !== lower(this.#host)) {
            throw refused('misdirected');
        }
        if (bodied) {
            await digested(delivery.headers, body);
        }
        // Every value it covers is there and on one line, so no key is fetched for a delivery
        // that cannot hold.
        presented.signingString(request);
        return new Signed(met, request, body);
    }
}

/**
 * Nothing where every digest `headers` carry names `body`, the one the signature does not cover
 * too: a reader that trusts the other field would take another body for the one that was signed.
 * A body's signature covers one of them, so a delivery that carries neither is refused as missing
 * what its signature covers.
 */
async function digested(headers: Headers, body: Bytes): Promise<void> {
    for (const [name, check] of [
        ['digest', checkDigest],
        ['content-digest', checkContentDigest],
    ] as const) {
        const lines = headerValues(headers, name);
        if (lines.length > 0) {
            const wrong = await check(lines.join(', '), body, MOST_DIGEST);
            if (wrong !== undefined) {
                throw ActivityPubError.digest(wrong);
            }
        }
    }
}

/** A delivery that is signed as its inbox demands, whose key is still to be fetched and its signature checked. */
export class Signed {
    /**
     * The signature it carries, still to be checked. Neither its bytes nor its key's id tell this
     * delivery from another. Whoever sees an ECDSA signature writes a second one that holds as
     * well, and nothing signs the id, which names another key as soon as an actor lists one key
     * twice. An inbox that refuses a delivery seen before keeps the {@link Verified.name} of the one
     * it verified.
     */
    readonly presented: Presented;
    readonly #met: Met;
    readonly #request: Target;
    readonly #body: Bytes;

    constructor(met: Met, request: Target, body: Bytes) {
        this.presented = met.presented;
        this.#met = met;
        this.#request = request;
        this.#body = body;
    }

    /** The id of the key it is signed with. */
    keyId(): string {
        return this.presented.keyId;
    }

    /** The request for the document of the key it is signed with, as {@link fetch} makes it. */
    fetch(rules: Rules, agent: string): HttpRequest {
        return fetch(this.keyId(), rules, agent);
    }

    /**
     * The delivery's sender, where its signature is `owned`'s key's and its activity, read within
     * `rules`, names that key's owner as its actor, with its own id, where it has one, on that
     * actor's origin.
     */
    async verify(owned: Owned, rules: Rules): Promise<Verified> {
        if (owned.keyId !== this.keyId()) {
            throw refused('misnamed');
        }
        const kind = owned.key.kind();
        const named = this.presented.algorithm;
        // A name that says the algorithm itself must say the key's.
        const agrees =
            named === undefined ||
            named === 'hs2019' ||
            (named === 'rsa-sha256' && kind === 'rsa') ||
            (named === 'ecdsa-sha256' && kind === 'ec_p256');
        if (!agrees) {
            throw ActivityPubError.signature('algorithm', messages.signatureAlgorithm());
        }
        await this.#met.verify(
            (message, signature) => owned.key.verifies(message, signature),
            this.#request,
        );
        const activity = Activity.read(this.#body, rules);
        const own = activity.id === undefined || rules.ids.sameOrigin(activity.id, owned.actor);
        if (activity.actor !== owned.actor || !own) {
            throw refused('impersonated');
        }
        const string = this.presented.signingString(this.#request);
        const name = new Parts('big_endian', NAME).part(string).digest().hex();
        return new Verified(owned.actor, activity, name);
    }
}

/** A delivery that passed every check: its sender, and its activity. */
export class Verified {
    /** The actor that sent it, which holds the key it is signed with. */
    readonly actor: string;
    readonly activity: Activity;
    /**
     * The delivery's name, by which an inbox knows one it has seen: a digest, in hexadecimal, of the
     * signing string, which is what the sender signed and nothing else.
     *
     * So one delivery has one name, whatever of it is changed that its signature still holds for:
     * the signature itself, the id or the algorithm its header gives, or a header it does not cover.
     * Two that differ in what is signed, their target, their date or their body, have two. A sender
     * that tries again signs anew, and the activity's own `id` is what the two have in common.
     *
     * The actor is no part of it, and need not be: the signature covers a digest of the body, the
     * body names one actor, and that actor holds the key.
     *
     * Keep it for twice the inbox's window ({@link Inbox.within}) from when the delivery came, ten
     * minutes where nothing else is set. A signature is taken until the window after the moment it
     * says, which may itself lie as far ahead. Write it where nothing is there yet, in one step,
     * and act on the delivery where that was the first: of two copies that arrive together, a read
     * and then a write lets both by.
     */
    readonly name: string;

    constructor(actor: string, activity: Activity, name: string) {
        this.actor = actor;
        this.activity = activity;
        this.name = name;
    }
}
