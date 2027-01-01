// The attestation object, and the formats its statement is checked in, as the Rust crate checks
// them: a statement is read whole, as its format writes it, and each format makes its own checks
// in one order across the formats, the chain last, to the relying party's roots for the format, or
// to those of the authenticator's model where the relying party takes models.
//
// A `compound` statement is a list of 2 to `MOST_STATEMENTS` others, each a map of its format's
// name and its statement and of a format other than `compound`. Section 8.9 of Web Authentication
// leaves to the relying party how many must hold; here every one must, each of a format the
// relying party allows and checked as that format is, to its roots, so that a statement the
// relying party would refuse alone is not taken because another beside it holds. The list is read
// whole, each statement's format read and allowed in turn, before any is checked, and the record
// says what the most of them vouched for.

import { joined, same } from '@nightworksio/lunarlight-shared';
import { Document, type Item } from '@nightworksio/lunarlight-cbor';
import {
    type Algorithm,
    type CoseKey,
    CryptoError,
    type PublicKey,
    type Verify,
    curveOf,
    der,
    fits,
    signatureFromDer,
    x509,
} from '@nightworksio/lunarlight-crypto';

import { checkedAndroid, pastItsEnd } from './android.ts';
import { checkedApple } from './apple.ts';
import { MOST_STATEMENTS } from './bounds.ts';
import { coseAlgorithm } from './encoding.ts';
import { WebAuthnError, readOr, refuse } from './error.ts';
import type { Models, Named } from './models.ts';
import { checkedPacked } from './packed.ts';
import { type Attestation, STRENGTH } from './record.ts';
import {
    FORMATS,
    type Format,
    type Keystore,
    type Settings,
    type Unrooted,
    rootsOf,
} from './settings.ts';
import type { StatusList } from './status.ts';
import { checkedTpm } from './tpm.ts';
import { checkedU2f } from './u2f.ts';

/** The extension a certificate names its authenticator's model in (`id-fido-gen-ce-aaguid`). */
const AAGUID = '1.3.6.1.4.1.45724.1.1.4';

/** The attestation object, read: its format's name, its statement as written, and the authenticator data. */
export interface AttestationObject {
    readonly format: string;
    readonly statement: Uint8Array<ArrayBuffer>;
    readonly authData: Uint8Array<ArrayBuffer>;
}

/**
 * The attestation object `bytes` hold: a CBOR map of `fmt`, a text, `attStmt`, a map, or a list in
 * its place where the format is `compound`, and `authData`, bytes, each once and nothing else,
 * read within the cbor package's own limits, and nothing after it.
 */
export function readAttestationObject(bytes: Uint8Array<ArrayBuffer>): AttestationObject {
    const root = readOr('attestation_object', () => Document.read(bytes).root());
    const entries = root.map() ?? refuse('attestation_object');
    let format: string | undefined;
    let statement: Item | undefined;
    let authData: Uint8Array<ArrayBuffer> | undefined;
    for (const [name, value] of entries.pairs()) {
        const named = name.text();
        if (named === 'fmt') {
            format = value.text();
        } else if (named === 'attStmt') {
            statement = value;
        } else if (named === 'authData') {
            authData = value.bytes();
        } else {
            return refuse('attestation_object');
        }
    }
    const shaped = format === 'compound' ? statement?.array() : statement?.map();
    if (
        format === undefined ||
        statement === undefined ||
        shaped === undefined ||
        authData === undefined
    ) {
        return refuse('attestation_object');
    }
    return { format, statement: statement.raw(), authData };
}

/** What a statement is checked against: the ceremony's data, and the passkey the authenticator data attests. */
export interface Signed {
    /** The authenticator data, as it is written. */
    readonly authData: Uint8Array<ArrayBuffer>;
    /** The SHA-256 of the client data. */
    readonly clientHash: Uint8Array<ArrayBuffer>;
    /** The SHA-256 of the relying party's id the authenticator data names. */
    readonly rpIdHash: Uint8Array<ArrayBuffer>;
    /** The passkey's id. */
    readonly id: Uint8Array<ArrayBuffer>;
    /** The AAGUID of the authenticator's model. */
    readonly aaguid: Uint8Array<ArrayBuffer>;
    /** The passkey's key. */
    readonly key: CoseKey;
    /** The COSE number the passkey's key names its algorithm by. */
    readonly algorithm: number;
}

/** What every format but `fido-u2f` signs or names: the authenticator data, then the client data's hash. */
export function message(signed: Signed): Uint8Array<ArrayBuffer> {
    return joined([signed.authData, signed.clientHash]);
}

/**
 * What a chain is checked to, and what is taken of an attestation: the roots the relying party
 * gives for the format, whether a chain that reaches none is taken, where an Android key may be
 * kept and the status list its chain is checked against, the models it takes in place of the roots,
 * with what the attestation names its own by, and the moment of the ceremony.
 */
export interface Trust {
    readonly roots: readonly x509.Certificate[];
    readonly unrooted: Unrooted;
    readonly keystore: Keystore;
    readonly statusList: StatusList | undefined;
    readonly models: readonly [Models, Named] | undefined;
    readonly now: Date;
}

/** The certificates' bytes an `x5c` holds: the attestation's own, then those of the authorities above it. */
export interface X5c {
    readonly own: Uint8Array<ArrayBuffer>;
    readonly above: readonly Uint8Array<ArrayBuffer>[];
}

/** A statement's members, each read where it is written and is of its type. */
export interface Statement {
    alg?: bigint;
    sig?: Uint8Array<ArrayBuffer>;
    x5c?: X5c;
    ver?: string;
    certInfo?: Uint8Array<ArrayBuffer>;
    pubArea?: Uint8Array<ArrayBuffer>;
}

/**
 * The members of `item`, a map, where each is one of `names` and of its type: `alg` an integer,
 * `ver` a text, `x5c` 1 to `MOST_CHAIN` certificates' bytes, and the rest bytes.
 */
export function readStatement(item: Item, names: readonly string[]): Statement {
    const members = item.map() ?? refuse('attestation_statement');
    const statement: Statement = {};
    for (const [name, value] of members.pairs()) {
        const named = name.text();
        if (named === undefined || !names.includes(named)) {
            return refuse('attestation_statement');
        }
        switch (named) {
            case 'alg':
                statement.alg = value.integer()?.toBigInt() ?? refuse('attestation_statement');
                break;
            case 'sig':
                statement.sig = value.bytes() ?? refuse('attestation_statement');
                break;
            case 'x5c':
                statement.x5c = chain(value) ?? refuse('attestation_statement');
                break;
            case 'ver':
                statement.ver = value.text() ?? refuse('attestation_statement');
                break;
            case 'certInfo':
                statement.certInfo = value.bytes() ?? refuse('attestation_statement');
                break;
            default:
                statement.pubArea = value.bytes() ?? refuse('attestation_statement');
        }
    }
    return statement;
}

/** The `x5c` `item` is: a list of 1 to `MOST_CHAIN` certificates' bytes. */
export function chain(item: Item): X5c | undefined {
    const items = item.array();
    if (items === undefined || items.length > x509.MOST_CHAIN) {
        return undefined;
    }
    const written = items.map((certificate) => certificate.bytes());
    const [own, ...above] = written;
    if (own === undefined || above.includes(undefined)) {
        return undefined;
    }
    return { own, above: above as Uint8Array<ArrayBuffer>[] };
}

/** What a chain of `format` that attests `aaguid` is checked to at `now`, by the relying party of `settings`. */
function trustOf(
    settings: Settings,
    format: Format,
    aaguid: Uint8Array<ArrayBuffer>,
    now: Date,
): Trust {
    return {
        roots: rootsOf(settings, format),
        unrooted: settings.unrooted,
        keystore: settings.keystore,
        statusList: settings.statusList,
        models: settings.models === undefined ? undefined : [settings.models, { aaguid }],
        now,
    };
}

/**
 * Checks the statement of `format`, written as `statement`, over `signed`, each chain to the roots
 * `settings` give for its format at `now`, and says what it vouched for.
 */
export async function checked(
    verify: Verify,
    format: Format,
    statement: Uint8Array<ArrayBuffer>,
    signed: Signed,
    settings: Settings,
    now: Date,
): Promise<Attestation> {
    const root = readOr('attestation_statement', () => Document.read(statement).root());
    if (format !== 'compound') {
        return single(verify, format, root, signed, trustOf(settings, format, signed.aaguid, now));
    }
    const attested: Attestation[] = [];
    for (const [named, item] of compound(root, settings)) {
        const trust = trustOf(settings, named, signed.aaguid, now);
        attested.push(await single(verify, named, item, signed, trust));
    }
    // Each strength is one attestation's, so the strongest of them is the answer.
    return STRENGTH.reduce((strongest, one) => (attested.includes(one) ? one : strongest));
}

/**
 * The statements of the `compound` statement `root`, each with its format: a list of 2 to
 * {@link MOST_STATEMENTS} maps of `fmt`, a text, and `attStmt`, a map, each once and nothing else,
 * each of a format read here that is not `compound` and that `settings` allow.
 */
function compound(root: Item, settings: Settings): [Format, Item][] {
    const items = root.array() ?? refuse('attestation_statement');
    if (items.length < 2 || items.length > MOST_STATEMENTS) {
        return refuse('attestation_statement');
    }
    return items.map((item): [Format, Item] => {
        const members = item.map() ?? refuse('attestation_statement');
        let name: string | undefined;
        let statement: Item | undefined;
        for (const [member, value] of members.pairs()) {
            switch (member.text()) {
                case 'fmt':
                    name = value.text();
                    break;
                case 'attStmt':
                    statement = value.map() === undefined ? undefined : value;
                    break;
                default:
                    return refuse('attestation_statement');
            }
        }
        if (name === undefined || statement === undefined) {
            return refuse('attestation_statement');
        }
        const format = FORMATS.find((known) => known === name) ?? refuse('unsupported_format');
        if (format === 'compound') {
            return refuse('attestation_statement');
        }
        if (!settings.formats.includes(format)) {
            return refuse('format_not_allowed');
        }
        return [format, statement];
    });
}

/**
 * Checks the statement `root` of `format`, which is not `compound`, over `signed`, its chain to
 * what `trust` gives, and says what it vouched for.
 *
 * A relying party that takes models takes only what a root of one vouches for, so a passkey's word
 * for itself, which names whatever model it likes, is refused then, in every statement of a
 * `compound` one too.
 */
async function single(
    verify: Verify,
    format: Format,
    root: Item,
    signed: Signed,
    trust: Trust,
): Promise<Attestation> {
    const attested = await stated(verify, format, root, signed, trust);
    const ofAModel = attested === 'certified' || attested === 'certified_expired';
    return trust.models === undefined || ofAModel ? attested : refuse('model');
}

/** What the statement `root` of `format` vouches for, by the check of its format. */
async function stated(
    verify: Verify,
    format: Format,
    root: Item,
    signed: Signed,
    trust: Trust,
): Promise<Attestation> {
    switch (format) {
        // `compound` never comes here, as `checked` takes it apart into statements of other
        // formats, and would hold none of its own.
        case 'none':
        case 'compound':
            if (root.map()?.pairs().length !== 0) {
                refuse('attestation_statement');
            }
            return 'none';
        case 'packed':
            return checkedPacked(verify, readStatement(root, ['alg', 'sig', 'x5c']), signed, trust);
        case 'tpm':
            return checkedTpm(
                verify,
                readStatement(root, ['ver', 'alg', 'x5c', 'sig', 'certInfo', 'pubArea']),
                signed,
                trust,
            );
        case 'android-key':
            return checkedAndroid(
                verify,
                readStatement(root, ['alg', 'sig', 'x5c']),
                signed,
                trust,
            );
        case 'fido-u2f':
            return checkedU2f(verify, readStatement(root, ['sig', 'x5c']), signed, trust);
        default:
            return checkedApple(verify, readStatement(root, ['x5c']), signed, trust);
    }
}

/** The certificates of an `x5c`, read: the attestation's own, and the whole chain, that one first. */
export function certificates(x5c: X5c): [x509.Certificate, x509.Certificate[]] {
    const read = (bytes: Uint8Array<ArrayBuffer>): x509.Certificate => {
        try {
            return x509.Certificate.read(bytes);
        } catch (error) {
            // A certificate that is not read throws only why.
            throw new WebAuthnError('certificate', error as x509.X509Error);
        }
    };
    const own = read(x5c.own);
    return [own, [own, ...x5c.above.map(read)]];
}

/** Whether the AAGUID `own` names, where it names one, is `aaguid`: an `OCTET STRING` of 16 bytes inside the extension's own. */
export function sameModel(own: x509.Certificate, aaguid: Uint8Array<ArrayBuffer>): void {
    const extension = own.extension(AAGUID);
    if (extension === undefined) {
        return;
    }
    const named = der.whole(extension.value(), der.OCTET_STRING);
    if (named === undefined || !same(named, aaguid)) {
        refuse('aaguid');
    }
}

/** Whether an AAGUID extension `own` carries is one a reader that does not understand it may pass over. */
export function aaguidNotCritical(own: x509.Certificate): boolean {
    return own.extension(AAGUID)?.critical() !== true;
}

/**
 * The algorithm the COSE number `alg` names, where it signs with a key of `key`'s kind: RSA over
 * SHA-1 only where `sha1` says a TPM's attestation may be signed with it, which no other is.
 */
export function signingAlgorithm(alg: bigint, key: PublicKey, sha1 = false): Algorithm {
    const algorithm = coseAlgorithm(alg);
    if (
        algorithm === undefined ||
        !fits(algorithm, key.kind()) ||
        (!sha1 && algorithm === 'RsaPkcs1Sha1')
    ) {
        return refuse('attestation_algorithm');
    }
    return algorithm;
}

/** Checks the attestation's signature `signature` of `bytes` by `key` under `algorithm`. */
export async function signedBy(
    verify: Verify,
    algorithm: Algorithm,
    key: PublicKey,
    bytes: Uint8Array<ArrayBuffer>,
    signature: Uint8Array<ArrayBuffer>,
): Promise<void> {
    if (!(await holds(verify, algorithm, key, bytes, signature))) {
        refuse('attestation_signature');
    }
}

/**
 * What `certificates` vouches for, checked to `trust`'s roots, with the dates of the attestation's
 * own certificate set aside where `dated` is false, as only an Android key's are, whose factory's
 * certificates hold past their end as `pastItsEnd` says: `certified` where it reaches one of them,
 * and `uncertified` where it reaches none and the relying party allows that.
 * A relying party that takes models has it checked to the roots of the attestation's own.
 */
export async function rooted(
    verify: Verify,
    trust: Trust,
    certificates: readonly x509.Certificate[],
    dated = true,
): Promise<Attestation> {
    if (trust.models === undefined) {
        return reached(verify, trust, certificates, dated);
    }
    const [models, named] = trust.models;
    const anchors = models.rootsFor(named, trust.now);
    // A certificate the model lists is an anchor wherever it stands in the chain, compared byte for
    // byte (FIDO Metadata Statement 3.1, `attestationRootCertificates`): what is above it is not
    // read, and one that says it is no authority vouches for itself alone.
    const at = certificates.findIndex((certificate) =>
        anchors.some((anchor) => same(anchor.der(), certificate.der())),
    );
    if (at === 0) {
        return 'certified';
    }
    const roots = anchors.filter((anchor) => anchor.basicConstraints()?.authority() !== false);
    const below = at === -1 ? certificates : certificates.slice(0, at);
    return reached(verify, { ...trust, roots }, below, dated);
}

/** What `certificates` vouches for, checked to `trust`'s roots alone, as {@link rooted} says. */
async function reached(
    verify: Verify,
    trust: Trust,
    certificates: readonly x509.Certificate[],
    dated: boolean,
): Promise<Attestation> {
    const check = new x509.Check(trust.roots, trust.now);
    try {
        await (dated ? check : check.ignoringTheKeysDates()).verify(verify, certificates);
        return 'certified';
    } catch (error) {
        // A check throws only the rule the chain broke.
        const broken = error as x509.ChainError;
        const taken =
            broken.kind === 'out_of_date' && !dated
                ? await pastItsEnd(verify, trust, certificates)
                : undefined;
        if (taken !== undefined) {
            return taken;
        }
        // Whether a root signed it is not known where nobody checks the algorithm it is signed
        // under, which a relying party that takes a chain to none takes too.
        const unrooted = broken.kind === 'no_root' || broken.kind === 'unsupported_algorithm';
        if (unrooted && trust.unrooted === 'allowed') {
            return 'uncertified';
        }
        if (broken.kind === 'no_root') {
            return refuse('no_root');
        }
        throw new WebAuthnError('chain', broken);
    }
}

/**
 * Whether `signature` is `key`'s of `bytes`, under `algorithm`. Web Authentication writes an ECDSA
 * signature as DER, and the ports take `r` and `s` at the length of the curve, so it is converted
 * here; one that is not DER does not hold. A verifier that will not check it throws
 * `unverifiable`.
 */
export async function holds(
    verify: Verify,
    algorithm: Algorithm,
    key: PublicKey,
    bytes: Uint8Array<ArrayBuffer>,
    signature: Uint8Array<ArrayBuffer>,
): Promise<boolean> {
    const curve = curveOf(key.kind());
    const fixed = curve === undefined ? signature : signatureFromDer(curve, signature);
    if (fixed === undefined) {
        return false;
    }
    try {
        return await verify(algorithm, key, bytes, fixed);
    } catch (error) {
        if (error instanceof CryptoError) {
            throw new WebAuthnError('unverifiable', error);
        }
        throw error;
    }
}
