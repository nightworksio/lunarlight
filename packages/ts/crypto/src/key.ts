// A key that signs, owned and read from the text of a secret by the algorithm it signs under.

import { type Secret, inspectedAsRedacted } from '@nightworksio/lunarlight-secret';

import { type Algorithm, type KeyKind, keyOf } from './algorithm.ts';
import { PrivateKey, SharedKey } from './private.ts';

/**
 * A key that signs, owned: a secret both sides hold, or a private key, as Rust's `Key` is. A caller
 * that keeps its keys as text among its secrets reads each one once ({@link Key.read}) and signs
 * with it as often as it likes. Every showing of it is its key's redaction, which names the secret
 * and never its bytes.
 */
export class Key {
    readonly #key: SharedKey | PrivateKey;

    private constructor(key: SharedKey | PrivateKey) {
        this.#key = key;
    }

    /**
     * The key `text` holds for signing under `algorithm`: for an HMAC, the bytes of the text, as a
     * webhook's signing secret is written ({@link SharedKey.fromText}); for any other algorithm, the
     * one PEM block of a private key ({@link PrivateKey.fromPem}). It is named after the secret, and
     * refused with the `KeyError` those refuse the text with.
     *
     * The algorithm says which of the two the text is, and no more: a private key of another kind
     * than the algorithm takes is refused where it signs, as `wrong_key`. A key written as a JWK,
     * which names its own kind, is read by `Jwk.readSecret`.
     */
    static read(algorithm: Algorithm, text: Secret): Key {
        return new Key(
            keyOf(algorithm) === 'shared' ? SharedKey.fromText(text) : PrivateKey.fromPem(text),
        );
    }

    /** The key a key already read is, owned. */
    static of(key: SharedKey | PrivateKey): Key {
        return new Key(key);
    }

    /** The key, to sign with. */
    signing(): SharedKey | PrivateKey {
        return this.#key;
    }

    /** The kind of the key. */
    kind(): KeyKind {
        return this.#key instanceof SharedKey ? 'shared' : this.#key.kind();
    }

    /** The name of the secret the key was read from, where it has one. */
    name(): string | undefined {
        return this.#key.name();
    }

    /** How it is shown wherever its bytes would be: its key's redaction. */
    redacted(): string {
        return this.#key.redacted();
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

inspectedAsRedacted(Key);
