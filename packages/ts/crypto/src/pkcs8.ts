// What an implementation of the ports reads out of a key's PKCS#8, and writes one into, where its
// library takes a key's private value alone, as the Rust crate's `pkcs8` module has it.
//
// An Ed25519 key is its seed: a runtime's WebCrypto imports it from the one PKCS#8 every runtime
// takes, the seed after `ED25519_PKCS8_PREFIX`. `Ed25519Pkcs8` reads the seed out of whatever
// PKCS#8 a key came in, and the public key it carries beside it, where it carries one, so every
// implementation reads the same key out of the same bytes and holds the same public key to it. A
// scalar on P-256 alone is imported as `P256_UNPAIRED_PKCS8_PREFIX` and the scalar: RFC 5915's
// structure with no point in it, which the runtime works out.

import { type Bytes, same } from '@nightworksio/lunarlight-shared';
import { HoldsSecret, SecretBytes } from '@nightworksio/lunarlight-secret';

import {
    BIT_STRING,
    CONTEXT_0,
    CONTEXT_1,
    ED25519,
    IMPLICIT_1,
    OCTET_STRING,
    OID,
    Reader,
    SEQUENCE,
    bits,
    whole,
} from './der.ts';
import { KeyError } from './error.ts';
import { ED25519_LENGTH, MOST_KEY_BYTES, encoding, ended } from './public.ts';

/**
 * RFC 8410's PKCS#8 of an Ed25519 key up to its seed, with nothing after it: version 0, the
 * algorithm, and the octet string that holds the octet string of the seed. It and the seed are the
 * one form every runtime imports an Ed25519 key from, and the one OpenSSL writes.
 */
export const ED25519_PKCS8_PREFIX: Bytes = new Uint8Array([
    0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20,
]);

/**
 * A PKCS#8 of RFC 5915's `ECPrivateKey` on P-256 up to its scalar, with no public point in it:
 * version 0, the algorithm and its curve, and the octet string that holds the key, version 1 and
 * the octet string of the scalar. It and a scalar are a key a runtime imports and works the point
 * out of.
 */
export const P256_UNPAIRED_PKCS8_PREFIX: Bytes = new Uint8Array([
    0x30, 0x41, 0x02, 0x01, 0x00, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01,
    0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x04, 0x27, 0x30, 0x25, 0x02, 0x01,
    0x01, 0x04, 0x20,
]);

/** The bytes of an Ed25519 seed, which the key is made from. */
const SEED_LENGTH = 32;

/**
 * An Ed25519 key's seed, read out of its PKCS#8, and the public key the PKCS#8 carries beside it,
 * where it carries one, as the Rust crate's `Ed25519Pkcs8` reads them.
 *
 * The carried key is what the PKCS#8 says, not held to the seed here: an implementation works the
 * public key out of the seed and refuses a key whose carried one is another, as it would sign what
 * nobody checks. The seed is held as a secret, and every showing of it is a redaction.
 */
export class Ed25519Pkcs8 extends HoldsSecret {
    readonly #public: Bytes | undefined;

    private constructor(seed: SecretBytes, carried: Bytes | undefined) {
        super(seed);
        this.#public = carried;
    }

    /**
     * The Ed25519 key the PKCS#8 `der` holds (RFC 5958 and RFC 8410): version 0, or version 1 with
     * the public key where it carries one, tagged `[1]` in place of a `BIT STRING` as RFC 5958 has
     * it or a `BIT STRING` wrapped in `[1]` as some writers write it; the algorithm Ed25519 with no
     * parameters; the seed in an octet string in the octet string of the key; and any attributes,
     * which say nothing a signature needs, passed over.
     *
     * It throws a `KeyError` of `too_large` where `der` is longer than `MOST_KEY_BYTES`;
     * `unsupported` where it holds a key of another algorithm; `invalid` where the seed is not 32
     * bytes; and `encoding` where it is not that structure in DER, the public key of version 1 is
     * not a `BIT STRING` of 32 bytes, version 0 carries one, or anything follows.
     */
    static read(der: Bytes): Ed25519Pkcs8 {
        if (der.length > MOST_KEY_BYTES) {
            throw new KeyError('too_large');
        }
        const info = new Reader(whole(der, SEQUENCE) ?? encoding());
        const version = info.version() ?? encoding();
        const algorithm = new Reader(info.element(SEQUENCE) ?? encoding());
        const key = info.element(OCTET_STRING) ?? encoding();
        info.optional(CONTEXT_0);
        let carried: Bytes | undefined;
        if (version === 1) {
            const wrapped = info.optional(CONTEXT_1);
            carried =
                wrapped === undefined
                    ? info.optional(IMPLICIT_1)
                    : (whole(wrapped, BIT_STRING) ?? encoding());
        } else if (version !== 0) {
            encoding();
        }
        ended(info);
        if (!same(algorithm.element(OID) ?? encoding(), ED25519)) {
            throw new KeyError('unsupported');
        }
        ended(algorithm);
        const seed = whole(key, OCTET_STRING) ?? encoding();
        if (seed.length !== SEED_LENGTH) {
            throw new KeyError('invalid');
        }
        let public_: Bytes | undefined;
        if (carried !== undefined) {
            const point = bits(carried);
            if (point?.length !== ED25519_LENGTH) {
                encoding();
            }
            public_ = point.slice();
        }
        return new Ed25519Pkcs8(new SecretBytes(seed), public_);
    }

    /** The seed, which the key is made from, for the code that signs with it. A copy. */
    exposeSeed(): Bytes {
        return this.exposeSecret().expose();
    }

    /** The public key the PKCS#8 carries beside the seed, where it carries one, as it is written. */
    public(): Bytes | undefined {
        return this.#public?.slice();
    }
}
