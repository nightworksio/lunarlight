import { type Bytes, type Random } from '../../bytes/src/index.ts';
import { type KeyKind, PrivateKey } from '../../crypto/src/index.ts';
/**
 * How many times a private scalar is drawn before the source is taken to give none. A draw that is
 * not one is zero or past the curve's order, which 32 random bytes are once in four billion times,
 * so a source that gives four in a row is not a random one.
 */
export declare const MOST_SCALAR_DRAWS = 4;
/**
 * The sizes of an RSA key that is drawn, in bits: those every library that draws one draws,
 * AWS-LC's four, each a size a signature is made and checked with. A size between them would be one
 * only some implementations draw.
 */
export declare const RSA_DRAWN_BITS: readonly number[];
/** The public exponent of an RSA key that is drawn: 65537, which every verifier takes. */
export declare const RSA_DRAWN_EXPONENT = 65537;
/** Why no key was drawn, by its name in every language. */
export type DrawReason = 'unsupported' | 'unavailable' | 'out_of_range' | 'unsupported_bits';
/**
 * Why no key was drawn: `unsupported` for a key of a kind that is not drawn, `unavailable` where
 * the source gives no bytes, `out_of_range` where no draw is a scalar of the curve, and
 * `unsupported_bits` for an RSA key of a size not among {@link RSA_DRAWN_BITS}.
 */
export declare class DrawError extends Error {
    readonly name = "DrawError";
    /** Why, by the name a vector expects. */
    readonly kind: DrawReason;
    constructor(kind: DrawReason);
}
/**
 * `length` bytes drawn from `random`, drawn again where `takes` refuses them, at most
 * {@link MOST_SCALAR_DRAWS} times; each draw refused is wiped. It throws the {@link DrawError}
 * `unavailable` where `random` gives no bytes, and `out_of_range` where `takes` takes no draw.
 */
export declare function drawnUntil(random: Random, length: number, takes: (bytes: Bytes) => boolean): Bytes;
/**
 * A private key of `kind` drawn from `random`, the host's where none is given, written as PKCS#8 as
 * OpenSSL writes one: an Ed25519 key as its seed alone, and a key on P-256 or P-384 with its point,
 * which WebCrypto works out. The key is named after no secret. It throws the {@link DrawError}
 * `unsupported` for a key of any other kind, which is asked before anything is drawn,
 * `unavailable` where `random` gives no bytes, and `out_of_range` where no draw is a scalar of the
 * curve.
 */
export declare function drawn(kind: KeyKind, random?: Random): Promise<PrivateKey>;
/**
 * An RSA key of `bits` bits, one of {@link RSA_DRAWN_BITS}, with the public exponent
 * {@link RSA_DRAWN_EXPONENT}, drawn by WebCrypto and written as PKCS#8 with its two primes and what
 * is worked out from them. WebCrypto searches for the primes with the host's source, so no source
 * is handed in. The key is named after no secret. It throws the {@link DrawError}
 * `unsupported_bits` for any other size, before anything is drawn.
 */
export declare function drawnRsa(bits: number): Promise<PrivateKey>;
