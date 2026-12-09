// The keys of an elliptic curve Diffie-Hellman agreement on P-256, and what Web Push hands a sender
// of a subscription: the browser's point, `p256dh`, and its `auth` secret.

import type { Bytes } from '@nightworksio/lunarlight-bytes';
import { Secret } from '@nightworksio/lunarlight-secret';

import { fromBase64url, base64url } from './base64url.ts';
import { KeyError } from './error.ts';

/** The bytes of an uncompressed point on P-256: `0x04`, then `x` and `y`. */
export const AGREEMENT_PUBLIC_LENGTH = 65;

/** The bytes of a scalar on P-256, big-endian. */
export const AGREEMENT_PRIVATE_LENGTH = 32;

/** The bytes of a Web Push authentication secret (RFC 8291, section 3.2). */
export const AUTH_LENGTH = 16;

/** What Node's inspector prints an object as, where the object says. */
const INSPECTED = Symbol.for('nodejs.util.inspect.custom');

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
        return new AgreementPublicKey(bytes.slice());
    }

    /** The key whose point `text` writes in base64url without padding, as `p256dh` is written. */
    static fromBase64url(text: string): AgreementPublicKey {
        return AgreementPublicKey.of(fromBase64url(text) ?? throwing(new KeyError('encoding')));
    }

    /** The point's bytes. A copy. */
    bytes(): Bytes {
        return this.#bytes.slice();
    }

    /** The point in base64url without padding. */
    base64url(): string {
        return base64url(this.#bytes);
    }
}

/** A secret of a fixed number of bytes, which shows only its secret's name. */
abstract class Held {
    readonly #bytes: Bytes;
    readonly #name: string | undefined;

    protected constructor(bytes: Bytes, name: string | undefined) {
        this.#bytes = bytes;
        this.#name = name;
    }

    /** The name of the secret it was read from, where it has one. */
    name(): string | undefined {
        return this.#name;
    }

    /** Its bytes, for the code that agrees or seals with them and nothing else. A copy. */
    exposeBytes(): Bytes {
        return this.#bytes.slice();
    }

    /** How it is shown wherever its bytes would be: the redaction of the secret it was read from. */
    redacted(): string {
        return new Secret('', this.#name).redacted();
    }

    /** The redaction. */
    toString(): string {
        return this.redacted();
    }

    /** The redaction. */
    toJSON(): string {
        return this.redacted();
    }
}

Object.defineProperty(Held.prototype, INSPECTED, {
    value(this: Held): string {
        return this.redacted();
    },
});

/** `bytes`, where they are `length`, or `invalid` naming `name`. */
function sized(bytes: Bytes, length: number, name: string | undefined): Bytes {
    if (bytes.length !== length) {
        throw new KeyError('invalid', name);
    }
    return bytes.slice();
}

/** The bytes `secret` writes in base64url without padding, or `encoding` naming it. */
function written(secret: Secret): Bytes {
    return fromBase64url(secret.expose()) ?? throwing(new KeyError('encoding', secret.name));
}

/**
 * The private half of a key pair an agreement is made with: a scalar on P-256. It shows only the
 * name of the secret it was read from.
 */
export class AgreementPrivateKey extends Held {
    /** The key whose scalar is `bytes`, named `name`; refused as `invalid` where they are not 32. */
    static of(bytes: Bytes, name?: string): AgreementPrivateKey {
        return new AgreementPrivateKey(sized(bytes, AGREEMENT_PRIVATE_LENGTH, name), name);
    }

    /** The key whose scalar `secret` writes in base64url without padding. */
    static fromBase64url(secret: Secret): AgreementPrivateKey {
        return AgreementPrivateKey.of(written(secret), secret.name);
    }
}

/**
 * The secret a browser makes for one push subscription and hands out as `auth`, which a sender
 * mixes into every message's key. It shows only the name of the secret it was read from.
 */
export class AuthSecret extends Held {
    /** The secret whose bytes are `bytes`, named `name`; refused as `invalid` where they are not 16. */
    static of(bytes: Bytes, name?: string): AuthSecret {
        return new AuthSecret(sized(bytes, AUTH_LENGTH, name), name);
    }

    /** The secret `secret` writes in base64url without padding, as a browser hands out `auth`. */
    static fromBase64url(secret: Secret): AuthSecret {
        return AuthSecret.of(written(secret), secret.name);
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
export type Failure = 'refused' | 'unsealable' | 'unsealed' | 'too_long';

/** What each failure means, about the key it names. */
const SAYS: Readonly<Record<Failure, (key: string) => string>> = {
    refused: (key) => `${key} is refused here`,
    unsealable: (key) => `nothing can be sealed under ${key} here`,
    unsealed: (key) => `what was sealed under ${key} cannot be opened`,
    too_long: () => 'the value is longer than it may be to be sealed',
};

/**
 * Why an implementation of the ports could not do what it was asked, as Rust's `CryptoError` says
 * it. It names the secret the key was read from, where it has one, and never quotes a key.
 */
export class CryptoError extends Error {
    override readonly name = 'CryptoError';
    /** The failure's name, the word a vector expects. */
    readonly kind: Failure;
    /** The name of the secret the key was read from, where it has one. */
    readonly secretName: string | undefined;

    constructor(kind: Failure, secretName?: string) {
        super(SAYS[kind](secretName === undefined ? 'the key' : `the key ${secretName}`));
        this.kind = kind;
        this.secretName = secretName;
    }
}

/** Throws `error`, where an expression is wanted. */
function throwing(error: Error): never {
    throw error;
}
