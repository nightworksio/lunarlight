// A private key drawn from a source of random bytes, byte for byte as the Rust crate's
// `RustCrypto::drawn` draws one, so that a certificate made for a server needs no key from anywhere
// else, and bytes a test chose make the same key in every language.
//
// Every key is drawn as the bytes it is made of, in one draw of their length: an Ed25519 key's 32
// bytes of seed, and a private scalar on P-256 or P-384, the curve's length of bytes read
// big-endian. A scalar is zero or not below the curve's order only once in four billion draws on
// P-256, and far more rarely on P-384; such a draw is drawn again, rather than reduced, which would
// make some scalars likelier than others.
//
// An RSA key is drawn by its size, as its primes are searched for: WebCrypto searches with the
// host's source and takes none from outside, so such a key is held to its shape, not its bytes.

import { type Bytes, HOST_RANDOM, type Random } from '@nightworksio/lunarlight-shared';
import { SecretBytes } from '@nightworksio/lunarlight-secret';
import {
    ED25519_SEED_LENGTH,
    type KeyKind,
    PrivateKey,
    curveLength,
    curveOf,
} from '@nightworksio/lunarlight-crypto';

import { isScalar, pointOf, unpaired } from './curves.ts';
import { withBytes } from './wiping.ts';

/**
 * How many times a private scalar is drawn before the source is taken to give none. A draw that is
 * not one is zero or past the curve's order, which 32 random bytes are once in four billion times,
 * so a source that gives four in a row is not a random one.
 */
export const MOST_SCALAR_DRAWS = 4;

/**
 * The sizes of an RSA key that is drawn, in bits: those every library that draws one draws,
 * AWS-LC's four, each a size a signature is made and checked with. A size between them would be one
 * only some implementations draw.
 */
export const RSA_DRAWN_BITS: readonly number[] = [2048, 3072, 4096, 8192];

/** The public exponent of an RSA key that is drawn: 65537, which every verifier takes. */
export const RSA_DRAWN_EXPONENT = 65537;

/** Why no key was drawn, by its name in every language. */
export type DrawReason = 'unsupported' | 'unavailable' | 'out_of_range' | 'unsupported_bits';

const DRAW_SAYS: Readonly<Record<DrawReason, string>> = {
    unsupported: 'no key of the kind is drawn here',
    unavailable: 'no key was drawn: the host gave no random bytes',
    out_of_range: `no key was drawn: none of ${MOST_SCALAR_DRAWS} draws was a scalar of the curve`,
    unsupported_bits:
        'an RSA key of that size is not drawn: one of 2048, 3072, 4096 or 8192 bits is',
};

/**
 * Why no key was drawn: `unsupported` for a key of a kind that is not drawn, `unavailable` where
 * the source gives no bytes, `out_of_range` where no draw is a scalar of the curve, and
 * `unsupported_bits` for an RSA key of a size not among {@link RSA_DRAWN_BITS}.
 */
export class DrawError extends Error {
    override readonly name = 'DrawError';
    /** Why, by the name a vector expects. */
    readonly kind: DrawReason;

    constructor(kind: DrawReason) {
        super(DRAW_SAYS[kind]);
        this.kind = kind;
    }
}

/**
 * `length` bytes drawn from `random`, drawn again where `takes` refuses them, at most
 * {@link MOST_SCALAR_DRAWS} times; each draw refused is wiped. It throws the {@link DrawError}
 * `unavailable` where `random` gives no bytes, and `out_of_range` where `takes` takes no draw.
 */
export function drawnUntil(
    random: Random,
    length: number,
    takes: (bytes: Bytes) => boolean,
): Bytes {
    for (let draw = 0; draw < MOST_SCALAR_DRAWS; draw += 1) {
        const bytes = new Uint8Array(length);
        try {
            random(bytes);
        } catch {
            throw new DrawError('unavailable');
        }
        if (takes(bytes)) {
            return bytes;
        }
        bytes.fill(0);
    }
    throw new DrawError('out_of_range');
}

/**
 * A private key of `kind` drawn from `random`, the host's where none is given, written as PKCS#8 as
 * OpenSSL writes one: an Ed25519 key as its seed alone, and a key on P-256 or P-384 with its point,
 * which WebCrypto works out. The key is named after no secret. It throws the {@link DrawError}
 * `unsupported` for a key of any other kind, which is asked before anything is drawn,
 * `unavailable` where `random` gives no bytes, and `out_of_range` where no draw is a scalar of the
 * curve.
 */
export async function drawn(kind: KeyKind, random: Random = HOST_RANDOM): Promise<PrivateKey> {
    if (kind === 'ed25519') {
        // Every 32 bytes are a seed, so one draw makes the key.
        const seed = drawnUntil(random, ED25519_SEED_LENGTH, () => true);
        return withBytes(seed, (bytes) => PrivateKey.ed25519(bytes, undefined));
    }
    const curve = curveOf(kind);
    if (curve === undefined) {
        throw new DrawError('unsupported');
    }
    const scalar = drawnUntil(random, curveLength(curve), (bytes) => isScalar(curve, bytes));
    return withBytes(scalar, async (bytes) => {
        const key = await withBytes(unpaired(curve, bytes), (pkcs8) =>
            crypto.subtle.importKey('pkcs8', pkcs8, { name: 'ECDSA', namedCurve: curve }, true, [
                'sign',
            ]),
        );
        return PrivateKey.ec(curve, bytes, await pointOf(key), undefined);
    });
}

/**
 * An RSA key of `bits` bits, one of {@link RSA_DRAWN_BITS}, with the public exponent
 * {@link RSA_DRAWN_EXPONENT}, drawn by WebCrypto and written as PKCS#8 with its two primes and what
 * is worked out from them. WebCrypto searches for the primes with the host's source, so no source
 * is handed in. The key is named after no secret. It throws the {@link DrawError}
 * `unsupported_bits` for any other size, before anything is drawn.
 */
export async function drawnRsa(bits: number): Promise<PrivateKey> {
    if (!RSA_DRAWN_BITS.includes(bits)) {
        throw new DrawError('unsupported_bits');
    }
    const pair = await crypto.subtle.generateKey(
        {
            name: 'RSASSA-PKCS1-v1_5',
            modulusLength: bits,
            publicExponent: Uint8Array.of(1, 0, 1),
            hash: 'SHA-256',
        },
        true,
        ['sign', 'verify'],
    );
    const pkcs8 = new Uint8Array(await crypto.subtle.exportKey('pkcs8', pair.privateKey));
    return withBytes(pkcs8, (bytes) => PrivateKey.fromPkcs8(SecretBytes.of(bytes)));
}
