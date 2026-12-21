import { HoldsSecret, Secret, SecretText } from '../../secret/src/index.ts';
import { type Sign } from './jws.ts';
import { PrivateKey } from './private.ts';
import { PublicKey } from './public.ts';
/** The longest a token may last, in seconds, which RFC 8292 sets at a day. */
export declare const MOST_LIFETIME: number;
/** How long a token lasts unless asked otherwise, in seconds: half a day, well inside the most. */
export declare const LIFETIME: number;
/** The most bytes a contact may have, far past any real address. */
export declare const MOST_SUBJECT_BYTES = 512;
/** The most bytes a push service's origin may have, far past any real one. */
export declare const MOST_AUDIENCE_BYTES = 512;
/** The header of every token: a JWT signed with ES256, the one algorithm RFC 8292 names. */
export declare const HEADER = "{\"typ\":\"JWT\",\"alg\":\"ES256\"}";
/** Why a VAPID key, contact or token was refused, by its name in every language. */
export type VapidReason = 'curve' | 'unpaired' | 'subject' | 'audience' | 'lifetime';
/** A VAPID key, contact or token that is refused, and why. A value that is wrong, so a `TypeError`. */
export declare class VapidError extends TypeError {
    readonly name = "VapidError";
    /** Why, by the name a vector expects. */
    readonly kind: VapidReason;
    constructor(kind: VapidReason);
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
export declare class VapidKey extends HoldsSecret {
    #private;
    private constructor();
    /**
     * The key whose private half is `key`, which carries its public point: a JWK, PEM or PKCS#8
     * written with it, as most tools write a key they made. It throws a {@link VapidError} of
     * `curve` where it is not on P-256, and of `unpaired` where it carries no public point.
     */
    static of(key: PrivateKey): VapidKey;
    /**
     * The key of the pair a Web Push library hands out: the public point and the private scalar,
     * each in base64url, the scalar a secret. The pair is written into PKCS#8 with its point, so
     * that the implementation that signs refuses halves that are not one key's. It throws a
     * `KeyError` of `encoding` where either is not base64url, of `unsupported` where the point is
     * compressed, and of `invalid` where the point or the scalar is not as long as one on P-256; a
     * refusal of the scalar names its secret.
     */
    static fromBase64url(point: string, scalar: Secret): VapidKey;
    /** The private key, for the implementation that signs with it. */
    private(): PrivateKey;
    /** The public half. */
    public(): PublicKey;
    /**
     * The public point in base64url without padding: the `applicationServerKey` a browser
     * subscribes with, and the `k` of each request.
     */
    applicationServerKey(): string;
}
/**
 * Whom a push service may contact about an application server: the `sub` of its VAPID token.
 *
 * RFC 8292 has it be a `mailto:` or an `https:` URI and lets a push service do without it, but
 * Apple's refuses a token without one, so a token always names it. It is held to the characters a
 * URI holds unencoded, so that the claims are the same bytes in every language.
 */
export declare class Subject {
    #private;
    private constructor();
    /**
     * The contact `text`: `mailto:` and a mailbox with an `@` that is neither first nor last, or
     * `https://` and a host, with no login, in at most {@link MOST_SUBJECT_BYTES} bytes. It throws
     * a {@link VapidError} of `subject` where it is not one.
     */
    static of(text: string): Subject;
    /** The contact as it was given. */
    text(): string;
}
/**
 * What a VAPID token says (RFC 8292, section 2): the push service it is for, when it stops being
 * good, and whom to contact.
 */
export declare class Claims {
    #private;
    private constructor();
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
    static of(audience: string, subject: Subject, now: Date, lifetime?: number): Claims;
    /** The push service's origin, the `aud`. */
    audience(): string;
    /** When the token stops being good, in seconds since 1970, the `exp`. */
    expires(): number;
    /** Whom to contact, the `sub`. */
    subject(): Subject;
    /**
     * The claims as the token's payload: `aud`, `exp` and `sub`, in that order and without spaces,
     * written as {@link JwtClaims} writes any JWT's. Neither text holds a character JSON escapes.
     */
    payload(): string;
}
/**
 * The token of `claims`, signed by `signer` with `key` under ES256. It is a bearer's credential for
 * a day at most, so it is answered as a secret. What `signer` throws, it throws.
 */
export declare function vapidToken(signer: Sign, key: VapidKey, claims: Claims): Promise<Secret>;
/**
 * The `Authorization` value that carries `token` and names `key`'s public half: `vapid t=`, the
 * token, `, k=` and the key, as RFC 8292's section 3 writes it. The token is its secret, so it shows
 * as `vapid t=[REDACTED], k=<key>`: the key is the public half a browser subscribed with, and says
 * which server signed.
 */
export declare function vapidAuthorization(token: Secret, key: VapidKey): SecretText;
