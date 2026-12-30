// The keys of an elliptic curve Diffie-Hellman agreement on P-256, and what Web Push hands a sender
// of a subscription: the browser's point, `p256dh`, and its `auth` secret.

import type { Bytes } from '@nightworksio/lunarlight-shared';
import { HoldsSecret, type Secret, SecretBytes } from '@nightworksio/lunarlight-secret';
import { base64url, fromBase64url } from '@nightworksio/lunarlight-encoding';
import { type Message, type Said, type Says, messageOf } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';
import { type Algorithm, type KeyKind, keyOf, nameOf } from './algorithm.ts';
import { KeyError, theKey } from './error.ts';

/** The bytes of an uncompressed point on P-256: `0x04`, then `x` and `y`. */
export const AGREEMENT_PUBLIC_LENGTH = 65;

/** The bytes of a scalar on P-256, big-endian. */
export const AGREEMENT_PRIVATE_LENGTH = 32;

/** The bytes of a Web Push authentication secret (RFC 8291, section 3.2). */
export const AUTH_LENGTH = 16;

/** The bytes of the salt a coded body starts with (RFC 8188, section 2.1). */
export const SALT_LENGTH = 16;

/** The least record size RFC 8188 allows: one byte of content, the delimiter and the tag. */
export const FEWEST_RECORD_BYTES = 18;

/**
 * The record size a push message's header names. RFC 8291 asks for one record larger than the
 * message, and this is the size its example names.
 */
export const PUSH_RECORD_SIZE = 4096;

/**
 * The most bytes a push message and its padding may have together: what fits in the 4096 bytes of
 * a body every push service takes, after the header of 86 bytes, the delimiter and the tag (RFC
 * 8291, section 4).
 */
export const MOST_PUSH_BYTES = 3993;

/**
 * The public half of a key pair an agreement is made with: a point on P-256 with both of its
 * coordinates. It is no secret. Whether it is on the curve is the implementation's to say.
 */
export class AgreementPublicKey {
    readonly #bytes: Bytes;

    private constructor(bytes: Bytes) {
        this.#bytes = bytes;
    }

    /**
     * The key whose point `bytes` writes: refused as `invalid` where they are not
     * {@link AGREEMENT_PUBLIC_LENGTH}, and as `unsupported` where they do not start with `0x04`.
     */
    static of(bytes: Bytes): AgreementPublicKey {
        if (bytes.length !== AGREEMENT_PUBLIC_LENGTH) {
            throw new KeyError('invalid');
        }
        if (bytes[0] !== 4) {
            throw new KeyError('unsupported');
        }
        // A copy: `slice` of a Node `Buffer` is a view of the caller's memory.
        return new AgreementPublicKey(new Uint8Array(bytes));
    }

    /** The key whose point `text` writes in base64url without padding, as `p256dh` is written. */
    static fromBase64url(text: string): AgreementPublicKey {
        return AgreementPublicKey.of(fromBase64url(text) ?? throwing(new KeyError('encoding')));
    }

    /** The point's bytes. A copy. */
    bytes(): Bytes {
        return new Uint8Array(this.#bytes);
    }

    /** The point in base64url without padding. */
    base64url(): string {
        return base64url(this.#bytes);
    }
}

/** `secret`, where its bytes are `length`, or `invalid` naming it. */
function sized(secret: SecretBytes, length: number): SecretBytes {
    if (secret.expose().length !== length) {
        throw new KeyError('invalid', secret.name);
    }
    return secret;
}

/**
 * The bytes `secret` writes in base64url without padding, derived from it, so named and bound as it
 * is, or `encoding` naming it.
 */
function written(secret: Secret): SecretBytes {
    const bytes = fromBase64url(secret.expose()) ?? throwing(new KeyError('encoding', secret.name));
    return SecretBytes.derivedFrom(secret, bytes);
}

/**
 * The private half of a key pair an agreement is made with: a scalar on P-256. It shows only the
 * name of the secret it was read from.
 */
export class AgreementPrivateKey extends HoldsSecret {
    private constructor(secret: SecretBytes) {
        super(secret);
    }

    /**
     * The key whose scalar is `secret`'s bytes, named after it; refused as `invalid` where they are
     * not {@link AGREEMENT_PRIVATE_LENGTH}.
     */
    static of(secret: SecretBytes): AgreementPrivateKey {
        return new AgreementPrivateKey(sized(secret, AGREEMENT_PRIVATE_LENGTH));
    }

    /** The key whose scalar `secret` writes in base64url without padding. */
    static fromBase64url(secret: Secret): AgreementPrivateKey {
        return AgreementPrivateKey.of(written(secret));
    }

    /** Its bytes, for the code that agrees or seals with them and nothing else. A copy. */
    exposeBytes(): Bytes {
        return this.exposeSecret().expose();
    }
}

/**
 * The secret a browser makes for one push subscription and hands out as `auth`, which a sender
 * mixes into every message's key. It shows only the name of the secret it was read from.
 */
export class AuthSecret extends HoldsSecret {
    private constructor(secret: SecretBytes) {
        super(secret);
    }

    /**
     * The secret whose bytes are `secret`'s, named after it; refused as `invalid` where they are
     * not {@link AUTH_LENGTH}.
     */
    static of(secret: SecretBytes): AuthSecret {
        return new AuthSecret(sized(secret, AUTH_LENGTH));
    }

    /** The secret `secret` writes in base64url without padding, as a browser hands out `auth`. */
    static fromBase64url(secret: Secret): AuthSecret {
        return AuthSecret.of(written(secret));
    }

    /** Its bytes, for the code that seals with them and nothing else. A copy. */
    exposeBytes(): Bytes {
        return this.exposeSecret().expose();
    }
}

/** What a sender is handed of a push subscription: the browser's key and its `auth` secret. */
export class Subscription {
    readonly public: AgreementPublicKey;
    readonly auth: AuthSecret;

    constructor(publicKey: AgreementPublicKey, auth: AuthSecret) {
        this.public = publicKey;
        this.auth = auth;
    }

    /** The subscription a browser's `p256dh` and `auth` write in base64url, as the Push API hands them out. */
    static fromBase64url(p256dh: string, auth: Secret): Subscription {
        return new Subscription(
            AgreementPublicKey.fromBase64url(p256dh),
            AuthSecret.fromBase64url(auth),
        );
    }
}

/** Why an implementation of the ports could not do what it was asked, by its name in every language. */
export type Failure =
    | 'wrong_key'
    | 'refused'
    | 'unsupported'
    | 'unsupported_key'
    | 'unread'
    | 'unsealable'
    | 'unsealed'
    | 'too_long'
    | 'uncodable';

/** A kind of key, as a sentence names it. */
const KINDS: Readonly<Record<KeyKind, () => Message>> = {
    shared: () => messages.kindShared(),
    rsa: () => messages.kindNamed('RSA'),
    ec_p256: () => messages.kindEc('P-256'),
    ec_p384: () => messages.kindEc('P-384'),
    ed25519: () => messages.kindNamed('Ed25519'),
    ml_dsa_44: () => messages.kindNamed('ML-DSA-44'),
    ml_dsa_65: () => messages.kindNamed('ML-DSA-65'),
    ml_dsa_87: () => messages.kindNamed('ML-DSA-87'),
};

/** The algorithms with the hash of the other curve, by the ECDSA and the curve each is. */
const CROSSED: Readonly<Partial<Record<Algorithm, () => Message>>> = {
    EcdsaP256Sha384: () => messages.algorithmOnCurve('ES384', 'P-256'),
    EcdsaP384Sha256: () => messages.algorithmOnCurve('ES256', 'P-384'),
};

/** `algorithm`, as a sentence names it. */
function called(algorithm: Algorithm): Message {
    return CROSSED[algorithm]?.() ?? messages.algorithmNamed(nameOf(algorithm));
}

/**
 * What a {@link CryptoError} is made of: its failure, the name of the secret the key was read from,
 * and what the failure is about, an algorithm or a kind of key; or the error of a key that could
 * not be read.
 */
export type Failed =
    | readonly [
          kind: 'refused' | 'unsealable' | 'unsealed' | 'too_long' | 'uncodable',
          secretName?: string | undefined,
          algorithm?: undefined,
          keyKind?: undefined,
      ]
    | readonly [
          kind: 'wrong_key' | 'unsupported',
          secretName: string | undefined,
          algorithm: Algorithm,
          keyKind?: undefined,
      ]
    | readonly [
          kind: 'unsupported_key',
          secretName: string | undefined,
          algorithm: undefined,
          keyKind: KeyKind,
      ]
    | readonly [kind: 'unread', error: KeyError, algorithm?: undefined, keyKind?: undefined];

/** What the error of `failed` says. A key that cannot be read says so itself. */
function saying(failed: Failed): Message {
    if (failed[0] === 'unread') {
        return messageOf(failed[1]);
    }
    const key = theKey(failed[1]);
    switch (failed[0]) {
        case 'wrong_key':
            return messages.failureWrongKey(key, called(failed[2]), KINDS[keyOf(failed[2])]());
        case 'refused':
            return messages.failureRefused(key);
        case 'unsupported':
            return messages.failureUnsupported(called(failed[2]));
        case 'unsupported_key': {
            const kind = KINDS[failed[3]]();
            return failed[1] === undefined
                ? messages.failureUnsupportedKey(kind)
                : messages.failureUnsupportedKeyNamed(key, kind);
        }
        case 'unsealable':
            return messages.failureUnsealable(key);
        case 'unsealed':
            return messages.failureUnsealed(key);
        case 'too_long':
            return messages.failureTooLong(MOST_PUSH_BYTES);
        case 'uncodable':
            return messages.failureUncodable(FEWEST_RECORD_BYTES);
    }
}

/**
 * Why an implementation of the ports could not do what it was asked, as Rust's `CryptoError` says
 * it: `wrong_key`, a key not of the kind the algorithm takes; `refused`, a key of the right kind
 * the implementation refuses; `unsupported`, an algorithm it does not sign or check with;
 * `unsupported_key`, a kind of key it gives no public half of, which it names; `unread`, a key
 * that could not be read for it ({@link CryptoError.unread}); and the failures of agreeing,
 * sealing and opening. It names the secret the key was read from, where it has one, and never
 * quotes a key.
 */
export class CryptoError extends Error implements Says {
    override readonly name = 'CryptoError';
    /** The failure's name, the word a vector expects. */
    readonly kind: Failure;
    /** The name of the secret the key was read from, where it has one. */
    readonly secretName: string | undefined;
    /** The algorithm a key was handed for, of a key that was wrong or an algorithm not supported. */
    readonly algorithm: Algorithm | undefined;
    /** The kind of the key, of a kind no public half of is given here. */
    readonly keyKind: KeyKind | undefined;
    /** What it says, in no language. */
    readonly said: Said;

    constructor(...failed: Failed) {
        const message = saying(failed);
        const [kind, about, algorithm, keyKind] = failed;
        const unread = about instanceof KeyError ? about : undefined;
        super(message.english, unread === undefined ? undefined : { cause: unread });
        this.kind = kind;
        this.secretName = about instanceof KeyError ? about.secretName : about;
        this.algorithm = algorithm;
        this.keyKind = keyKind;
        this.said = message.said;
    }

    /**
     * A key that could not be read, as why nothing was done with it: `unread`, which says what the
     * key error says, names the same secret and holds it as its cause, so that one error answers a
     * key read and used in one step.
     */
    static unread(error: KeyError): CryptoError {
        return new CryptoError('unread', error);
    }
}

/** Throws `error`, where an expression is wanted. */
function throwing(error: Error): never {
    throw error;
}
