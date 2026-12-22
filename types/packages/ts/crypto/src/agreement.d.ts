import type { Bytes } from '../../bytes/src/index.ts';
import { HoldsSecret, type Secret, SecretBytes } from '../../secret/src/index.ts';
import { type Algorithm, type KeyKind } from './algorithm.ts';
import { KeyError } from './error.ts';
/** The bytes of an uncompressed point on P-256: `0x04`, then `x` and `y`. */
export declare const AGREEMENT_PUBLIC_LENGTH = 65;
/** The bytes of a scalar on P-256, big-endian. */
export declare const AGREEMENT_PRIVATE_LENGTH = 32;
/** The bytes of a Web Push authentication secret (RFC 8291, section 3.2). */
export declare const AUTH_LENGTH = 16;
/** The bytes of the salt a coded body starts with (RFC 8188, section 2.1). */
export declare const SALT_LENGTH = 16;
/** The least record size RFC 8188 allows: one byte of content, the delimiter and the tag. */
export declare const FEWEST_RECORD_BYTES = 18;
/**
 * The record size a push message's header names. RFC 8291 asks for one record larger than the
 * message, and this is the size its example names.
 */
export declare const PUSH_RECORD_SIZE = 4096;
/**
 * The most bytes a push message and its padding may have together: what fits in the 4096 bytes of
 * a body every push service takes, after the header of 86 bytes, the delimiter and the tag (RFC
 * 8291, section 4).
 */
export declare const MOST_PUSH_BYTES = 3993;
/**
 * The public half of a key pair an agreement is made with: a point on P-256 with both of its
 * coordinates. It is no secret. Whether it is on the curve is the implementation's to say.
 */
export declare class AgreementPublicKey {
    #private;
    private constructor();
    /**
     * The key whose point `bytes` writes: refused as `invalid` where they are not
     * {@link AGREEMENT_PUBLIC_LENGTH}, and as `unsupported` where they do not start with `0x04`.
     */
    static of(bytes: Bytes): AgreementPublicKey;
    /** The key whose point `text` writes in base64url without padding, as `p256dh` is written. */
    static fromBase64url(text: string): AgreementPublicKey;
    /** The point's bytes. A copy. */
    bytes(): Bytes;
    /** The point in base64url without padding. */
    base64url(): string;
}
/**
 * The private half of a key pair an agreement is made with: a scalar on P-256. It shows only the
 * name of the secret it was read from.
 */
export declare class AgreementPrivateKey extends HoldsSecret {
    private constructor();
    /**
     * The key whose scalar is `secret`'s bytes, named after it; refused as `invalid` where they are
     * not {@link AGREEMENT_PRIVATE_LENGTH}.
     */
    static of(secret: SecretBytes): AgreementPrivateKey;
    /** The key whose scalar `secret` writes in base64url without padding. */
    static fromBase64url(secret: Secret): AgreementPrivateKey;
    /** Its bytes, for the code that agrees or seals with them and nothing else. A copy. */
    exposeBytes(): Bytes;
}
/**
 * The secret a browser makes for one push subscription and hands out as `auth`, which a sender
 * mixes into every message's key. It shows only the name of the secret it was read from.
 */
export declare class AuthSecret extends HoldsSecret {
    private constructor();
    /**
     * The secret whose bytes are `secret`'s, named after it; refused as `invalid` where they are
     * not {@link AUTH_LENGTH}.
     */
    static of(secret: SecretBytes): AuthSecret;
    /** The secret `secret` writes in base64url without padding, as a browser hands out `auth`. */
    static fromBase64url(secret: Secret): AuthSecret;
    /** Its bytes, for the code that seals with them and nothing else. A copy. */
    exposeBytes(): Bytes;
}
/** What a sender is handed of a push subscription: the browser's key and its `auth` secret. */
export declare class Subscription {
    readonly public: AgreementPublicKey;
    readonly auth: AuthSecret;
    constructor(publicKey: AgreementPublicKey, auth: AuthSecret);
    /** The subscription a browser's `p256dh` and `auth` write in base64url, as the Push API hands them out. */
    static fromBase64url(p256dh: string, auth: Secret): Subscription;
}
/** Why an implementation of the ports could not do what it was asked, by its name in every language. */
export type Failure = 'wrong_key' | 'refused' | 'unsupported' | 'unsupported_key' | 'unread' | 'unsealable' | 'unsealed' | 'too_long' | 'uncodable';
/**
 * Why an implementation of the ports could not do what it was asked, as Rust's `CryptoError` says
 * it: `wrong_key`, a key not of the kind the algorithm takes; `refused`, a key of the right kind
 * the implementation refuses; `unsupported`, an algorithm it does not sign or check with;
 * `unsupported_key`, a kind of key it gives no public half of, which it names; `unread`, a key
 * that could not be read for it ({@link CryptoError.unread}); and the failures of agreeing,
 * sealing and opening. It names the secret the key was read from, where it has one, and never
 * quotes a key.
 */
export declare class CryptoError extends Error {
    readonly name = "CryptoError";
    /** The failure's name, the word a vector expects. */
    readonly kind: Failure;
    /** The name of the secret the key was read from, where it has one. */
    readonly secretName: string | undefined;
    /** The algorithm a key was handed for, of a key that was wrong or an algorithm not supported. */
    readonly algorithm: Algorithm | undefined;
    /** The kind of the key, of a kind no public half of is given here. */
    readonly keyKind: KeyKind | undefined;
    constructor(kind: Failure, secretName?: string, algorithm?: Algorithm, keyKind?: KeyKind);
    /**
     * A key that could not be read, as why nothing was done with it: `unread`, which says what the
     * key error says, names the same secret and holds it as its cause, so that one error answers a
     * key read and used in one step.
     */
    static unread(error: KeyError): CryptoError;
}
