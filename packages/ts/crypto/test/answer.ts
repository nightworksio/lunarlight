// What this package answers for a vector of `vectors/crypto/algorithm/`, `der/`, `der-tag/`, `der-write/`, `pem/`, `cose-key/`, `key/` (a key read raw by its kind or from a secret's text by its algorithm among them),
// `ecdsa/`, `jwk-set/`, `jws/`, `claims/`, `jwt/`, `x509/read/`, `x509/list/`, `x509/points/`, `x509/names/`, `vapid/key/`, `vapid/subject/`, `parts/`,
// `digest/`, `hash/`, `bucket/`, `rollout/`, `jwk-write/`, `password/` and `coded-read/`, here
// and inside workerd, as the Rust crate's `tests/vectors.rs` describes them. Where a private key is read, its public half is worked out by WebCrypto, as the
// Rust runner has the implementation of the ports work it out.

import { type Bytes, same, utf8 } from '@nightworksio/lunarlight-shared';
import { base64, fromBase64, hex } from '@nightworksio/lunarlight-encoding';
import { Secret, SecretBytes } from '@nightworksio/lunarlight-secret';

import { type Fields, fields, list, text } from '../../tools/vectors.ts';
import {
    type Algorithm,
    Compact,
    type Curve,
    Digest,
    type Framing,
    Jwk,
    JwkSet,
    JwtClaims,
    Key,
    type KeyKind,
    Limits,
    Parts,
    PrivateKey,
    PublicKey,
    SharedKey,
    Subject,
    VapidKey,
    bucket,
    coseOf,
    der,
    digestBy,
    digestHashNamed,
    fromBase64url,
    fromCose,
    pem,
    readCoded,
    fromHttp,
    fromJws,
    httpNameOf,
    password,
    jwsNameOf,
    jwtHeader,
    keyOf,
    rollout,
    signs,
    signatureFromDer,
    signatureToDer,
    x509,
    fromHex,
} from '../src/index.ts';

/** What this package answers for `input`, whose `case` says what it asks. */
export async function answer(input: Fields): Promise<unknown> {
    const path = text(input['case']);
    if (path.startsWith('coded-read/')) {
        fields(input, ['case', 'sealed']);
        const read = readCoded(bytes(input['sealed']));
        return read === undefined
            ? null
            : {
                  salt: base64(read.salt),
                  record_size: read.coding.recordSize,
                  key_id: base64(read.coding.keyId),
                  records: base64(read.records),
              };
    }
    if (path.startsWith('password/make/')) {
        fields(input, ['case', 'hashing', 'below_floor', 'password', 'salt']);
        return passwordMade(input);
    }
    if (path.startsWith('password/check/')) {
        fields(input, ['case', 'written', 'password', 'reading']);
        return passwordChecked(input);
    }
    if (path.startsWith('parts/')) {
        fields(input, ['case', 'framing', 'tag', 'parts']);
        const tag = input['tag'] === null ? null : text(input['tag']);
        const parts = new Parts(text(input['framing']) as Framing, tag);
        for (const part of list(input['parts'])) {
            parts.part(text(part));
        }
        return written(parts.digest());
    }
    if (path.startsWith('digest/')) {
        fields(input, ['case', 'text', 'hex']);
        return written(Digest.of('hex' in input ? unhex(text(input['hex'])) : text(input['text'])));
    }
    if (path.startsWith('hash/')) {
        fields(input, ['case', 'hash', 'text', 'hex']);
        const bytes = 'hex' in input ? unhex(text(input['hex'])) : utf8(text(input['text']));
        const hash = digestHashNamed(text(input['hash']));
        return hash === undefined ? null : hex(await digestBy(hash, bytes));
    }
    if (path.startsWith('bucket/')) {
        fields(input, ['case', 'experiment', 'subject', 'count']);
        return bucket(text(input['experiment']), text(input['subject']), Number(input['count']));
    }
    if (path.startsWith('rollout/')) {
        fields(input, ['case', 'name', 'subject', 'percent']);
        return rollout(text(input['name']), text(input['subject']), Number(input['percent']));
    }
    if (path.startsWith('vapid/key/')) {
        fields(input, ['case', 'form', 'written']);
        return vapidKey(text(input['form']), input['written']);
    }
    if (path.startsWith('vapid/subject/')) {
        fields(input, ['case', 'subject']);
        return Subject.of(text(input['subject'])).text();
    }
    if (path.startsWith('jwk-set/')) {
        fields(input, ['case', 'set', 'text', 'limits']);
        return jwkSet(input);
    }
    if (path.startsWith('jwk-write/')) {
        fields(input, ['case', 'keys']);
        return JwkSet.of(list(input['keys']).map((key) => Jwk.read(JSON.stringify(key)))).toJson();
    }
    if (path.startsWith('jws/')) {
        fields(input, ['case', 'token', 'accepted', 'jwks', 'most', 'verify']);
        return jws(input);
    }
    if (path.startsWith('claims/')) {
        fields(input, ['case', 'token']);
        return Compact.read(text(input['token'])).unverifiedClaims();
    }
    if (path.startsWith('jwt/')) {
        fields(input, ['case', 'algorithm', 'key_id', 'typ', 'claims']);
        const keyId = input['key_id'] === undefined ? undefined : text(input['key_id']);
        const typ = input['typ'] === undefined ? undefined : text(input['typ']);
        // Where the crate answers `None`, this package throws a `RangeError`.
        return {
            header: orNull(() => jwtHeader(algorithm(text(input['algorithm'])), keyId, typ)),
            claims: orNull(() =>
                list(input['claims'])
                    .reduce((made: JwtClaims, claim) => {
                        const [name, value] = list(claim);
                        return typeof value === 'string'
                            ? made.text(text(name), value)
                            : made.number(text(name), Number(value));
                    }, new JwtClaims())
                    .written(),
            ),
        };
    }
    if (path.startsWith('x509/read/')) {
        fields(input, ['case', 'der', 'reading']);
        const reading = input['reading'] === undefined ? undefined : text(input['reading']);
        if (reading !== undefined && reading !== 'strict') {
            return never();
        }
        return certificate(bytes(input['der']), reading);
    }
    if (path.startsWith('x509/names/')) {
        fields(input, ['case', 'der']);
        return x509.Certificate.read(bytes(input['der']))
            .alternativeNames()
            .map((name) => [name.kind, borne(name)]);
    }
    if (path.startsWith('x509/list/')) {
        fields(input, ['case', 'der']);
        return revocationList(bytes(input['der']));
    }
    if (path.startsWith('x509/points/')) {
        fields(input, ['case', 'der']);
        return x509.Certificate.read(bytes(input['der'])).revocationPoints();
    }
    if (path.startsWith('algorithm/')) {
        fields(input, ['case', 'jws', 'http', 'cose']);
        const found =
            'jws' in input
                ? fromJws(text(input['jws']))
                : 'http' in input
                  ? fromHttp(text(input['http']))
                  : fromCose(Number(input['cose']));
        return found === undefined
            ? null
            : {
                  jws: jwsNameOf(found) ?? null,
                  http: httpNameOf(found) ?? null,
                  cose: coseOf(found) ?? null,
                  key: keyOf(found),
                  signs: signs(found),
              };
    }
    if (path.startsWith('der/')) {
        fields(input, ['case', 'hex']);
        return derRead(unhex(text(input['hex'])));
    }
    if (path.startsWith('der-tag/')) {
        fields(input, ['case', 'byte']);
        return derTag(Number(input['byte']));
    }
    if (path.startsWith('der-write/')) {
        fields(input, ['case', 'tag', 'parts', 'integer']);
        return derWrite(input);
    }
    if (path.startsWith('pem/armour/')) {
        fields(input, ['case', 'label', 'der']);
        return pem.armour(text(input['label']), fromBase64(text(input['der'])) ?? new Uint8Array());
    }
    if (path.startsWith('pem/private/')) {
        fields(input, ['case', 'der', 'name']);
        return pemPrivate(input);
    }
    if (path.startsWith('pem/unarmour/')) {
        fields(input, ['case', 'text']);
        const read = pem.unarmour(text(input['text']));
        return { label: read.label, der: base64(read.der) };
    }
    if (path.startsWith('cose-key/')) {
        fields(input, ['case', 'hex']);
        return coseKey(unhex(text(input['hex'])));
    }
    if (path.startsWith('key/public/')) {
        fields(input, ['case', 'form', 'written']);
        return publicKey(text(input['form']), input['written']);
    }
    if (path.startsWith('key/raw/')) {
        fields(input, ['case', 'kind', 'raw']);
        return publicAnswer(PublicKey.raw(text(input['kind']) as KeyKind, bytes(input['raw'])));
    }
    if (path.startsWith('key/read/')) {
        fields(input, ['case', 'algorithm', 'written']);
        const written = input['written'];
        const armour = typeof written === 'string' ? written : armoured(written);
        return { kind: Key.read(algorithm(text(input['algorithm'])), Secret.of(armour)).kind() };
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
    fields(input, ['case', 'curve', 'fixed']);
    const der = signatureToDer(curve(input), unhex(text(input['fixed'])));
    return der === undefined ? null : hex(der);
}

/** The attributes of `name` as a vector writes them. */
function attributes(name: x509.Name): unknown[] {
    return name.attributes().map((attribute) => [attribute.oid(), attribute.text() ?? null]);
}

/** What a vector of `x509/names/` writes of the name `name`, beside its kind. */
function borne(name: x509.AlternativeName): unknown {
    switch (name.kind) {
        case 'address':
            return hex(name.octets);
        case 'directory':
            return attributes(name.name);
        case 'other':
            return [name.oid, hex(name.value)];
        case 'x400':
        case 'edi_party':
            return hex(name.content);
        default:
            return name.text;
    }
}

/**
 * What `x509/read/` answers: the certificate `der` is, read as `reading` says or leniently, as the
 * vector writes one.
 */
function certificate(der: Bytes, reading: x509.Reading | undefined): unknown {
    const read = x509.Certificate.read(der, reading);
    // The certificate is the bytes it was read from, and each extension is found by its type.
    if (
        !same(read.der(), der) ||
        read.extensions().some((extension) => read.extension(extension.oid()) !== extension)
    ) {
        return never();
    }
    const constraints = read.basicConstraints();
    return {
        version: read.version(),
        serial: (read.negativeSerial() ? '-' : '') + hex(read.serial()),
        issuer: attributes(read.issuer()),
        subject: attributes(read.subject()),
        not_before: read.notBefore(),
        not_after: read.notAfter(),
        key: base64(read.key().toSpki()),
        extensions: read
            .extensions()
            .map((extension) => [extension.oid(), extension.critical(), hex(extension.value())]),
        basic_constraints:
            constraints === undefined
                ? null
                : {
                      authority: constraints.authority(),
                      longest_path: constraints.longestPath() ?? null,
                  },
        may_sign_certificates: read.maySignCertificates(),
        purposes: read.purposes() ?? null,
    };
}

/** What `x509/list/` answers: the revocation list `der` is, as the vector writes one. */
function revocationList(der: Bytes): unknown {
    const read = x509.RevocationList.read(der);
    return {
        issuer: attributes(read.issuer()),
        this_update: read.thisUpdate(),
        next_update: read.nextUpdate(),
        understood: read.understood(),
        revoked: read.size,
    };
}

/** The set a vector holds, read within its limits. */
function setOf(input: Fields): JwkSet {
    const written = 'text' in input ? text(input['text']) : JSON.stringify(input['set']);
    const limits = 'limits' in input ? fields(input['limits'], ['bytes', 'keys']) : undefined;
    return JwkSet.read(
        written,
        limits === undefined
            ? new Limits()
            : new Limits().bytes(Number(limits['bytes'])).keys(Number(limits['keys'])),
    );
}

/** A key that was read, as `jwk-set/` and `jws/` write it. */
function described(key: Jwk): unknown {
    return { id: key.id() ?? null, kind: key.kind() };
}

function jwkSet(input: Fields): unknown {
    const set = setOf(input);
    const members = (input['set'] as { readonly keys?: unknown } | undefined)?.keys;
    const skipped = (Array.isArray(members) ? (members as unknown[]) : [])
        .filter((member) => {
            try {
                Jwk.read(JSON.stringify(member));
                return false;
            } catch {
                return true;
            }
        })
        .map((member) => {
            const id = (member as Record<string, unknown> | null)?.['kid'];
            return typeof id === 'string' ? id : null;
        });
    if (skipped.length !== set.skipped() || !skipped.every((id) => id === null || set.skips(id))) {
        throw new TypeError('a member is neither read nor passed over');
    }
    return { keys: set.keys().map(described), skipped };
}

async function jws(input: Fields): Promise<unknown> {
    const accepted = list(input['accepted']).map(
        (name): Algorithm => fromJws(text(name)) ?? never(),
    );
    const keys = JwkSet.read(JSON.stringify(input['jwks']));
    const token = Compact.read(
        text(input['token']),
        'most' in input ? Number(input['most']) : undefined,
    );
    const algorithm = token.algorithm(accepted);
    const key = token.key(keys, algorithm);
    if (input['verify'] === true) {
        await token.verify(hmac, algorithm, key);
    }
    return {
        algorithm: jwsNameOf(algorithm),
        key: described(key),
        payload: base64(token.payload()),
    };
}

/**
 * Whether `signature` is the HMAC over SHA-256 of `message` under `key`, as WebCrypto checks it:
 * the cases that check a signature are signed with HS256, which needs no implementation of the
 * ports, whose code is another package's.
 */
async function hmac(
    algorithm: Algorithm,
    key: SharedKey | PublicKey,
    message: Uint8Array<ArrayBuffer>,
    signature: Uint8Array<ArrayBuffer>,
): Promise<boolean> {
    if (algorithm !== 'HmacSha256' || !(key instanceof SharedKey)) {
        throw new TypeError('a case that checks a signature is signed with HS256');
    }
    const imported = await crypto.subtle.importKey(
        'raw',
        key.exposeBytes(),
        { name: 'HMAC', hash: 'SHA-256' },
        false,
        ['verify'],
    );
    return crypto.subtle.verify('HMAC', imported, signature, message);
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
    return publicAnswer(key);
}

/**
 * What a vector of `key/public/` or `key/raw/` answers of `key`, once it is the same key written
 * and read again in every form.
 */
function publicAnswer(key: PublicKey): unknown {
    // A key that was read is the same key once it is written and read again, in every form.
    const again = [PublicKey.fromSpki(key.toSpki()), PublicKey.fromPem(key.toPem())];
    const jwk = key.toJwk();
    if (jwk !== undefined) {
        again.push(Jwk.read(jwk).public() ?? never());
    }
    const pkcs1 = key.toPkcs1();
    if (pkcs1 !== undefined) {
        again.push(PublicKey.fromPkcs1(pkcs1));
    }
    if (!again.every((one) => one.equals(key))) {
        throw new TypeError('a key is another once it is written and read again');
    }
    return { kind: key.kind(), bits: key.bits(), jwk: jwk ?? null, spki: base64(key.toSpki()) };
}

/** What `der/` answers: the elements the reader hands out one after another, and what it left. */
function derRead(bytes: Bytes): unknown {
    const reader = new der.Reader(bytes);
    const elements: unknown[] = [];
    for (let element = reader.any(); element !== undefined; element = reader.any()) {
        elements.push({
            class: der.tagClass(element.tag),
            constructed: der.tagConstructed(element.tag),
            number: der.tagNumber(element.tag),
            content: hex(element.content),
        });
    }
    return { elements, rest: hex(reader.rest()) };
}

/**
 * What `der-tag/` answers: the tag the byte is made into, which `der/` reads alike from the byte
 * with an empty content after it, or nothing where it is no tag alone.
 */
function derTag(byte: number): unknown {
    const made = der.tagFromByte(byte);
    if (made !== new der.Reader(Uint8Array.of(byte, 0)).peek()) {
        throw new TypeError('a tag made from its byte is another than the reader reads');
    }
    return made === undefined
        ? null
        : {
              class: der.tagClass(made),
              constructed: der.tagConstructed(made),
              number: der.tagNumber(made),
          };
}

/** What `der-write/` answers: the element written, which `der/` reads back as it was written. */
function derWrite(input: Fields): unknown {
    if ('integer' in input) {
        return hex(der.integer(unhex(text(input['integer']))));
    }
    const given = input['tag'] as Fields;
    const tag = der.tag(
        text(given['class']) as der.TagClass,
        given['constructed'] === true,
        Number(given['number']),
    );
    const written = der.write(tag, ...list(input['parts']).map((part) => unhex(text(part))));
    const reader = new der.Reader(written);
    if (reader.any()?.tag !== tag || !reader.empty()) {
        throw new Error('what is written is not read back');
    }
    return hex(written);
}

/** What `cose-key/` answers: the key, its algorithm's number, and the bytes it took. */
function coseKey(bytes: Bytes): unknown {
    const read = PublicKey.fromCose(bytes);
    // The bytes it took hold the same key alone.
    const alone = PublicKey.fromCose(bytes.subarray(0, read.length()));
    if (!alone.key().equals(read.key()) || alone.algorithm() !== read.algorithm()) {
        throw new TypeError('the bytes a key took are another key alone');
    }
    return {
        cose: coseOf(read.algorithm()) ?? null,
        kind: read.key().kind(),
        length: read.length(),
        spki: base64(read.key().toSpki()),
    };
}

async function privateKey(form: string, written: unknown): Promise<unknown> {
    const key = readPrivate(form, written);
    // The key is the same key once it is written in its armour and read again.
    const again = PrivateKey.fromPem(key.toPem());
    if (hex(again.exposePkcs8()) !== hex(key.exposePkcs8())) {
        throw new TypeError('a private key is another once it is written and read again');
    }
    return { kind: key.kind(), public: (await half(key)).toJwk() };
}

/** The application server key a vector writes, as its `applicationServerKey`. */
function vapidKey(form: string, written: unknown): string {
    let key: VapidKey;
    if (form === 'pair') {
        const pair = fields(written, ['public', 'private']);
        key = VapidKey.fromBase64url(text(pair['public']), Secret.of(text(pair['private'])));
    } else {
        key = VapidKey.of(readPrivate(form, written));
    }
    // A key is the same key once its private half is read again.
    if (!VapidKey.of(key.private()).public().equals(key.public())) {
        throw new TypeError('a VAPID key is another once its private half is read again');
    }
    return key.applicationServerKey();
}

/** The PEM block of the `label` and `body` a vector writes. */
function armoured(written: unknown): string {
    const pem = fields(written, ['label', 'body']);
    const label = text(pem['label']);
    return `-----BEGIN ${label}-----\n${text(pem['body'])}\n-----END ${label}-----\n`;
}

/** The private key a vector writes in one of the forms a key is read from. */
function readPrivate(form: string, written: unknown): PrivateKey {
    let key: PrivateKey;
    if (form === 'pem') {
        key = PrivateKey.fromPem(Secret.of(armoured(written)));
    } else if (form === 'jwk') {
        key = Jwk.readSecret(Secret.of(JSON.stringify(written))).private() ?? never();
    } else {
        const der = bytes(written);
        key =
            form === 'pkcs8'
                ? PrivateKey.fromPkcs8(SecretBytes.of(der))
                : form === 'pkcs1'
                  ? PrivateKey.fromPkcs1(SecretBytes.of(der))
                  : PrivateKey.fromSec1(SecretBytes.of(der));
    }
    return key;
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
    return fromHex(written) ?? never();
}

/**
 * What `password/make/` answers: the hash made, held to the floor unless the case says
 * `below_floor`, which checks the password it was made of and no other, and is read back as itself.
 */
async function passwordMade(input: Fields): Promise<string> {
    const hashing = fields(input['hashing']) as unknown as password.Hashing;
    const making = input['below_floor'] === true ? password.belowFloor(hashing) : hashing;
    const secret = Secret.of(text(input['password']));
    const made = await password.PasswordHash.salted(making, secret, unhex(text(input['salt'])));
    // The other password differs in its first byte, which bcrypt reads of one of any length.
    const other = Secret.of(`.${secret.expose()}`);
    if (!(await made.verifies(secret)) || (await made.verifies(other))) {
        throw new TypeError('the hash made does not check the password it was made of alone');
    }
    const written = made.written().expose();
    const iterations =
        hashing.name === 'qt-pbkdf2-sha512' ? hashing.iterations : password.QT_ITERATIONS;
    if (!password.PasswordHash.read(written, new password.Limits(), iterations).sameAs(made)) {
        throw new TypeError('the hash made is not read back as itself');
    }
    return written;
}

/** The names `password/check/` gives the bounds a hash is read within, each one's setter here. */
const BOUNDS = ['memory', 'passes', 'lanes', 'cost'] as const;

/**
 * What `password/check/` answers: how the hash was made, whether the password checks against it,
 * and the hash written back. The case reads it within the default limits, each moved where it
 * names it, and a Qt hash at the iterations it names or the default.
 */
async function passwordChecked(input: Fields): Promise<unknown> {
    const given = fields(input['reading'] ?? {}, [...BOUNDS, 'qt_iterations']);
    let limits = new password.Limits();
    for (const bound of BOUNDS) {
        if (given[bound] !== undefined) {
            limits = limits[bound](Number(given[bound]));
        }
    }
    const qt = given['qt_iterations'];
    const iterations = qt === undefined ? password.QT_ITERATIONS : Number(qt);
    const read = password.PasswordHash.read(text(input['written']), limits, iterations);
    return {
        hashing: read.hashing(),
        verifies: await read.verifies(Secret.of(text(input['password']))),
        written: read.written().expose(),
    };
}

/** What a vector does not hold, which no answer is made of. */
class Never extends Error {}

function never(): never {
    throw new Never('the vector does not hold what its case asks for');
}

/** A digest as `parts/` and `digest/` write one, whole and half. */
function written(digest: Digest): { hex: string; half: string } {
    return { hex: digest.hex(), half: digest.halfHex() };
}

/**
 * What `pem/private/` answers: the label and the lines of the block between its `BEGIN` and its
 * `END`, and how the secret it is in is shown.
 */
function pemPrivate(input: Fields): unknown {
    const der = fromBase64(text(input['der'])) ?? new Uint8Array();
    const name = input['name'] === undefined ? undefined : text(input['name']);
    const block = pem.armourPrivate(new SecretBytes(der, name));
    const lines = block.expose().split('\n');
    const [ending, end] = [lines.pop(), lines.pop()];
    const label = /^-----BEGIN (.*)-----$/.exec(lines.shift() ?? '')?.[1];
    if (ending !== '' || end !== `-----END ${label ?? ''}-----` || lines.join('') !== base64(der)) {
        throw new TypeError('the block is not the DER between a BEGIN and an END of its label');
    }
    return { label, lines, shown: block.redacted() };
}

/** The algorithm a vector names: by its JWS name, or by its name here where JWS gives it none. */
function algorithm(name: string): Algorithm {
    return fromJws(name) ?? (name as Algorithm);
}

/** What `written` answers, or `null` where it throws a `RangeError`. */
function orNull(written: () => string): string | null {
    try {
        return written();
    } catch (error) {
        if (error instanceof RangeError) {
            return null;
        }
        throw error;
    }
}
