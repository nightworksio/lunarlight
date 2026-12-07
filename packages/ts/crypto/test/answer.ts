// What this package answers for a vector of `vectors/crypto/algorithm/`, `key/`, `ecdsa/` and the
// Ed25519 cases of `verify/`, here and inside workerd, as the Rust crate's `tests/vectors.rs`
// describes them. Where a private key is read, its public half is worked out by WebCrypto, as the
// Rust runner has the implementation of the ports work it out.

import { type Bytes, base64, fromBase64, hex, utf8 } from '@nightworksio/lunarlight-bytes';
import { Secret } from '@nightworksio/lunarlight-secret';

import { type Fields, fields, text } from '../../tools/vectors.ts';
import {
    type Curve,
    Jwk,
    PrivateKey,
    PublicKey,
    ed25519Verifies,
    fits,
    fromBase64url,
    fromHttp,
    fromJws,
    httpNameOf,
    jwsNameOf,
    keyOf,
    signatureFromDer,
    signatureToDer,
} from '../src/index.ts';

/** A key handed to an algorithm that does not take its kind, as the port refuses it. */
class WrongKey extends Error {
    readonly kind = 'wrong_key';
}

/** What this package answers for `input`, whose `case` says what it asks. */
export async function answer(input: Fields): Promise<unknown> {
    const path = text(input['case']);
    if (path.startsWith('algorithm/')) {
        fields(input, ['case', 'jws', 'http']);
        const found = 'jws' in input ? fromJws(text(input['jws'])) : fromHttp(text(input['http']));
        return found === undefined
            ? null
            : { jws: jwsNameOf(found), http: httpNameOf(found) ?? null, key: keyOf(found) };
    }
    if (path.startsWith('key/public/')) {
        fields(input, ['case', 'form', 'written']);
        return publicKey(text(input['form']), input['written']);
    }
    if (path.startsWith('key/takes/')) {
        fields(input, ['case', 'modulus', 'exponent']);
        return PublicKey.rsa(unhex(text(input['modulus'])), unhex(text(input['exponent']))).takes();
    }
    if (path.startsWith('key/private/')) {
        fields(input, ['case', 'form', 'written']);
        return privateKey(text(input['form']), input['written']);
    }
    if (path.startsWith('ecdsa/from-der/')) {
        fields(input, ['case', 'curve', 'der']);
        const fixed = signatureFromDer(curve(input), unhex(text(input['der'])));
        return fixed === undefined ? null : hex(fixed);
    }
    if (path.startsWith('ecdsa/to-der/')) {
        fields(input, ['case', 'curve', 'fixed']);
        const der = signatureToDer(curve(input), unhex(text(input['fixed'])));
        return der === undefined ? null : hex(der);
    }
    fields(input, ['case', 'algorithm', 'key', 'message', 'text', 'signature']);
    const algorithm = fromJws(text(input['algorithm']));
    const key = Jwk.read(JSON.stringify(input['key']));
    if (algorithm === undefined || !fits(algorithm, key.kind())) {
        throw new WrongKey();
    }
    const message = 'text' in input ? utf8(text(input['text'])) : bytes(input['message']);
    return ed25519Verifies(key.public() ?? never(), message, bytes(input['signature']));
}

function publicKey(form: string, written: unknown): unknown {
    const key =
        form === 'pem'
            ? PublicKey.fromPem(text(written))
            : form === 'spki'
              ? PublicKey.fromSpki(bytes(written))
              : form === 'pkcs1'
                ? PublicKey.fromPkcs1(bytes(written))
                : (Jwk.read(JSON.stringify(written)).public() ?? never());
    // A key that was read is the same key once it is written and read again, in every form.
    const again = [
        PublicKey.fromSpki(key.toSpki()),
        PublicKey.fromPem(key.toPem()),
        Jwk.read(key.toJwk()).public() ?? never(),
    ];
    const pkcs1 = key.toPkcs1();
    if (pkcs1 !== undefined) {
        again.push(PublicKey.fromPkcs1(pkcs1));
    }
    if (!again.every((one) => one.equals(key))) {
        throw new TypeError('a key is another once it is written and read again');
    }
    return { kind: key.kind(), bits: key.bits(), jwk: key.toJwk(), spki: base64(key.toSpki()) };
}

async function privateKey(form: string, written: unknown): Promise<unknown> {
    let key: PrivateKey;
    if (form === 'pem') {
        const pem = fields(written, ['label', 'body']);
        const label = text(pem['label']);
        key = PrivateKey.fromPem(
            Secret.of(`-----BEGIN ${label}-----\n${text(pem['body'])}\n-----END ${label}-----\n`),
        );
    } else if (form === 'jwk') {
        key = Jwk.readSecret(Secret.of(JSON.stringify(written))).private() ?? never();
    } else {
        const der = bytes(written);
        key =
            form === 'pkcs8'
                ? PrivateKey.fromPkcs8(der)
                : form === 'pkcs1'
                  ? PrivateKey.fromPkcs1(der)
                  : PrivateKey.fromSec1(der);
    }
    // The key is the same key once it is written in its armour and read again.
    const again = PrivateKey.fromPem(key.toPem());
    if (hex(again.exposePkcs8()) !== hex(key.exposePkcs8())) {
        throw new TypeError('a private key is another once it is written and read again');
    }
    return { kind: key.kind(), public: (await half(key)).toJwk() };
}

/** The public half of `key`, as WebCrypto works it out. */
async function half(key: PrivateKey): Promise<PublicKey> {
    const kind = key.kind();
    const algorithm =
        kind === 'rsa'
            ? { name: 'RSASSA-PKCS1-v1_5', hash: 'SHA-256' }
            : kind === 'ed25519'
              ? 'Ed25519'
              : { name: 'ECDSA', namedCurve: kind === 'ec_p256' ? 'P-256' : 'P-384' };
    const imported = await crypto.subtle.importKey('pkcs8', key.exposePkcs8(), algorithm, true, [
        'sign',
    ]);
    const jwk = await crypto.subtle.exportKey('jwk', imported);
    const number = (name: string) =>
        fromBase64url(String((jwk as Record<string, unknown>)[name])) ?? new Uint8Array();
    if (kind === 'rsa') {
        return PublicKey.rsa(number('n'), number('e'));
    }
    if (kind === 'ed25519') {
        return PublicKey.ed25519(number('x'));
    }
    const point = Uint8Array.from([0x04, ...number('x'), ...number('y')]);
    return PublicKey.ec(kind === 'ec_p256' ? 'P-256' : 'P-384', point);
}

function curve(input: Fields): Curve {
    const named = text(input['curve']);
    return named === 'P-256' || named === 'P-384' ? named : never();
}

function bytes(value: unknown): Bytes {
    return fromBase64(text(value)) ?? never();
}

function unhex(written: string): Bytes {
    return Uint8Array.from({ length: written.length / 2 }, (_, at) =>
        Number.parseInt(written.slice(2 * at, 2 * at + 2), 16),
    );
}

/** What a vector does not hold, which no answer is made of. */
class Never extends Error {}

function never(): never {
    throw new Never('the vector does not hold what its case asks for');
}
