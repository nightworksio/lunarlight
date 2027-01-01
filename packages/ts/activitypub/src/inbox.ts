// What an inbox checks of a delivery before anything reads its body.
//
// A server signs a delivery by RFC 9421, with a `Signature-Input` and a `Signature` field, or by the
// draft RFC 9421 came of, with a `Signature` header alone, which every server still sends and
// reads. An inbox reads RFC 9421's where a delivery carries a `Signature-Input`, and the draft's
// where it does not. Either is made over the request's target, its host, the time it was made and,
// where it has a body, its digest: the `Digest` header of RFC 3230, or the `Content-Digest` of
// RFC 9530. An inbox takes a delivery as its sender's only where all of these hold:
//
// 1. the signature covers the request's target, its host and the time it was made, and a digest
//    where it has a body, so that it is for this method and path, on this server, now, and of this
//    body;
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
// Of RFC 9421's signatures, an inbox checks the first the delivery's `Signature-Input` names. It
// names its key in `keyid` and says when it was made in `created`, and the names an inbox demands,
// the draft's, stand for what RFC 9421 calls them: `(request-target)` for `@method` and
// `@target-uri`, or `@path` and, where the target has a query, `@query`; `host` for `@target-uri`
// or `@authority`; `date` and `(created)` for `created`; `(expires)` for `expires`; and any other
// name for the field it names. Its body is covered by `Content-Digest`, or by a `Digest` it covers
// in place of that.
//
// Within the window a delivery overheard holds once more, as it is, so an inbox that acts on each
// once remembers its `Verified.name`.
//
// A key that is kept from an earlier delivery may be used without fetching it again, as
// `Owned.kept` holds one. Where a delivery does not hold under a kept key, the actor may have
// changed its key since: fetch it again before the delivery is refused, unless it was fetched a
// moment ago.

import { type Bytes, lower, trimmedWhite, utf8 } from '@nightworksio/lunarlight-shared';
import type { Clock } from '@nightworksio/lunarlight-clock';
import { Parts } from '@nightworksio/lunarlight-crypto';
import { type Headers, type HttpRequest, headerValues } from '@nightworksio/lunarlight-http';

import { Activity } from './activity.ts';
import type { Owned } from './actor.ts';
import { BOUNDS, type Bounds, type Met, Presented, type Target, refusal } from './cavage.ts';
import { checkContentDigest, checkDigest } from './digest.ts';
import { ActivityPubError, refused } from './error.ts';
import { fetching } from './fetch.ts';
import type { KeyKind } from './keys.ts';
import * as message from './message.ts';
import * as messages from './messages.ts';
import * as signature from './signature.ts';
import { type Body, type Rules, bytesOf } from './read.ts';

/** The names every delivery's signature covers, beside a digest where it has a body. */
export const COVERED: readonly string[] = ['(request-target)', 'host', 'date'];

/** The most bytes of a `Digest` or a `Content-Digest` header read. */
export const MOST_DIGEST = 1024;

/** What a delivery's name is a digest of: this, and then what its key signed of it. @internal */
export const NAME = 'activitypub/delivery/1';

/** The name RFC 9421 gives the algorithm a key of each kind signs a delivery with, which its `alg` may name. */
const SIGNED_WITH: Readonly<Partial<Record<KeyKind, string>>> = {
    rsa: 'rsa-v1_5-sha256',
    ed25519: 'ed25519',
    ec_p256: 'ecdsa-p256-sha256',
    ec_p384: 'ecdsa-p384-sha384',
};

/** A signature that meets what an inbox demands, by the scheme it is written by. @internal */
export type Shown =
    | {
          readonly scheme: 'message';
          readonly presented: message.Presented;
          /** Its `keyid`, which an inbox demands. */
          readonly keyId: string;
      }
    | { readonly scheme: 'draft'; readonly met: Met };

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

    /**
     * The inbox, demanding that a signature covers `covered`, the draft's names in any case, in
     * place of {@link COVERED}, and a digest still where a delivery has a body. Where a delivery is
     * signed by RFC 9421, each stands for what that calls it, as the module says.
     */
    covering(covered: readonly string[]): Inbox {
        return new Inbox(
            this.#host,
            covered.map((name) => lower(name)),
            this.#window,
            this.#bounds,
        );
    }

    /**
     * The inbox, taking a delivery signed within `milliseconds` of now either way.
     *
     * @throws RangeError where `milliseconds` is no number, or one with no end: no time is outside
     * such a window, so a delivery kept for years would be taken.
     */
    within(milliseconds: number): Inbox {
        if (!Number.isFinite(milliseconds)) {
            throw new RangeError('a window is a length of time, which has an end');
        }
        return new Inbox(this.#host, this.#covered, Math.abs(milliseconds), this.#bounds);
    }

    /** The inbox, reading a `Signature` header within `bounds`, and each of RFC 9421's fields within its bytes. */
    bounded(bounds: Bounds): Inbox {
        return new Inbox(this.#host, this.#covered, this.#window, bounds);
    }

    /** The host it serves. */
    host(): string {
        return this.#host;
    }

    /** The delivery, signed as the inbox demands at the time `clock` tells, before any key is fetched. */
    async check(delivery: Delivery, clock: Clock): Promise<Signed> {
        const body = bytesOf(delivery.body);
        const bodied = body.length > 0;
        const request: Target = {
            method: delivery.method,
            target: `https://${this.#host}${delivery.path}`,
            headers: delivery.headers,
        };
        const now = clock.now().getTime();
        // Only a signature that meets the demands is verified, once its key is fetched.
        const shown: Shown =
            headerValues(delivery.headers, message.SIGNATURE_INPUT).length > 0
                ? this.#message(request, delivery.path.includes('?'), bodied, now / 1000)
                : this.#draft(request, bodied, now);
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
        const signed =
            shown.scheme === 'message'
                ? shown.presented.base(request)
                : shown.met.presented.signingString(request);
        return new Signed(shown, request, body, signed);
    }

    /** The draft's signature `request` carries, as it meets the inbox's demands at `now`, in milliseconds since 1970. */
    #draft(request: Target, bodied: boolean, now: number): Shown {
        const presented = Presented.find(request.headers, this.#bounds);
        // An HMAC is keyed by a secret both sides hold, and an actor publishes none.
        if (presented.algorithm === 'hmac-sha256') {
            throw refused('algorithm');
        }
        const covered = [...this.#covered];
        if (bodied) {
            // A body is covered through either digest: the one the signature covers is demanded,
            // and `Digest`, which every server sends, where it covers neither.
            covered.push(presented.covers('content-digest') ? 'content-digest' : 'digest');
        }
        return { scheme: 'draft', met: presented.meets(covered, this.#window, 0, request, now) };
    }

    /**
     * RFC 9421's signature `request` carries, the first its `Signature-Input` names, as it meets the
     * inbox's demands at `now`, in seconds since 1970; `query` says whether the target has a query.
     */
    #message(request: Target, query: boolean, bodied: boolean, now: number): Shown {
        const most = this.#bounds.most;
        // A field that names no signature, or that cannot be read, is refused for that as the
        // signature is looked for.
        const label = message.firstLabel(request.headers, most);
        const presented = message.Presented.find(request.headers, label, most);
        const alg = presented.input.alg();
        // An HMAC among them is keyed by a secret both sides hold, and an actor publishes none.
        if (alg !== undefined && !Object.values(SIGNED_WITH).includes(alg)) {
            throw refused('algorithm');
        }
        const { keyId } = presented;
        if (keyId === undefined) {
            throw refused('keyless');
        }
        const window = this.#window / 1000;
        // How long it lasts is the sender's to say, so long as it is taken within the window
        // either way of when it was made.
        presented.meets({ ...this.#demanded(presented.input, query, bodied), skew: window }, now);
        const created = presented.input.created();
        if (created !== undefined && now - created > window) {
            throw ActivityPubError.signature('lasting', signature.shownLasting());
        }
        return { scheme: 'message', presented, keyId };
    }

    /** What RFC 9421's signature `input` must cover, and say, for the draft's names the inbox demands. */
    #demanded(
        input: message.Input,
        query: boolean,
        bodied: boolean,
    ): Omit<message.Demands, 'skew'> {
        // The whole target holds its authority, its path and its query.
        const whole = input.covers({ name: '@target-uri' });
        const components: message.Component[] = [];
        let created = false;
        let expires = false;
        for (const name of this.#covered) {
            switch (lower(name)) {
                case '(request-target)':
                    components.push({ name: '@method' });
                    if (!whole) {
                        components.push({ name: '@path' });
                        if (query) {
                            components.push({ name: '@query' });
                        }
                    }
                    break;
                case 'host':
                    components.push({ name: whole ? '@target-uri' : '@authority' });
                    break;
                case 'date':
                case '(created)':
                    created = true;
                    break;
                case '(expires)':
                    expires = true;
                    break;
                default:
                    components.push({ name: lower(name) });
            }
        }
        if (bodied) {
            // A body is covered through either digest: a `Digest` where the signature covers that,
            // and `Content-Digest` is demanded of any other.
            const signs = input.covers({ name: 'digest' });
            components.push({ name: signs ? 'digest' : 'content-digest' });
        }
        return { components, created, expires };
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
     * The signature it carries, still to be checked: RFC 9421's or the draft's. Neither its bytes
     * nor its key's id tell this delivery from another. Whoever sees an ECDSA signature writes a
     * second one that holds as well, and nothing signs the id, which names another key as soon as
     * an actor lists one key twice. An inbox that refuses a delivery seen before keeps the
     * {@link Verified.name} of the one it verified.
     */
    readonly presented: Presented | message.Presented;
    readonly #shown: Shown;
    readonly #request: Target;
    readonly #body: Bytes;
    /** What its key signed: RFC 9421's signature base, or the draft's signing string. */
    readonly #signed: string;

    /** @internal */
    constructor(shown: Shown, request: Target, body: Bytes, signed: string) {
        this.presented = shown.scheme === 'message' ? shown.presented : shown.met.presented;
        this.#shown = shown;
        this.#request = request;
        this.#body = body;
        this.#signed = signed;
    }

    /** The id of the key it is signed with: RFC 9421's `keyid`, which an inbox demands, or the draft's `keyId`. */
    keyId(): string {
        const shown = this.#shown;
        return shown.scheme === 'message' ? shown.keyId : shown.met.presented.keyId;
    }

    /** The request for the document of the key it is signed with, as {@link fetching} makes it. */
    fetch(rules: Rules, agent: string): HttpRequest {
        return fetching(this.keyId(), rules, agent);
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
        const shown = this.#shown;
        if (shown.scheme === 'message') {
            // The algorithm it names, where it names one, is the key's.
            const alg = shown.presented.input.alg();
            if (alg !== undefined && alg !== SIGNED_WITH[kind]) {
                throw ActivityPubError.signature('algorithm', messages.signatureAlgorithm());
            }
            const base = shown.presented.base(this.#request);
            if (!(await owned.key.verifies(utf8(base), shown.presented.signature, 'fixed'))) {
                throw refused('forged');
            }
        } else {
            const named = shown.met.presented.algorithm;
            // A name that says the algorithm itself must say the key's.
            const agrees =
                named === undefined ||
                named === 'hs2019' ||
                (named === 'rsa-sha256' && kind === 'rsa') ||
                (named === 'ecdsa-sha256' && kind === 'ec_p256');
            if (!agrees) {
                throw ActivityPubError.signature('algorithm', messages.signatureAlgorithm());
            }
            await shown.met.verify(
                (bytes, signature) => owned.key.verifies(bytes, signature),
                this.#request,
            );
        }
        const activity = Activity.read(this.#body, rules);
        const own = activity.id === undefined || rules.ids.sameOrigin(activity.id, owned.actor);
        if (activity.actor !== owned.actor || !own) {
            throw refused('impersonated');
        }
        const name = new Parts('big_endian', NAME).part(this.#signed).digest().hex();
        return new Verified(owned.actor, activity, name);
    }
}

/** A delivery that passed every check: its sender, and its activity. */
export class Verified {
    /** The actor that sent it, which holds the key it is signed with. */
    readonly actor: string;
    readonly activity: Activity;
    /**
     * The delivery's name, by which an inbox knows one it has seen: a digest, in hexadecimal, of
     * what the sender signed and nothing else, RFC 9421's signature base or the draft's signing
     * string.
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
