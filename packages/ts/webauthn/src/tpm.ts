// `tpm` (Web Authentication, section 8.3): a Trusted Platform Module describes the key it holds
// (`pubArea`, a `TPMT_PUBLIC`) and signs a structure that names that description and this ceremony
// (`certInfo`, a `TPMS_ATTEST`), with a key its maker certified.
//
// Both structures are read within their own lengths, as TPM 2.0's part 2 writes them, big-endian,
// and nothing may follow either. A key that a TPM signs with carries no symmetric algorithm, and its
// scheme, where it names one, is a signing scheme with its hash.

import { joined, same } from '@nightworksio/lunarlight-bytes';
import {
    type Algorithm,
    type Curve,
    PublicKey,
    type Verify,
    der,
    x509,
} from '@nightworksio/lunarlight-crypto';

import {
    type Signed,
    type Statement,
    type Trust,
    aaguidNotCritical,
    certificates,
    message,
    rooted,
    sameModel,
    signedBy,
    signingAlgorithm,
} from './attestation.ts';
import { refuse } from './error.ts';
import type { Attestation } from './record.ts';

/** What a statement's `ver` names: the TPM specification it is signed under, 2.0. */
const SPECIFICATION = '2.0';

/**
 * What `certInfo` starts with: `TPM_GENERATED_VALUE`, which only the TPM writes into what it signs,
 * so that it signs nothing else that starts the same.
 */
const GENERATED = 0xff544347;

/** The type of an attestation of a key the TPM holds (`TPM_ST_ATTEST_CERTIFY`). */
const CERTIFY = 0x8017;

/** The algorithms of TPM 2.0 read here, by their numbers. */
const RSA = 0x0001;
const NULL = 0x0010;
const RSASSA = 0x0014;
const RSAPSS = 0x0016;
const ECDSA = 0x0018;
const ECC = 0x0023;

/** The curves of TPM 2.0 read here. */
const CURVES: Readonly<Record<number, Curve>> = { 0x0003: 'P-256', 0x0004: 'P-384' };

/** The length of a coordinate on each curve. */
const COORDINATE: Readonly<Record<Curve, number>> = { 'P-256': 32, 'P-384': 48 };

/** The exponent an RSA key has where its `TPMT_PUBLIC` writes 0. */
const DEFAULT_EXPONENT = Uint8Array.of(0x01, 0x00, 0x01);

/** The bytes of the clock and the counts of restarts `certInfo` writes, which nothing here reads. */
const CLOCK_BYTES = 17;

/** The purpose a TPM's attestation key is certified for (`tcg-kp-AIKCertificate`). */
const AIK = '2.23.133.8.3';

/** The subject's other names. */
const SUBJECT_ALTERNATIVE_NAME = '2.5.29.17';

/**
 * The attributes a TPM's certificate names it by in its subject's other names (TPM 2.0's EK
 * profile, section 3.2.9): its maker, its model and its version, by their object identifiers'
 * bytes (2.23.133.2.1, .2 and .3). @internal
 */
export const TPM_ATTRIBUTES: readonly Uint8Array<ArrayBuffer>[] = [1, 2, 3].map((last) =>
    Uint8Array.of(0x67, 0x81, 0x05, 0x02, last),
);

/** A hash TPM 2.0 names, as WebCrypto names it. @internal */
export type Hash = 'SHA-1' | 'SHA-256' | 'SHA-384' | 'SHA-512';

/** The hashes TPM 2.0 numbers. */
const NUMBERED: Readonly<Record<number, Hash>> = {
    0x0004: 'SHA-1',
    0x000b: 'SHA-256',
    0x000c: 'SHA-384',
    0x000d: 'SHA-512',
};

/** The hash each algorithm a TPM signs with signs over, which `extraData` is made with. */
const SIGNED_OVER: Readonly<Partial<Record<Algorithm, Hash>>> = {
    RsaPkcs1Sha1: 'SHA-1',
    RsaPkcs1Sha256: 'SHA-256',
    RsaPssSha256: 'SHA-256',
    EcdsaP256Sha256: 'SHA-256',
    RsaPkcs1Sha384: 'SHA-384',
    RsaPssSha384: 'SHA-384',
    EcdsaP384Sha384: 'SHA-384',
    RsaPkcs1Sha512: 'SHA-512',
    RsaPssSha512: 'SHA-512',
};

/** The hash TPM 2.0 numbers `number`. @internal */
export function numbered(number: number): Hash | undefined {
    return NUMBERED[number];
}

/** The hash `algorithm` signs over: none for a signature a TPM does not make. @internal */
export function signedOver(algorithm: Algorithm): Hash | undefined {
    return SIGNED_OVER[algorithm];
}

/** The hash of `bytes`. @internal */
export async function digest(
    hash: Hash,
    bytes: Uint8Array<ArrayBuffer>,
): Promise<Uint8Array<ArrayBuffer>> {
    return new Uint8Array(await crypto.subtle.digest(hash, bytes));
}

/** Checks a `tpm` statement over `signed`, and its chain to `trust`. */
export async function checkedTpm(
    verify: Verify,
    statement: Statement,
    signed: Signed,
    trust: Trust,
): Promise<Attestation> {
    const { ver, alg, x5c, sig, certInfo, pubArea } = statement;
    if (
        ver !== SPECIFICATION ||
        alg === undefined ||
        x5c === undefined ||
        sig === undefined ||
        certInfo === undefined ||
        pubArea === undefined
    ) {
        return refuse('attestation_statement');
    }
    const [own, chain] = certificates(x5c);
    if (!fits(own)) {
        return refuse('attestation_certificate');
    }
    sameModel(own, signed.aaguid);
    // A TPM signs with RSA over SHA-1 where it was made to, and what it signs is a structure it
    // writes itself, which nobody chooses the start of.
    const algorithm = signingAlgorithm(alg, own.key(), true);
    const hash = signedOver(algorithm) ?? refuse('attestation_algorithm');
    const area = readPublic(pubArea) ?? refuse('pub_area');
    if (!area.key.equals(signed.key.key())) {
        return refuse('attested_key');
    }
    const attested = readAttest(certInfo) ?? refuse('cert_info');
    const name = joined([
        Uint8Array.of(area.nameAlg >> 8, area.nameAlg & 0xff),
        await digest(area.name, pubArea),
    ]);
    if (
        !same(attested.extraData, await digest(hash, message(signed))) ||
        !same(attested.name, name)
    ) {
        return refuse('cert_info');
    }
    await signedBy(verify, algorithm, own.key(), certInfo, sig);
    return rooted(verify, trust, chain, true);
}

/**
 * Whether `own` is a certificate section 8.3.1 lets a TPM attest with: for an empty subject,
 * naming the TPM's maker, model and version among its subject's other names, certified for a TPM's
 * attestation key, no authority by its basic constraints, which only a certificate of version 3
 * has, and naming its model, where it does, in an extension that is not critical.
 */
function fits(own: x509.Certificate): boolean {
    const names = own.extension(SUBJECT_ALTERNATIVE_NAME);
    return (
        own.subject().isEmpty() &&
        names !== undefined &&
        namesTheTpm(names.value()) &&
        own.purposes()?.includes(AIK) === true &&
        own.basicConstraints()?.authority() === false &&
        aaguidNotCritical(own)
    );
}

/**
 * Whether the subject's other names `value` writes hold a directory name with each of the TPM's
 * attributes. Some TPMs write each attribute in a set of its own and some all three in one, so the
 * attributes are looked for across the name's sets. @internal
 */
export function namesTheTpm(value: Uint8Array<ArrayBuffer>): boolean {
    const content = der.whole(value, der.SEQUENCE);
    if (content === undefined) {
        return false;
    }
    const names = new der.Reader(content);
    const found: Uint8Array<ArrayBuffer>[] = [];
    for (let name = names.any(); name !== undefined; name = names.any()) {
        if (name.tag === der.explicit(4)) {
            const oids = attributes(name.content);
            if (oids === undefined) {
                return false;
            }
            found.push(...oids);
        }
    }
    return (
        names.empty() && TPM_ATTRIBUTES.every((wanted) => found.some((oid) => same(oid, wanted)))
    );
}

/** The object identifiers' bytes of the attributes the `Name` `bytes` holds. @internal */
export function attributes(bytes: Uint8Array<ArrayBuffer>): Uint8Array<ArrayBuffer>[] | undefined {
    const sets = new der.Reader(der.whole(bytes, der.SEQUENCE));
    if (der.whole(bytes, der.SEQUENCE) === undefined) {
        return undefined;
    }
    const oids: Uint8Array<ArrayBuffer>[] = [];
    while (!sets.empty()) {
        const set = sets.element(der.SET);
        if (set === undefined) {
            return undefined;
        }
        const pairs = new der.Reader(set);
        while (!pairs.empty()) {
            const pair = new der.Reader(pairs.element(der.SEQUENCE));
            const oid = pair.element(der.OID);
            if (oid === undefined || pair.any() === undefined || !pair.empty()) {
                return undefined;
            }
            oids.push(oid);
        }
    }
    return oids;
}

/** The bytes of a TPM structure, read from the front, each read refused where too few are left. @internal */
export class TpmReader {
    #rest: Uint8Array<ArrayBuffer>;

    constructor(bytes: Uint8Array<ArrayBuffer>) {
        this.#rest = bytes;
    }

    /** The next `length` bytes. */
    take(length: number): Uint8Array<ArrayBuffer> | undefined {
        if (this.#rest.length < length) {
            return undefined;
        }
        const taken = this.#rest.subarray(0, length);
        this.#rest = this.#rest.subarray(length);
        return taken;
    }

    /** The next two bytes, as a number. */
    u16(): number | undefined {
        const bytes = this.take(2);
        return bytes === undefined
            ? undefined
            : new DataView(bytes.buffer, bytes.byteOffset).getUint16(0);
    }

    /** The next four bytes, as a number. */
    u32(): number | undefined {
        const bytes = this.take(4);
        return bytes === undefined
            ? undefined
            : new DataView(bytes.buffer, bytes.byteOffset).getUint32(0);
    }

    /** The bytes of a sized buffer (`TPM2B_`): two bytes of length, then that many. */
    sized(): Uint8Array<ArrayBuffer> | undefined {
        const length = this.u16();
        return length === undefined ? undefined : this.take(length);
    }

    /** Whether a scheme follows: none, or one of `signing` with the hash it signs over. */
    scheme(signing: number): boolean {
        const scheme = this.u16();
        if (scheme === NULL) {
            return true;
        }
        if (scheme === signing || (signing === RSASSA && scheme === RSAPSS)) {
            const hash = this.u16();
            return hash !== undefined && numbered(hash) !== undefined;
        }
        return false;
    }

    /** Whether every byte was read. */
    end(): boolean {
        return this.#rest.length === 0;
    }
}

/** What a `pubArea` describes: the key, and the hash its name is made with. @internal */
export interface Public {
    readonly key: PublicKey;
    readonly nameAlg: number;
    readonly name: Hash;
}

/**
 * The key a `TPMT_PUBLIC` describes: an RSA key or an elliptic curve key on P-256 or P-384, with no
 * symmetric algorithm, and nothing after it. @internal
 */
export function readPublic(area: Uint8Array<ArrayBuffer>): Public | undefined {
    const reader = new TpmReader(area);
    const kind = reader.u16();
    const nameAlg = reader.u16();
    const name = nameAlg === undefined ? undefined : numbered(nameAlg);
    // Its attributes and the policy it is used under are the TPM's.
    if (
        nameAlg === undefined ||
        name === undefined ||
        reader.u32() === undefined ||
        reader.sized() === undefined ||
        reader.u16() !== NULL
    ) {
        return undefined;
    }
    let key: PublicKey | undefined;
    if (kind === RSA) {
        key = rsa(reader);
    } else if (kind === ECC) {
        key = ecc(reader);
    }
    return key !== undefined && reader.end() ? { key, nameAlg, name } : undefined;
}

/** The RSA key the rest of a `TPMT_PUBLIC` describes. */
function rsa(reader: TpmReader): PublicKey | undefined {
    if (!reader.scheme(RSASSA)) {
        return undefined;
    }
    const bits = reader.u16();
    const exponent = reader.take(4);
    const modulus = reader.sized();
    if (exponent === undefined || modulus === undefined || modulus.length * 8 !== bits) {
        return undefined;
    }
    try {
        return PublicKey.rsa(
            modulus,
            exponent.every((byte) => byte === 0) ? DEFAULT_EXPONENT : exponent,
        );
    } catch {
        return undefined;
    }
}

/** The elliptic curve key the rest of a `TPMT_PUBLIC` describes. */
function ecc(reader: TpmReader): PublicKey | undefined {
    if (!reader.scheme(ECDSA)) {
        return undefined;
    }
    const numberedCurve = reader.u16();
    const curve = numberedCurve === undefined ? undefined : CURVES[numberedCurve];
    if (curve === undefined || reader.u16() !== NULL) {
        return undefined;
    }
    const x = coordinate(reader.sized(), curve);
    const y = coordinate(reader.sized(), curve);
    if (x === undefined || y === undefined) {
        return undefined;
    }
    try {
        return PublicKey.ec(curve, joined([Uint8Array.of(0x04), x, y]));
    } catch {
        return undefined;
    }
}

/** A coordinate of a point on `curve`, at the curve's full length: a TPM may leave out the zero bytes it starts with. @internal */
export function coordinate(
    written: Uint8Array<ArrayBuffer> | undefined,
    curve: Curve,
): Uint8Array<ArrayBuffer> | undefined {
    const length = COORDINATE[curve];
    if (written === undefined || written.length > length) {
        return undefined;
    }
    const padded = new Uint8Array(length);
    padded.set(written, length - written.length);
    return padded;
}

/** What a `certInfo` attests: the data the ceremony gave the TPM to sign, and the name of the key it holds. @internal */
export interface Attest {
    readonly extraData: Uint8Array<ArrayBuffer>;
    readonly name: Uint8Array<ArrayBuffer>;
}

/** What a `TPMS_ATTEST` of a key the TPM holds says, where it is one the TPM generated, and nothing follows it. @internal */
export function readAttest(info: Uint8Array<ArrayBuffer>): Attest | undefined {
    const reader = new TpmReader(info);
    if (reader.u32() !== GENERATED || reader.u16() !== CERTIFY) {
        return undefined;
    }
    // Who signed, its clock and its firmware are the TPM's, and may be hidden.
    const signer = reader.sized();
    const extraData = reader.sized();
    const clock = reader.take(CLOCK_BYTES);
    const firmware = reader.take(8);
    const name = reader.sized();
    const qualified = reader.sized();
    return signer !== undefined &&
        extraData !== undefined &&
        clock !== undefined &&
        firmware !== undefined &&
        name !== undefined &&
        qualified !== undefined &&
        reader.end()
        ? { extraData, name }
        : undefined;
}
