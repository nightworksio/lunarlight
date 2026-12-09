// What this package answers for an Ed25519 case of `vectors/crypto/verify/`, here and inside
// workerd, as the Rust crate's `tests/vectors.rs` describes it: whether the signature holds, and
// `wrong_key` where the key is not of the kind the algorithm takes, as the port refuses it.

import { type Bytes, base64, fromBase64, utf8 } from '@nightworksio/lunarlight-bytes';
import {
    AgreementPrivateKey,
    AgreementPublicKey,
    AuthSecret,
    Jwk,
    SharedKey,
    Subscription,
    fits,
    fromJws,
} from '@nightworksio/lunarlight-crypto';
import { SecretBytes } from '@nightworksio/lunarlight-secret';

import { type Fields, fields, text } from '../../tools/vectors.ts';
import {
    agreed,
    agreementPublic,
    ed25519Verifies,
    openCoded,
    openPush,
    sealCoded,
    sealPush,
} from '../src/index.ts';

/** A key handed to an algorithm that does not take its kind, as the port refuses it. */
class WrongKey extends Error {
    readonly kind = 'wrong_key';
}

/** What each kind of case of the agreement, the push messages and the coding reads of its input. */
const READS: Readonly<Record<string, readonly string[]>> = {
    agree: ['private', 'public'],
    'agreement-public': ['private'],
    'push-seal': ['public', 'auth', 'plain', 'padding', 'drawn'],
    'push-open': ['private', 'auth', 'sealed'],
    'coded-seal': ['under', 'record_size', 'key_id', 'plain', 'drawn'],
    'coded-open': ['under', 'sealed'],
};

/** The Ed25519 cases of `verify/`, by how their place starts. */
export const ED25519: readonly string[] = ['verify/ed25519/', 'verify/eddsa'];

/**
 * What this package answers for `input`. A case of a kind it does not answer is refused, rather
 * than answered as the one it resembles.
 */
export async function answer(input: Fields): Promise<unknown> {
    const path = text(input['case']);
    const kind = path.split('/')[0] ?? '';
    const reads = READS[kind];
    if (reads !== undefined) {
        return base64(await pushed(kind, fields(input, ['case', ...reads])));
    }
    if (ED25519.some((part) => path.startsWith(part))) {
        return verified(input);
    }
    throw new RangeError(`no case of ${path} is answered here`);
}

/** What this package answers for a case of the agreement, the push messages or the coding. */
async function pushed(kind: string, input: Fields): Promise<Bytes> {
    const number = (name: string): number => Number(input[name]);
    const privateKey = (): AgreementPrivateKey =>
        AgreementPrivateKey.of(SecretBytes.of(bytes(input['private'])));
    const publicKey = (): AgreementPublicKey => AgreementPublicKey.of(bytes(input['public']));
    const auth = (): AuthSecret => AuthSecret.of(SecretBytes.of(bytes(input['auth'])));
    const shared = (): SharedKey => SharedKey.of(SecretBytes.of(bytes(input['under'])));
    switch (kind) {
        case 'agree':
            return (await agreed(privateKey(), publicKey())).exposeBytes();
        case 'agreement-public':
            return (await agreementPublic(privateKey())).bytes();
        case 'push-seal':
            return sealPush(
                new Subscription(publicKey(), auth()),
                bytes(input['plain']),
                number('padding'),
                drawing(text(input['drawn'])),
            );
        case 'push-open':
            return openPush(privateKey(), auth(), bytes(input['sealed']));
        case 'coded-seal':
            return sealCoded(
                shared(),
                number('record_size'),
                bytes(input['key_id']),
                bytes(input['plain']),
                drawing(text(input['drawn'])),
            );
        case 'coded-open':
            return openCoded(shared(), bytes(input['sealed']));
        default:
            throw new RangeError(`no case of ${kind} is answered here`);
    }
}

/** What hands out the bytes the hex `drawn` writes, in order, and no more. */
function drawing(drawn: string): (bytes: Uint8Array<ArrayBuffer>) => void {
    let left = Uint8Array.from(drawn.match(/../g) ?? [], (pair) => Number.parseInt(pair, 16));
    return (asked) => {
        if (left.length < asked.length) {
            throw new RangeError('no more bytes were drawn');
        }
        asked.set(left.subarray(0, asked.length));
        left = left.slice(asked.length);
    };
}

/** What this package answers for an Ed25519 case of `verify/`. */
async function verified(input: Fields): Promise<unknown> {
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
