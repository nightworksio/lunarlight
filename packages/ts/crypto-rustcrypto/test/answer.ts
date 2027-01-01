// What this package answers for a case of `vectors/crypto/sign/` and `verify/`, here and inside
// workerd, as the Rust crate's `tests/vectors.rs` describes it: the signature, or whether it holds,
// and the refusals of the ports; every case of the agreement, the sealed values, the push messages
// and the coding;
// VAPID's tokens, signed here and checked by the key, since ECDSA's signature is random; the
// chains of `x509/chain/` and the tokens of `x5c/`, whose signatures are checked here; the
// certificates of `x509/make/`, `x509/issue/` and `x509/authority/`, signed here; the bundles of `pkcs12/`, written
// here, and of `pkcs12-read/`, read here; and the keys of `drawn/`, drawn here, each of which signs what its public half then checks, an RSA key held to
// its shape; and the HMACs of `hmac/` and `hmac-holds/`, computed here.

import { type Bytes, utf8 } from '@nightworksio/lunarlight-shared';
import { base64, fromBase64, fromBase64url, fromHex, hex } from '@nightworksio/lunarlight-encoding';
import {
    ALGORITHMS,
    AgreementPrivateKey,
    AgreementPublicKey,
    type Algorithm,
    AuthSecret,
    Claims,
    Compact,
    type DigestHash,
    Jwk,
    type KeyKind,
    PrivateKey,
    PublicKey,
    SealingKey,
    type Sealing,
    SharedKey,
    Subject,
    Subscription,
    VAPID_LIFETIME,
    VapidKey,
    cipherNamed,
    curveOf,
    der,
    digestHashNamed,
    fromJws,
    signatureFromDer,
    vapidAuthorization,
    vapidToken,
    x509,
} from '@nightworksio/lunarlight-crypto';
import { Secret, SecretBytes } from '@nightworksio/lunarlight-secret';

import { type Fields, drawing, fields, list, text } from '../../tools/vectors.ts';
import {
    type Bundling,
    type OldAlgorithm,
    agreed,
    agreementPublic,
    bundled,
    drawn,
    drawnRsa,
    hmac,
    hmacHolds,
    open,
    openCoded,
    openEarlier,
    openPush,
    openUnder,
    publicOf,
    seal,
    sealCoded,
    sealPush,
    sealUnder,
    sign,
    unbundled,
    verify,
} from '../src/index.ts';

/**
 * What each kind of case of the agreement, the sealed values, the push messages and the coding
 * reads of its input.
 */
const READS: Readonly<Record<string, readonly string[]>> = {
    agree: ['private', 'public'],
    'agreement-public': ['private'],
    seal: ['under', 'purpose', 'bound', 'plain', 'drawn', 'cipher'],
    open: ['under', 'purpose', 'bound', 'sealed', 'cipher'],
    'open-earlier': ['under', 'purpose', 'bound', 'sealed', 'cipher'],
    'seal-under': ['key', 'bound', 'plain', 'drawn'],
    'open-under': ['key', 'bound', 'sealed'],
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
        return chained(
            fields(input, [
                'case',
                'chain',
                'roots',
                'now',
                'accepted',
                'keys_dates',
                'roots_dates',
                'ends',
                'lists',
            ]),
        );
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
    if (path.startsWith('x509/make/')) {
        return made(
            fields(input, [
                'case',
                'key',
                'names',
                'common_name',
                'not_before',
                'not_after',
                'purposes',
                'algorithm',
            ]),
        );
    }
    if (path.startsWith('x509/issue/')) {
        return issued(
            fields(input, [
                'case',
                'authority',
                'authority_key',
                'key',
                'names',
                'common_name',
                'not_before',
                'not_after',
                'purposes',
                'algorithm',
            ]),
        );
    }
    if (path.startsWith('x509/authority/')) {
        return owned(
            fields(input, [
                'case',
                'key',
                'common_name',
                'permitted',
                'networks',
                'path_length',
                'not_before',
                'not_after',
                'purposes',
                'algorithm',
            ]),
        );
    }
    if (path.startsWith('pkcs12-read/')) {
        return bundleRead(fields(input, ['case', 'bundle', 'password', 'allowed', 'iterations']));
    }
    if (path.startsWith('pkcs12/')) {
        return bundle(
            fields(input, [
                'case',
                'certificate',
                'key',
                'password',
                'name',
                'iterations',
                'below_floor',
                'drawn',
            ]),
        );
    }
    if (path.startsWith('drawn/')) {
        if ('bits' in input) {
            return drawnRsaKey(fields(input, ['case', 'kind', 'bits']));
        }
        return drawnKey(fields(input, ['case', 'kind', 'drawn']));
    }
    if (path.startsWith('hmac/')) {
        const [hash, key, message] = keyed(
            fields(input, ['case', 'hash', 'key', 'text', 'hex', 'length']),
        );
        const tag = await hmac(key, hash, message);
        const length = input['length'];
        return hex(length === undefined ? tag : tag.subarray(0, Number(length)));
    }
    if (path.startsWith('hmac-holds/')) {
        const [hash, key, message] = keyed(
            fields(input, ['case', 'hash', 'key', 'text', 'hex', 'tag']),
        );
        return hmacHolds(key, hash, message, unhex(text(input['tag'])));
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
    const sealingKey = (): SealingKey => SealingKey.of(SecretBytes.of(bytes(input['key'])));
    const sealing = (): Sealing => ({
        purpose: text(input['purpose']),
        bound: bytes(input['bound']),
        cipher: 'cipher' in input ? (cipherNamed(text(input['cipher'])) ?? never()) : undefined,
    });
    switch (kind) {
        case 'seal':
            return seal(shared(), sealing(), bytes(input['plain']), drawing(text(input['drawn'])));
        case 'open':
            return (await open(shared(), sealing(), bytes(input['sealed']))).expose();
        case 'open-earlier':
            return (await openEarlier(shared(), sealing(), bytes(input['sealed']))).expose();
        case 'seal-under':
            return sealUnder(
                sealingKey(),
                bytes(input['bound']),
                bytes(input['plain']),
                drawing(text(input['drawn'])),
            );
        case 'open-under':
            return (
                await openUnder(sealingKey(), bytes(input['bound']), bytes(input['sealed']))
            ).expose();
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
    if (input['roots_dates'] === false) {
        check = check.ignoringTheRootsDates();
    }
    if (input['ends'] === false) {
        check = check.ignoringExpiry();
    }
    if ('lists' in input) {
        const lists = list(input['lists']);
        check = check.against(lists.map((one) => x509.RevocationList.read(bytes(one))));
    }
    await check.verify(verify, certificates(input['chain']));
    return true;
}

/**
 * What `x509/make/` answers: the certificate's signed part, and its signature where it is not
 * ECDSA's, which is drawn here. Its signature holds by its key over its signed part alone.
 */
async function made(input: Fields): Promise<unknown> {
    const asked = askedFor(input);
    const key = privateOf(input['key']);
    const certificate = await asked.sign(sign, publicOf, key);
    return signedPart(certificate, certificate.key());
}

/**
 * What `x509/issue/` answers, as `x509/make/` does of a certificate its own key signed. It is a
 * chain of itself to the authority alone.
 */
async function issued(input: Fields): Promise<unknown> {
    const asked = askedFor(input);
    const holder = x509.Certificate.read(bytes(input['authority']));
    const certified = PublicKey.fromSpki(bytes(input['key']));
    const authority = x509.Authority.of(holder, privateOf(input['authority_key']));
    const certificate = await authority.issue(sign, publicOf, asked, certified);
    if (!certificate.key().equals(certified)) {
        throw new TypeError('a certificate issued is for the key it was asked for');
    }
    // It is checked at its own first second, which may be before the authority's.
    const check = new x509.Check(
        [holder],
        new Date(certificate.notBefore() * 1000),
    ).ignoringTheRootsDates();
    await check.verify(verify, [certificate]);
    return signedPart(certificate, holder.key());
}

/**
 * What `x509/authority/` answers, as `x509/make/` does of a certificate for a key. It is an
 * authority a certificate is issued under.
 */
async function owned(input: Fields): Promise<unknown> {
    const name = text(input['common_name']);
    const networks = 'networks' in input ? list(input['networks']).map(network) : [];
    let asked =
        input['permitted'] === null
            ? x509.SelfSignedAuthority.ofAnyName(name)
            : x509.SelfSignedAuthority.permitting(
                  name,
                  list(input['permitted']).map(text),
                  networks,
              );
    if ('path_length' in input) {
        asked = asked.withPathLength(Number(input['path_length']));
    }
    if ('not_before' in input) {
        asked = asked.holding(Number(input['not_before']), Number(input['not_after']));
    }
    if ('algorithm' in input) {
        asked = asked.signedUnder(algorithmOf(text(input['algorithm'])));
    }
    if ('purposes' in input) {
        asked = asked.forPurposes(list(input['purposes']).map((one) => purposeOf(text(one))));
    }
    const key = privateOf(input['key']);
    const certificate = await asked.sign(sign, publicOf, key);
    x509.Authority.of(certificate, key);
    return signedPart(certificate, certificate.key());
}

/** The network a case names, its address by its text, and its first bits. */
function network(value: unknown): x509.Network {
    const { address, bits } = value as Fields;
    return x509.Network.of(octets(text(address)), Number(bits));
}

/** The bytes of the address `written`, whose IPv6 groups may be left out at `::`. */
function octets(written: string): Uint8Array {
    if (!written.includes(':')) {
        return Uint8Array.from(written.split('.'), Number);
    }
    const [head = [], tail = []] = written
        .split('::')
        .map((half) => half.split(':').filter((group) => group !== ''));
    const left: string[] = Array.from({ length: 8 - head.length - tail.length }, () => '0');
    return Uint8Array.from(
        [...head, ...left, ...tail].flatMap((group) => {
            const value = Number.parseInt(group, 16);
            return [value >> 8, value & 0xff];
        }),
    );
}

/** The private key `value` is as a JWK. */
function privateOf(value: unknown): PrivateKey {
    return Jwk.readSecret(Secret.of(JSON.stringify(value))).private() ?? never();
}

/** The certificate a case of `x509/make/` or `x509/issue/` asks for. */
function askedFor(input: Fields): x509.SelfSigned {
    let asked = x509.SelfSigned.of(list(input['names']).map(named));
    if ('common_name' in input) {
        asked = asked.withCommonName(text(input['common_name']));
    }
    if ('not_before' in input) {
        asked = asked.holding(Number(input['not_before']), Number(input['not_after']));
    }
    if ('purposes' in input) {
        asked = asked.forPurposes(
            list(input['purposes']).map((purpose) => purposeOf(text(purpose))),
        );
    }
    if ('algorithm' in input) {
        asked = asked.signedUnder(algorithmOf(text(input['algorithm'])));
    }
    return asked;
}

/**
 * The signed part of `certificate`, and its signature where it is not ECDSA's, once that holds by
 * `key` over the signed part alone.
 */
async function signedPart(certificate: x509.Certificate, key: PublicKey): Promise<unknown> {
    const whole = new der.Reader(der.whole(certificate.der(), der.SEQUENCE));
    const signed = whole.any()?.encoded ?? never();
    whole.element(der.SEQUENCE);
    const written = der.bits(whole.element(der.BIT_STRING)) ?? never();
    const algorithm = certificate.signedWith(key) ?? never();
    const curve = curveOf(key.kind());
    const signature = curve === undefined ? written : (signatureFromDer(curve, written) ?? never());
    const holds = (message: Bytes): Promise<boolean> => verify(algorithm, key, message, signature);
    if (!(await holds(signed)) || (await holds(utf8('another message')))) {
        throw new TypeError(
            'a certificate holds by the key that signed it over its signed part alone',
        );
    }
    return { signed: base64(signed), signature: curve === undefined ? base64(written) : null };
}

/** The name a case of `x509/make/` writes: a host's name, or an address's bytes in hex. */
function named(value: unknown): x509.Named {
    const written = fields(value, ['dns', 'address']);
    if ('dns' in written) {
        return x509.Named.dns(text(written['dns']));
    }
    const octets = Uint8Array.from(text(written['address']).match(/../g) ?? [], (pair) =>
        Number.parseInt(pair, 16),
    );
    return x509.Named.address(octets);
}

/** The purpose a case of `x509/make/` names. */
function purposeOf(name: string): x509.Purpose {
    return name === 'server' || name === 'client' ? name : never();
}

/** What `pkcs12/` answers: the bundle, in base64. */
async function bundle(input: Fields): Promise<unknown> {
    const certificate = x509.Certificate.read(bytes(input['certificate']));
    const key = PrivateKey.fromPkcs8(SecretBytes.of(bytes(input['key'])));
    const bundling: Bundling = {
        password: Secret.of(text(input['password'])),
        ...('name' in input ? { name: text(input['name']) } : {}),
        ...('iterations' in input ? { iterations: Number(input['iterations']) } : {}),
        ...(input['below_floor'] === true ? { belowFloor: true } : {}),
    };
    const written = await bundled(certificate, key, bundling, drawing(text(input['drawn'])));
    return base64(written.expose());
}

/** What `pkcs12-read/` answers: the key's PKCS#8 and the certificates, in base64. */
async function bundleRead(input: Fields): Promise<unknown> {
    const allowed = list(input['allowed'] ?? []).map((name) => oldOf(text(name)));
    const read = await unbundled(SecretBytes.of(bytes(input['bundle'])), {
        password: Secret.of(text(input['password'])),
        allowed,
        ...('iterations' in input ? { iterations: Number(input['iterations']) } : {}),
    });
    return {
        key: read.key === undefined ? null : base64(read.key.exposePkcs8()),
        certificates: read.certificates.map((certificate) => base64(certificate.der())),
    };
}

/** The old algorithm a case of `pkcs12-read/` allows. */
function oldOf(name: string): OldAlgorithm {
    return name === 'sha1' || name === 'triple_des' || name === 'rc2' ? name : never();
}

/**
 * What `drawn/` answers: the key drawn and its public half, in hex, once the key has signed a
 * message its public half checks, and no other.
 */
async function drawnKey(input: Fields): Promise<unknown> {
    const kind = text(input['kind']) as KeyKind;
    const key = await drawn(kind, drawing(text(input['drawn'])));
    const half = await publicOf(key);
    const algorithm: Algorithm =
        kind === 'ec_p256' ? 'EcdsaP256Sha256' : kind === 'ec_p384' ? 'EcdsaP384Sha384' : 'Ed25519';
    const message = utf8('a message a key drawn signs');
    const signature = await sign(algorithm, key, message);
    const holds = (message: Bytes): Promise<boolean> => verify(algorithm, half, message, signature);
    if (key.kind() !== kind || !(await holds(message)) || (await holds(utf8('another message')))) {
        throw new TypeError('a key drawn signs what its public half checks, and no other message');
    }
    return { pkcs8: hex(key.exposePkcs8()), spki: hex(half.toSpki()) };
}

/**
 * What `drawn/` answers for an RSA key drawn by its size: its size and its exponent, once it is read
 * back as itself and has signed a message its public half checks, and no other.
 */
async function drawnRsaKey(input: Fields): Promise<unknown> {
    const key = await drawnRsa(Number(input['bits']));
    const again = PrivateKey.fromPkcs8(SecretBytes.of(key.exposePkcs8()));
    const half = await publicOf(key);
    const message = utf8('a message a key drawn signs');
    for (const algorithm of ['RsaPkcs1Sha256', 'RsaPssSha256'] as const) {
        const signature = await sign(algorithm, key, message);
        const holds = (message: Bytes): Promise<boolean> =>
            verify(algorithm, half, message, signature);
        if (!(await holds(message)) || (await holds(utf8('another message')))) {
            throw new TypeError(
                'a key drawn signs what its public half checks, and no other message',
            );
        }
    }
    if (key.kind() !== 'rsa' || hex(again.exposePkcs8()) !== hex(key.exposePkcs8())) {
        throw new TypeError('a key drawn is read back from its PKCS#8 as itself');
    }
    const material = half.material();
    if (material.kind !== 'rsa') {
        throw new TypeError('a key drawn as RSA has an RSA public half');
    }
    return { bits: half.bits(), exponent: hex(material.exponent) };
}

/** The hash, the key and the message of `hmac/` and `hmac-holds/`. */
function keyed(input: Fields): [DigestHash, SharedKey, Bytes] {
    const hash = digestHashNamed(text(input['hash'])) ?? never();
    const key = SharedKey.of(SecretBytes.of(unhex(text(input['key']))));
    const message = 'hex' in input ? unhex(text(input['hex'])) : utf8(text(input['text']));
    return [hash, key, message];
}

/** The bytes the hex `written` holds. */
function unhex(written: string): Bytes {
    return fromHex(written) ?? never();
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
