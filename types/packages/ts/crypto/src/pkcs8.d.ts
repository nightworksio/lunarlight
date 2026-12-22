import { type Bytes } from '../../bytes/src/index.ts';
import { HoldsSecret } from '../../secret/src/index.ts';
/**
 * RFC 8410's PKCS#8 of an Ed25519 key up to its seed, with nothing after it: version 0, the
 * algorithm, and the octet string that holds the octet string of the seed. It and the seed are the
 * one form every runtime imports an Ed25519 key from, and the one OpenSSL writes.
 */
export declare const ED25519_PKCS8_PREFIX: Bytes;
/**
 * A PKCS#8 of RFC 5915's `ECPrivateKey` on P-256 up to its scalar, with no public point in it:
 * version 0, the algorithm and its curve, and the octet string that holds the key, version 1 and
 * the octet string of the scalar. It and a scalar are a key a runtime imports and works the point
 * out of.
 */
export declare const P256_UNPAIRED_PKCS8_PREFIX: Bytes;
/**
 * An Ed25519 key's seed, read out of its PKCS#8, and the public key the PKCS#8 carries beside it,
 * where it carries one, as the Rust crate's `Ed25519Pkcs8` reads them.
 *
 * The carried key is what the PKCS#8 says, not held to the seed here: an implementation works the
 * public key out of the seed and refuses a key whose carried one is another, as it would sign what
 * nobody checks. The seed is held as a secret, and every showing of it is a redaction.
 */
export declare class Ed25519Pkcs8 extends HoldsSecret {
    #private;
    private constructor();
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
    static read(der: Bytes): Ed25519Pkcs8;
    /** The seed, which the key is made from, for the code that signs with it. A copy. */
    exposeSeed(): Bytes;
    /** The public key the PKCS#8 carries beside the seed, where it carries one, as it is written. */
    public(): Bytes | undefined;
}
