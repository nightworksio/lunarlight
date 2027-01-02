// A 32-byte key of the caller's that values are sealed under, as the Rust crate's `SealingKey`. The
// value is sealed and opened by `@nightworksio/lunarlight-crypto-rustcrypto`.

import { HoldsSecret, type SecretBytes } from '@nightworksio/lunarlight-secret';

import { KeyError } from './error.ts';
import { SharedKey } from './private.ts';

/** The bytes of a {@link SealingKey}. */
export const SEALING_KEY_LENGTH = 32;

/**
 * The version of the form a {@link SealingKey} seals in, which is the first byte of what it seals.
 */
export const SEALING_KEY_VERSION = 1;

/**
 * The purpose each value's key is derived for, which names the version too: a value whose first
 * byte is changed to another version's opens as neither.
 */
export const SEALING_KEY_PURPOSE = 'lunarlight/sealing-key/1';

/**
 * A key of the caller's own, {@link SEALING_KEY_LENGTH} bytes drawn at random, that seals values
 * with associated data. Every showing of it is the redaction of the secret it was read from.
 *
 * One key may seal as many values as there are to seal. AES-GCM under one key with nonces drawn at
 * random may seal 2^32 and no more (NIST SP 800-38D, section 8.3), but each value here is sealed
 * under a key of its own, which HKDF-SHA256 derives with the value's salt: two of `n` values share
 * a key and a nonce with a chance below `n² / 2^225`. A key is replaced because it may have been
 * seen, and not because of a count.
 */
export class SealingKey extends HoldsSecret {
    private constructor(secret: SecretBytes) {
        super(secret);
    }

    /**
     * The key whose bytes are `secret`'s, named after it; refused as `invalid` where it is not
     * {@link SEALING_KEY_LENGTH} bytes. A password is no such key, however long it is: derive one
     * from it with a password's hash first.
     */
    static of(secret: SecretBytes): SealingKey {
        if (secret.expose().length !== SEALING_KEY_LENGTH) {
            throw new KeyError('invalid', secret.name);
        }
        return new SealingKey(secret);
    }

    /** The key as the one a `Sealing` seals under, for the implementation that seals. */
    shared(): SharedKey {
        return SharedKey.of(this.exposeSecret());
    }
}
