// What this package answers for an Ed25519 case of `vectors/crypto/verify/`, here and inside
// workerd, as the Rust crate's `tests/vectors.rs` describes it: whether the signature holds, and
// `wrong_key` where the key is not of the kind the algorithm takes, as the port refuses it.

import { type Bytes, fromBase64, utf8 } from '@nightworksio/lunarlight-bytes';
import { Jwk, fits, fromJws } from '@nightworksio/lunarlight-crypto';

import { type Fields, fields, text } from '../../tools/vectors.ts';
import { ed25519Verifies } from '../src/index.ts';

/** A key handed to an algorithm that does not take its kind, as the port refuses it. */
class WrongKey extends Error {
    readonly kind = 'wrong_key';
}

/** What this package answers for `input`. */
export async function answer(input: Fields): Promise<unknown> {
    fields(input, ['case', 'algorithm', 'key', 'message', 'text', 'signature']);
    const algorithm = fromJws(text(input['algorithm']));
    const key = Jwk.read(JSON.stringify(input['key']));
    if (algorithm === undefined || !fits(algorithm, key.kind())) {
        throw new WrongKey();
    }
    const public_ = key.public();
    if (public_ === undefined) {
        throw new TypeError('a key to verify with has a public half');
    }
    const message = 'text' in input ? utf8(text(input['text'])) : bytes(input['message']);
    return ed25519Verifies(public_, message, bytes(input['signature']));
}

function bytes(value: unknown): Bytes {
    return fromBase64(text(value)) ?? new Uint8Array();
}
