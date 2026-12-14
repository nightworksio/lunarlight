// What this package answers for a case of `vectors/crypto/sign/` and `verify/`, here and inside
// workerd, as the Rust crate's `tests/vectors.rs` describes it: the signature, or whether it holds,
// and the refusals of the ports; every case of the agreement, the sealed values, the push messages
// and the coding;
// VAPID's tokens, signed here and checked by the key, since ECDSA's signature is random; and the
// chains of `x509/chain/` and the tokens of `x5c/`, whose signatures are checked here.

import { type Bytes, base64, fromBase64, utf8 } from '@nightworksio/lunarlight-bytes';
import {
    AgreementPrivateKey,
    AgreementPublicKey,
    AuthSecret,
    Claims,
    Compact,
    Jwk,
    PublicKey,
    SharedKey,
    Subject,
    Subscription,
    VAPID_LIFETIME,
    type Sealing,
    cipherNamed,
    VapidKey,
    fromBase64url,
    ALGORITHMS,
    type Algorithm,
    fromJws,
    vapidAuthorization,
    vapidToken,
    x509,
} from '@nightworksio/lunarlight-crypto';
import { Secret, SecretBytes } from '@nightworksio/lunarlight-secret';

import { type Fields, drawing, fields, list, text } from '../../tools/vectors.ts';
import {
    agreed,
    agreementPublic,
    open,
    openCoded,
    openPush,
    publicOf,
    seal,
    sealCoded,
    sealPush,
    sign,
    verify,
} from '../src/index.ts';

/**
 * What each kind of case of the agreement, the sealed values, the push messages and the coding
 * reads of its input.
 */
const READS: Readonly<Record<string, readonly string[]>> = {
    agree: ['private', 'public'],
    'agreement-public': ['private'],
    seal: ['under', 'purpose', 'bound', 'plain', 'nonce', 'cipher'],
    open: ['under', 'purpose', 'bound', 'sealed', 'cipher'],
    'push-seal': ['public', 'auth', 'plain', 'padding', 'drawn'],
    'push-open': ['private', 'auth', 'sealed'],
    'coded-seal': ['under', 'record_size', 'key_id', 'plain', 'drawn'],
    'coded-open': ['under', 'sealed'],
};

/** The cases of the ports that sign and verify, by how their place starts. */
export const SIGNATURES: readonly string[] = [
    'sign/',
    'verify/',
    'vapid/token/',
    'x509/chain/',
    'x5c/',
];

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
    if (path.startsWith('sign/')) {
        return signed(input);
    }
    if (path.startsWith('verify/')) {
        return verified(input);
    }
    if (path.startsWith('x509/chain/')) {
        return chained(fields(input, ['case', 'chain', 'roots', 'now', 'accepted', 'keys_dates']));
    }
    if (path.startsWith('x5c/')) {
        fields(input, ['case', 'token', 'algorithm', 'roots', 'now']);
        const check = new x509.Check(certificates(input['roots']), moment(input));
        const own = await Compact.read(text(input['token'])).verifyChained(
            verify,
            algorithmOf(text(input['algorithm'])),
            check,
        );
        return base64(own.der());
    }
    if (path.startsWith('vapid/token/')) {
        return vapid(fields(input, ['case', 'key', 'audience', 'subject', 'now', 'lifetime']));
    }
    throw new RangeError(`no case of ${path} is answered here`);
}

/**
 * What this package answers for a case of the agreement, the sealed values, the push messages or
 * the coding.
 */
async function pushed(kind: string, input: Fields): Promise<Bytes> {
    const number = (name: string): number => Number(input[name]);
    const privateKey = (): AgreementPrivateKey =>
        AgreementPrivateKey.of(SecretBytes.of(bytes(input['private'])));
    const publicKey = (): AgreementPublicKey => AgreementPublicKey.of(bytes(input['public']));
    const auth = (): AuthSecret => AuthSecret.of(SecretBytes.of(bytes(input['auth'])));
    const shared = (): SharedKey => SharedKey.of(SecretBytes.of(bytes(input['under'])));
    const sealing = (): Sealing => ({
        purpose: text(input['purpose']),
        bound: bytes(input['bound']),
        cipher: 'cipher' in input ? (cipherNamed(text(input['cipher'])) ?? never()) : undefined,
    });
    switch (kind) {
        case 'seal':
            return seal(
                shared(),
                sealing(),
                bytes(input['plain']),
                drawing(text(input['nonce'])),
            );
        case 'open':
            return (await open(shared(), sealing(), bytes(input['sealed']))).expose();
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

/**
 * What this package answers for a case of `sign/`: the signature, where the algorithm makes the
 * same one every time, and otherwise one that holds by the key's public half and for no other
 * message.
 */
async function signed(input: Fields): Promise<unknown> {
    fields(input, ['case', 'algorithm', 'key', 'message', 'text']);
    const algorithm = algorithmOf(text(input['algorithm']));
    const key = Jwk.read(JSON.stringify(input['key']));
    const signing = key.signing() ?? never();
    const message = messageOf(input);
    const signature = await sign(algorithm, signing, message);
    // RSA-PSS and ECDSA may draw, and are checked rather than compared.
    if (!/^(?:RsaPss|Ecdsa)/.test(algorithm)) {
        return base64(signature);
    }
    if (signing instanceof SharedKey) {
        return never();
    }
    const half = await publicOf(signing);
    if (
        !(await verify(algorithm, half, message, signature)) ||
        (await verify(algorithm, half, utf8('another message'), signature))
    ) {
        throw new TypeError('a signature holds by its public half and for its message alone');
    }
    return null;
}

/**
 * What this package answers for a case of `vapid/token/`: the texts the token signs, once its
 * signature holds by the key's public half and the authorization carries it.
 */
async function vapid(input: Fields): Promise<unknown> {
    const pair = fields(input['key'], ['public', 'private']);
    const key = VapidKey.fromBase64url(text(pair['public']), Secret.of(text(pair['private'])));
    const subject = Subject.of(text(input['subject']));
    const lifetime = 'lifetime' in input ? Number(input['lifetime']) : VAPID_LIFETIME;
    const claims = Claims.of(
        text(input['audience']),
        subject,
        new Date(text(input['now'])),
        lifetime,
    );
    const token = await vapidToken(sign, key, claims);
    const read = Compact.read(token.expose());
    const message = utf8(read.signingInput());
    if (
        !(await verify('EcdsaP256Sha256', key.public(), message, read.signature())) ||
        (await verify(
            'EcdsaP256Sha256',
            key.public(),
            utf8('another message'),
            read.signature(),
        )) ||
        vapidAuthorization(token, key).expose() !==
            `vapid t=${token.expose()}, k=${key.applicationServerKey()}`
    ) {
        throw new TypeError('a token holds by its key and is carried with it');
    }
    const decoded = new TextDecoder().decode(
        fromBase64url(read.signingInput().split('.')[0] ?? ''),
    );
    return { header: decoded, claims: new TextDecoder().decode(read.payload()) };
}

/**
 * What this package answers for a case of `verify/`: whether the signature holds. The key is a
 * JWK, or where JWK writes none, as for ML-DSA, the `SubjectPublicKeyInfo` in `spki`.
 */
async function verified(input: Fields): Promise<unknown> {
    fields(input, ['case', 'algorithm', 'key', 'spki', 'message', 'text', 'signature']);
    const algorithm = algorithmOf(text(input['algorithm']));
    const key =
        'spki' in input
            ? PublicKey.fromSpki(bytes(input['spki']))
            : Jwk.read(JSON.stringify(input['key'])).verifying();
    return verify(algorithm, key, messageOf(input), bytes(input['signature']));
}

/** What `x509/chain/` answers: that the chain vouches for its key. */
async function chained(input: Fields): Promise<unknown> {
    let check = new x509.Check(certificates(input['roots']), moment(input));
    if ('accepted' in input) {
        check = check.accepting(list(input['accepted']).map((name) => algorithmOf(text(name))));
    }
    if (input['keys_dates'] === false) {
        check = check.ignoringTheKeysDates();
    }
    await check.verify(verify, certificates(input['chain']));
    return true;
}

/** The certificates `value` lists, each in base64. */
function certificates(value: unknown): x509.Certificate[] {
    return list(value).map((written) => x509.Certificate.read(bytes(written)));
}

/** The moment of a check, given in seconds since the Unix epoch. */
function moment(input: Fields): Date {
    return new Date(Number(input['now']) * 1000);
}

/** The message a vector signs: its bytes, or its text as it is. */
function messageOf(input: Fields): Bytes {
    return 'text' in input ? utf8(text(input['text'])) : bytes(input['message']);
}

/** What a vector does not hold, which no answer is made of. */
function never(): never {
    throw new TypeError('the vector does not hold what its case asks for');
}

function bytes(value: unknown): Bytes {
    return fromBase64(text(value)) ?? new Uint8Array();
}

/**
 * The algorithm JWS names `name`, or where it names none, the one of that name in the Rust crate,
 * which this package names it by too.
 */
function algorithmOf(name: string): Algorithm {
    return fromJws(name) ?? ALGORITHMS.find((algorithm) => algorithm === name) ?? never();
}
