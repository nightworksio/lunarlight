// A private key drawn from a source of random bytes, byte for byte as the Rust crate's
// `RustCrypto::drawn` draws one, so that a certificate made for a server needs no key from anywhere
// else, and bytes a test chose make the same key in every language.
//
// Every key is drawn as the bytes it is made of, in one draw of their length: an Ed25519 key's 32
// bytes of seed, and a private scalar on P-256 or P-384, the curve's length of bytes read
// big-endian. A scalar is zero or not below the curve's order only once in four billion draws on
// P-256, and far more rarely on P-384; such a draw is drawn again, rather than reduced, which would
// make some scalars likelier than others.

import { type Bytes, HOST_RANDOM, type Random } from '@nightworksio/lunarlight-bytes';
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

/** Why no key was drawn, by its name in every language. */
export type DrawReason = 'unsupported' | 'unavailable' | 'out_of_range';

const DRAW_SAYS: Readonly<Record<DrawReason, string>> = {
    unsupported: 'no key of the kind is drawn here',
    unavailable: 'no key was drawn: the host gave no random bytes',
    out_of_range: `no key was drawn: none of ${MOST_SCALAR_DRAWS} draws was a scalar of the curve`,
};

/**
 * Why no key was drawn: `unsupported` for a key of a kind that is not drawn, `unavailable` where
 * the source gives no bytes, and `out_of_range` where no draw is a scalar of the curve.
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
