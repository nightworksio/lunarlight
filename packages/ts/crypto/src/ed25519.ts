// The Ed25519 points a strict verifier refuses, as the Rust crate's `ed25519_weak` names them.
//
// RFC 8032 leaves a verifier room: it may take a key or a signature's point of small order, and a
// point written with a coordinate that is not reduced. Each of those lets one signature fit more
// than one message, or one message have more than one signature, which a verifier that remembers
// what it has seen must not allow. WebCrypto takes some of them on some runtimes, so every
// implementation of the ports refuses them from this one list before it is asked.

import { hex } from '@nightworksio/lunarlight-encoding';

import { ED25519_LENGTH } from './public.ts';

/**
 * A point that fits more than one message, or one that is spelled as only a lenient verifier reads
 * it: the points of small order, `y` of 0 or 1, the prime less one, and the two `y` of order eight,
 * and the numbers past the last of the field. Either sign of a point is here, since the sign is
 * taken out before.
 */
const WEAK = new RegExp(
    '^(?:0[01]0{62}|(?:e[c-f]|f.)f{60}7f|' +
        '26e8958fc2b227b045c3f489f2ef98f0d5dfac05d3c63339b13802886d53fc05|' +
        'c7176a703d4dd84fba3c0b760d10670f2a2053fa2c39ccc64ec7fd7792ac037a)$',
);

/**
 * Whether the 32 bytes `point`, an Ed25519 point as it is written, its `y` least byte first and the
 * sign of its `x` in the top bit, are a point a strict verifier refuses, in a key or as the first
 * half of a signature: one of small order, or one whose coordinate is not reduced. Either sign of a
 * point is refused alike; bytes of another length are no point, and the verifier refuses them
 * itself.
 */
export function ed25519Weak(point: Uint8Array): boolean {
    // Bytes of another length are no 64 digits of hex, which every point of the list is.
    const last = ED25519_LENGTH - 1;
    const unsigned = Uint8Array.from(point, (byte, at) => (at === last ? byte & 0x7f : byte));
    return WEAK.test(hex(unsigned));
}
