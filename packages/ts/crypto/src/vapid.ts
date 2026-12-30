// How an application server names itself to a push service (RFC 8292), as the Rust crate's
// `crypto::vapid` does: its key on P-256, the contact and claims a token holds, the token signed
// through the implementation of the ports a caller hands over, and the `Authorization` value that
// carries it.
//
// Without it a push service takes a push from anyone who holds the endpoint; with it, a
// subscription made with one application server's key takes pushes from that server alone.

import { type Bytes, longerThan, secondInDate, utf8 } from '@nightworksio/lunarlight-shared';
import { HoldsSecret, Secret, SecretBytes, SecretText } from '@nightworksio/lunarlight-secret';
import { base64url, fromBase64url } from '@nightworksio/lunarlight-encoding';
import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';
import { curveLength } from './algorithm.ts';
import { KeyError } from './error.ts';
import { type Sign, sign } from './jws.ts';
import { JwtClaims } from './jwt.ts';
import { PrivateKey } from './private.ts';
import { PublicKey } from './public.ts';

/** The longest a token may last, in seconds, which RFC 8292 sets at a day. */
export const MOST_LIFETIME: number = 24 * 3600;

/** How long a token lasts unless asked otherwise, in seconds: half a day, well inside the most. */
export const LIFETIME: number = 12 * 3600;

/** The most bytes a contact may have, far past any real address. */
export const MOST_SUBJECT_BYTES = 512;

/** The most bytes a push service's origin may have, far past any real one. */
export const MOST_AUDIENCE_BYTES = 512;

/** The header of every token: a JWT signed with ES256, the one algorithm RFC 8292 names. */
export const HEADER = '{"typ":"JWT","alg":"ES256"}';

const MAILTO = 'mailto:';
const HTTPS = 'https://';

/** A text of letters, digits and the characters a URI holds unencoded, and nothing else. */
const UNENCODED = /^[A-Za-z0-9\-._~:/?#[\]@!$&'()*+,;=%]*$/u;

/** Why a VAPID key, contact or token was refused, by its name in every language. */
export type VapidReason = 'curve' | 'unpaired' | 'subject' | 'audience' | 'lifetime';

/** What each refusal means. */
const SAID: Readonly<Record<VapidReason, () => Message>> = {
    curve: () => messages.vapidCurve(),
    unpaired: () => messages.vapidUnpaired(),
    subject: () => messages.vapidSubject(MOST_SUBJECT_BYTES),
    audience: () => messages.vapidAudience(MOST_AUDIENCE_BYTES),
    lifetime: () => messages.vapidLifetime(MOST_LIFETIME / 3600),
};

/** A VAPID key, contact or token that is refused, and why. A value that is wrong, so a `TypeError`. */
export class VapidError extends TypeError implements Says {
    override readonly name = 'VapidError';
    /** Why, by the name a vector expects. */
    readonly kind: VapidReason;
    /** What it says, in no language. */
    readonly said: Said;

    constructor(kind: VapidReason) {
        const message = SAID[kind]();
        super(message.english);
        this.kind = kind;
        this.said = message.said;
    }
}

/**
 * A secret of its own holding `key`'s DER, named and bound as the key is, the copy it was made
 * from wiped.
 */
function heldOf(key: PrivateKey): SecretBytes {
    const der = key.exposePkcs8();
    try {
        const held = new SecretBytes(der, key.name());
        const bound = key.bound();
        return bound === undefined ? held : held.boundTo(bound);
    } finally {
        der.fill(0);
    }
}

/**
 * An application server's VAPID key: a private key on P-256 and the public point it carries.
 *
 * The public half is what a browser subscribes with, as the `applicationServerKey` of
 * `pushManager.subscribe`, and what each request names as `k`, so a key without it is no VAPID key.
 * It is read from the key itself, never worked out here, and the implementation that signs checks
 * the two halves are one pair. Its string, its JSON and what Node's inspector prints are the
 * redaction of the private key's secret.
 */
export class VapidKey extends HoldsSecret {
    readonly #private: PrivateKey;
    readonly #public: PublicKey;
    readonly #written: string;

    private constructor(key: PrivateKey, point: Bytes) {
        super(heldOf(key));
        this.#private = key;
        this.#public = PublicKey.ec('P-256', point);
        this.#written = base64url(point);
    }

    /**
     * The key whose private half is `key`, which carries its public point: a JWK, PEM or PKCS#8
     * written with it, as most tools write a key they made. It throws a {@link VapidError} of
     * `curve` where it is not on P-256, and of `unpaired` where it carries no public point.
     */
    static of(key: PrivateKey): VapidKey {
        if (key.kind() !== 'ec_p256') {
            throw new VapidError('curve');
        }
        return new VapidKey(key, key.ecPoint() ?? unpaired());
    }

    /**
     * The key of the pair a Web Push library hands out: the public point and the private scalar,
     * each in base64url, the scalar a secret. The pair is written into PKCS#8 with its point, so
     * that the implementation that signs refuses halves that are not one key's. It throws a
     * `KeyError` of `encoding` where either is not base64url, of `unsupported` where the point is
     * compressed, and of `invalid` where the point or the scalar is not as long as one on P-256; a
     * refusal of the scalar names its secret.
     */
    static fromBase64url(point: string, scalar: Secret): VapidKey {
        const bytes = fromBase64url(point) ?? refused('encoding');
        PublicKey.ec('P-256', bytes);
        const value = fromBase64url(scalar.expose()) ?? refused('encoding', scalar.name);
        if (value.length !== curveLength('P-256')) {
            refused('invalid', scalar.name);
        }
        const key = PrivateKey.ec('P-256', value, bytes, scalar.name);
        value.fill(0);
        return new VapidKey(key, bytes);
    }

    /** The private key, for the implementation that signs with it. */
    private(): PrivateKey {
        return this.#private;
    }

    /** The public half. */
    public(): PublicKey {
        return this.#public;
    }

    /**
     * The public point in base64url without padding: the `applicationServerKey` a browser
     * subscribes with, and the `k` of each request.
     */
    applicationServerKey(): string {
        return this.#written;
    }
}

/**
 * Whom a push service may contact about an application server: the `sub` of its VAPID token.
 *
 * RFC 8292 has it be a `mailto:` or an `https:` URI and lets a push service do without it, but
 * Apple's refuses a token without one, so a token always names it. It is held to the characters a
 * URI holds unencoded, so that the claims are the same bytes in every language.
 */
export class Subject {
    readonly #text: string;

    private constructor(text: string) {
        this.#text = text;
    }

    /**
     * The contact `text`: `mailto:` and a mailbox with an `@` that is neither first nor last, or
     * `https://` and a host, with no login, in at most {@link MOST_SUBJECT_BYTES} bytes. It throws
     * a {@link VapidError} of `subject` where it is not one.
     */
    static of(text: string): Subject {
        // The first `@` of the mailbox, which is neither its first character nor the last.
        const at = text.startsWith(MAILTO) ? text.indexOf('@', MAILTO.length) : 0;
        const addressed = at > MAILTO.length && at + 1 < text.length;
        const site = text.startsWith(HTTPS) && host(text.slice(HTTPS.length)) !== undefined;
        if (
            utf8(text).length <= MOST_SUBJECT_BYTES &&
            UNENCODED.test(text) &&
            (addressed || site)
        ) {
            return new Subject(text);
        }
        throw new VapidError('subject');
    }

    /** The contact as it was given. */
    text(): string {
        return this.#text;
    }
}

/**
 * What a VAPID token says (RFC 8292, section 2): the push service it is for, when it stops being
 * good, and whom to contact.
 */
export class Claims {
    readonly #audience: string;
    readonly #expires: number;
    readonly #subject: Subject;

    private constructor(audience: string, expires: number, subject: Subject) {
        this.#audience = audience;
        this.#expires = expires;
        this.#subject = subject;
    }

    /**
     * The claims of a token for the push service at `audience` that lasts `lifetime` seconds from
     * `now`, the time the caller's clock gives, counted in whole seconds.
     *
     * A push service refuses a token whose `aud` is not the origin of the endpoint it was sent to,
     * so it is `https://` and a host, with a port where the endpoint names one, and nothing after;
     * and one that lasts longer than a day, so it lasts {@link LIFETIME} by default and
     * {@link MOST_LIFETIME} at most. It throws a {@link VapidError} of `audience` where the audience
     * is not an origin of at most {@link MOST_AUDIENCE_BYTES} bytes, and of `lifetime` where the
     * token would last less than a second or longer than a day; a lifetime with a fraction of a
     * second is counted in its whole seconds. It throws a `RangeError` where `now` holds no time.
     */
    static of(audience: string, subject: Subject, now: Date, lifetime: number = LIFETIME): Claims {
        const found = audience.startsWith(HTTPS) ? host(audience.slice(HTTPS.length)) : undefined;
        const origin = found !== undefined && found.length + HTTPS.length === audience.length;
        if (longerThan(audience, MOST_AUDIENCE_BYTES) || !UNENCODED.test(audience) || !origin) {
            throw new VapidError('audience');
        }
        if (!(Math.floor(lifetime) >= 1 && lifetime <= MOST_LIFETIME)) {
            throw new VapidError('lifetime');
        }
        // The seconds since 1970 are rounded down, before 1970 as after. A date that holds no time
        // is no time a clock reads, and no token can say when it stops being good.
        const seconds = secondInDate(now);
        if (Number.isNaN(seconds)) {
            throw new RangeError('a token is made at a time a clock reads, not at an invalid date');
        }
        return new Claims(audience, seconds + Math.floor(lifetime), subject);
    }

    /** The push service's origin, the `aud`. */
    audience(): string {
        return this.#audience;
    }

    /** When the token stops being good, in seconds since 1970, the `exp`. */
    expires(): number {
        return this.#expires;
    }

    /** Whom to contact, the `sub`. */
    subject(): Subject {
        return this.#subject;
    }

    /**
     * The claims as the token's payload: `aud`, `exp` and `sub`, in that order and without spaces,
     * written as {@link JwtClaims} writes any JWT's. Neither text holds a character JSON escapes.
     */
    payload(): string {
        return new JwtClaims()
            .text('aud', this.#audience)
            .number('exp', this.#expires)
            .text('sub', this.#subject.text())
            .written();
    }
}

/**
 * The token of `claims`, signed by `signer` with `key` under ES256. It is a bearer's credential for
 * a day at most, so it is answered as a secret. What `signer` throws, it throws.
 */
export function vapidToken(signer: Sign, key: VapidKey, claims: Claims): Promise<Secret> {
    return sign(signer, 'EcdsaP256Sha256', key.private(), utf8(HEADER), utf8(claims.payload()));
}

/**
 * The `Authorization` value that carries `token` and names `key`'s public half: `vapid t=`, the
 * token, `, k=` and the key, as RFC 8292's section 3 writes it. The token is its secret, so it shows
 * as `vapid t=[REDACTED], k=<key>`: the key is the public half a browser subscribed with, and says
 * which server signed.
 */
export function vapidAuthorization(token: Secret, key: VapidKey): SecretText {
    return SecretText.of('vapid t=').andSecret(token).and(`, k=${key.applicationServerKey()}`);
}

/** The host at the start of `rest`, up to a path, query or fragment, where there is one and it holds no login. */
function host(rest: string): string | undefined {
    const end = rest.search(/[/?#]/u);
    const found = end === -1 ? rest : rest.slice(0, end);
    return found === '' || found.includes('@') ? undefined : found;
}

function unpaired(): never {
    throw new VapidError('unpaired');
}

function refused(reason: 'encoding' | 'invalid', name?: string): never {
    throw new KeyError(reason, name);
}
