// X.509 certificates (RFC 5280), read within bounds, and a chain of them checked to roots the
// caller gives, its signatures through the implementation of the ports a caller hands over, as the
// Rust crate's `crypto::x509` reads and checks them.
//
// A certificate is read whole, in DER's one spelling: version 1 or 3, a serial number of at most 20
// bytes, the algorithm it is signed under named the same inside the signed part as outside it, the
// issuer and the subject, the dates it holds between, its key, which must be one `PublicKey` reads,
// and in version 3 its extensions, no one of them twice. The basic constraints, the key usage and
// the extended key usage are read as they are read, so a certificate that writes one of them
// wrongly is refused whether it marks it critical or not.
//
// A certificate signed under an algorithm not named in `ACCEPTED` or RSA over SHA-1, RSASSA-PSS
// among them, is read, and signs nothing a chain is checked with: no authenticator or root checked
// here signs under RSASSA-PSS, and it is checked once one does.
//
// A chain is refused by the first rule it breaks, in one order, so that every implementation names
// the same one:
//
// 1. It holds at least one certificate, the key's own first, and at most `MOST_CHAIN`.
// 2. No certificate marks critical an extension that is not understood here. Name, policy and
//    any-policy constraints are read by no one here, so a certificate that marks one critical is
//    refused rather than read as though it were met.
// 3. Each certificate holds at the moment of checking, but the key's own where the caller sets its
//    dates aside: a phone writes the dates of its key's certificate, and no authority vouched for
//    them.
// 4. Each certificate is issued by the next, under its name; that one is an authority by its basic
//    constraints, may sign certificates where it says what it may do, and holds to the length of
//    path it allows; and it signed the one below under an algorithm the caller accepts.
// 5. The last is signed, under its issuer's name, by one of the roots, whether it is a certificate
//    the root issued or an issue of the root itself. The key's own certificate is never its own
//    anchor: one that has a root's name and key is that root, and vouches for no key.
//
// The roots are held to no dates. A root is a trust anchor the caller chose, a name and a key, and
// not a certificate the chain relies on for its validity (RFC 5280, section 6.1.1, takes the
// anchor's name and key alone), so one past its own dates still anchors a chain.
//
// Nothing here asks anybody anything: no revocation list is fetched, and the roots are the caller's.

import { type Bytes, same, textOf } from '@nightworksio/lunarlight-bytes';

import { type Algorithm, type KeyKind, curveOf } from './algorithm.ts';
import {
    BIT_STRING,
    BOOLEAN,
    GENERALIZED_TIME,
    IA5_STRING,
    INTEGER,
    NULL,
    OCTET_STRING,
    OID,
    PRINTABLE_STRING,
    Reader,
    SEQUENCE,
    SET,
    UTC_TIME,
    UTF8_STRING,
    bits,
    explicit,
    implicit,
    unsigned,
    whole,
} from './der.ts';
import { signatureFromDer } from './ecdsa.ts';
import type { Verify } from './jws.ts';
import { PublicKey } from './public.ts';

/**
 * The most bytes a certificate is read from: room for one that carries the longest ML-DSA key and
 * is signed by another, near 7.5 KiB, twice.
 */
export const MOST_CERTIFICATE_BYTES: number = 16 * 1024;

/** The most certificates a chain holds, a root at its end included. */
export const MOST_CHAIN = 10;

/** The most extensions a certificate carries, and the most attributes a name holds. */
export const MOST_PARTS = 64;

/** The most bytes of a serial number (RFC 5280, section 4.1.2.2). */
const MOST_SERIAL_BYTES = 20;

/** The extensions read here, by their object identifiers. */
const BASIC_CONSTRAINTS = '2.5.29.19';
const KEY_USAGE = '2.5.29.15';
const EXTENDED_KEY_USAGE = '2.5.29.37';

/**
 * The extensions a certificate may mark critical: those read here, the subject's other names, which
 * a format that reads them holds a certificate to, the policies, which nothing is asked of, and the
 * identifiers of the keys, which only help find an issuer.
 */
const UNDERSTOOD: readonly string[] = [
    BASIC_CONSTRAINTS,
    KEY_USAGE,
    EXTENDED_KEY_USAGE,
    '2.5.29.17',
    '2.5.29.32',
    '2.5.29.14',
    '2.5.29.35',
];

/** The bit of a key usage that lets a key sign certificates. */
const KEY_CERT_SIGN = 0x04;

/** The tags a name's value is text under. */
const TEXT: readonly number[] = [UTF8_STRING, PRINTABLE_STRING, IA5_STRING];

/** Why a certificate is not read, by its name in every language. */
export type X509Reason = 'too_large' | 'malformed' | 'unreadable_key';

const X509_SAYS: Readonly<Record<X509Reason, string>> = {
    too_large: 'the certificate is larger than a certificate is read from',
    malformed: 'the bytes are not one X.509 certificate in DER',
    unreadable_key: "the certificate's key is not one that is read here",
};

/**
 * Why a certificate is not read: `too_large` past {@link MOST_CERTIFICATE_BYTES} or
 * {@link MOST_PARTS}; `unreadable_key` where its key is not one that is read here; and `malformed`
 * where it is not one certificate as the module says.
 */
export class X509Error extends Error {
    override readonly name = 'X509Error';
    /** Why, by the name a vector expects. */
    readonly kind: X509Reason;

    constructor(kind: X509Reason) {
        super(X509_SAYS[kind]);
        this.kind = kind;
    }
}

/** Why a chain does not vouch for its key, by its name in every language. */
export type ChainReason =
    | 'empty'
    | 'too_long'
    | 'critical_extension'
    | 'out_of_date'
    | 'unlinked'
    | 'not_an_authority'
    | 'path_too_long'
    | 'unaccepted_algorithm'
    | 'unsigned'
    | 'no_root';

const CHAIN_SAYS: Readonly<Record<ChainReason, string>> = {
    empty: 'the chain holds no certificate',
    too_long: 'the chain holds more certificates than a chain is read with',
    critical_extension:
        'a certificate of the chain marks critical an extension that is not understood',
    out_of_date: 'a certificate of the chain does not hold at this moment',
    unlinked: 'a certificate of the chain is not issued by the next one',
    not_an_authority:
        'a certificate of the chain signed another without being an authority that may',
    path_too_long: 'an authority of the chain signed below more authorities than it allows',
    unaccepted_algorithm:
        'a certificate of the chain is signed under an algorithm that is not accepted',
    unsigned: 'a certificate of the chain is not signed by its issuer',
    no_root: 'the chain does not end in a certificate one of the roots signed',
};

/** Why a chain does not vouch for its key, by the first rule it breaks. */
export class ChainError extends Error {
    override readonly name = 'ChainError';
    /** Why, by the name a vector expects. */
    readonly kind: ChainReason;

    constructor(kind: ChainReason) {
        super(CHAIN_SAYS[kind]);
        this.kind = kind;
    }
}

/**
 * What a certificate's signature algorithm names: the scheme and its hash, which with the issuer's
 * key is an algorithm; `other` for one not read here, such as RSASSA-PSS, whose parameters say
 * which hash.
 */
type Signed =
    | 'rsa-sha1'
    | 'rsa-sha256'
    | 'rsa-sha384'
    | 'rsa-sha512'
    | 'ecdsa-sha256'
    | 'ecdsa-sha384'
    | 'ed25519'
    | 'ml-dsa-44'
    | 'ml-dsa-65'
    | 'ml-dsa-87'
    | 'other';

/** The algorithms by their object identifiers. */
const SIGNED: Readonly<Record<string, Signed>> = {
    '1.2.840.113549.1.1.5': 'rsa-sha1',
    '1.2.840.113549.1.1.11': 'rsa-sha256',
    '1.2.840.113549.1.1.12': 'rsa-sha384',
    '1.2.840.113549.1.1.13': 'rsa-sha512',
    '1.2.840.10045.4.3.2': 'ecdsa-sha256',
    '1.2.840.10045.4.3.3': 'ecdsa-sha384',
    '1.3.101.112': 'ed25519',
    '2.16.840.1.101.3.4.3.17': 'ml-dsa-44',
    '2.16.840.1.101.3.4.3.18': 'ml-dsa-65',
    '2.16.840.1.101.3.4.3.19': 'ml-dsa-87',
};

/**
 * The algorithm a key of each kind signs under each name, where it is one: ECDSA is named by its
 * hash alone, and the curve is the key's.
 */
const SIGNS: Readonly<Partial<Record<Signed, Partial<Record<KeyKind, Algorithm>>>>> = {
    'rsa-sha1': { rsa: 'RsaPkcs1Sha1' },
    'rsa-sha256': { rsa: 'RsaPkcs1Sha256' },
    'rsa-sha384': { rsa: 'RsaPkcs1Sha384' },
    'rsa-sha512': { rsa: 'RsaPkcs1Sha512' },
    'ecdsa-sha256': { ec_p256: 'EcdsaP256Sha256', ec_p384: 'EcdsaP384Sha256' },
    'ecdsa-sha384': { ec_p256: 'EcdsaP256Sha384', ec_p384: 'EcdsaP384Sha384' },
    ed25519: { ed25519: 'Ed25519' },
    'ml-dsa-44': { ml_dsa_44: 'MlDsa44' },
    'ml-dsa-65': { ml_dsa_65: 'MlDsa65' },
    'ml-dsa-87': { ml_dsa_87: 'MlDsa87' },
};

/**
 * The algorithm an `AlgorithmIdentifier` whose content is `content` names. An RSA algorithm takes a
 * `NULL` or no parameters, as RFC 4055 lets a writer write either; every other takes none.
 */
function signedOf(content: Bytes): Signed | undefined {
    const reader = new Reader(content);
    const named = dotted(reader.element(OID));
    if (named === undefined) {
        return undefined;
    }
    const signed = Object.hasOwn(SIGNED, named) ? SIGNED[named] : undefined;
    if (signed === undefined) {
        return 'other';
    }
    if (signed.startsWith('rsa-') && (reader.optional(NULL)?.length ?? 0) > 0) {
        return undefined;
    }
    return reader.empty() ? signed : undefined;
}

/** One attribute of a name: its type and its value. */
export class Attribute {
    readonly #oid: string;
    readonly #tag: number;
    readonly #value: Bytes;

    constructor(oid: string, tag: number, value: Bytes) {
        this.#oid = oid;
        this.#tag = tag;
        this.#value = value;
    }

    /** The attribute's type, as dotted decimal, `2.5.4.3` for a common name. */
    oid(): string {
        return this.#oid;
    }

    /** The tag the value is written under. */
    tag(): number {
        return this.#tag;
    }

    /** The value's content, as it is written, a copy. */
    value(): Bytes {
        return this.#value.slice();
    }

    /** The value as text, where it is a `UTF8String`, a `PrintableString` or an `IA5String` that holds text. */
    text(): string | undefined {
        return TEXT.includes(this.#tag) ? textOf(this.#value) : undefined;
    }
}

/** A name, an issuer's or a subject's: the bytes it is written as, which one name is matched to another by, and the attributes it holds. */
export class Name {
    readonly #der: Bytes;
    readonly #attributes: readonly Attribute[];

    private constructor(der: Bytes, attributes: readonly Attribute[]) {
        this.#der = der;
        this.#attributes = attributes;
    }

    /** The name whose `SEQUENCE` is `der`, and has the content `content`. */
    static read(der: Bytes, content: Bytes): Name | undefined {
        const attributes: Attribute[] = [];
        const names = new Reader(content);
        while (!names.empty()) {
            const written = names.element(SET);
            // A relative name holds at least one attribute.
            if (written === undefined || written.length === 0) {
                return undefined;
            }
            const set = new Reader(written);
            while (!set.empty()) {
                const pair = set.element(SEQUENCE);
                if (pair === undefined) {
                    return undefined;
                }
                const reader = new Reader(pair);
                const oid = dotted(reader.element(OID));
                const value = reader.any();
                if (oid === undefined || value === undefined || !reader.empty()) {
                    return undefined;
                }
                attributes.push(new Attribute(oid, value.tag, value.content));
            }
        }
        return new Name(der, attributes);
    }

    /** The name as it is written, a `SEQUENCE` of sets of attributes, a copy. */
    der(): Bytes {
        return this.#der.slice();
    }

    /** Every attribute of the name, in the order it is written. */
    attributes(): readonly Attribute[] {
        return this.#attributes;
    }

    /** The text of the first attribute of the type `oid`, where it is text. */
    text(oid: string): string | undefined {
        return this.#attributes.find((attribute) => attribute.oid() === oid)?.text();
    }

    /** Whether the name holds no attribute. */
    isEmpty(): boolean {
        return this.#attributes.length === 0;
    }

    /** Whether `other` is written as the same bytes. */
    is(other: Name): boolean {
        return same(this.#der, other.#der);
    }
}

/** One extension of a certificate: its type, whether it is critical, and the bytes of its value. */
export class Extension {
    readonly #oid: string;
    readonly #critical: boolean;
    readonly #value: Bytes;

    constructor(oid: string, critical: boolean, value: Bytes) {
        this.#oid = oid;
        this.#critical = critical;
        this.#value = value;
    }

    /** The extension's type, as dotted decimal. */
    oid(): string {
        return this.#oid;
    }

    /** Whether a reader that does not understand it must refuse the certificate. */
    critical(): boolean {
        return this.#critical;
    }

    /** The DER the extension's `OCTET STRING` holds, a copy. */
    value(): Bytes {
        return this.#value.slice();
    }
}

/** What a certificate's basic constraints say: whether it is an authority, and how many authorities it may sign below it. */
export class BasicConstraints {
    readonly #authority: boolean;
    readonly #longest: number | undefined;

    constructor(authority: boolean, longest: number | undefined) {
        this.#authority = authority;
        this.#longest = longest;
    }

    /** Whether the certificate is an authority's. */
    authority(): boolean {
        return this.#authority;
    }

    /** The most authorities that may stand between it and a key's own certificate, where it limits them. */
    longestPath(): number | undefined {
        return this.#longest;
    }
}

/** What a certificate is read into, but for its bytes. */
interface Parts {
    readonly signed: Bytes;
    readonly version: number;
    readonly serial: Bytes;
    readonly signedWith: Signed;
    readonly issuer: Name;
    readonly subject: Name;
    readonly notBefore: number;
    readonly notAfter: number;
    readonly key: PublicKey;
    readonly extensions: readonly Extension[];
    readonly constraints: BasicConstraints | undefined;
    readonly usage: number | undefined;
    readonly purposes: readonly string[] | undefined;
    readonly signature: Bytes;
}

/** What a certificate is read into, which the chain's check reads too. */
let partsOf: (certificate: Certificate) => Parts;

/** A certificate, read. */
export class Certificate {
    readonly #der: Bytes;
    readonly #parts: Parts;

    private constructor(der: Bytes, parts: Parts) {
        this.#der = der;
        this.#parts = parts;
    }

    static {
        partsOf = (certificate) => certificate.#parts;
    }

    /**
     * The certificate `der` is, alone. It throws an {@link X509Error} of `too_large` past
     * {@link MOST_CERTIFICATE_BYTES} or {@link MOST_PARTS}; of `unreadable_key` where its key is
     * not one that is read here; and of `malformed` where it is not one certificate as the module
     * says.
     */
    static read(der: Bytes): Certificate {
        if (der.length > MOST_CERTIFICATE_BYTES) {
            throw new X509Error('too_large');
        }
        // A copy: what a caller changes in its bytes is not what was read.
        const copy = new Uint8Array(der);
        const outer = new Reader(whole(copy, SEQUENCE) ?? malformed());
        const signed = outer.any();
        const algorithm = outer.any();
        const signature = bits(outer.element(BIT_STRING));
        if (
            signed?.tag !== SEQUENCE ||
            algorithm?.tag !== SEQUENCE ||
            signature === undefined ||
            !outer.empty()
        ) {
            return malformed();
        }
        const tbs = new Reader(signed.content);
        const written = tbs.optional(explicit(0));
        let version = 1;
        if (written !== undefined) {
            const [only, ...rest] = whole(written, INTEGER) ?? [];
            version = only === 2 && rest.length === 0 ? 3 : malformed();
        }
        const serial = tbs.unsigned() ?? malformed();
        if (serial.length > MOST_SERIAL_BYTES || serial.every((byte) => byte === 0)) {
            return malformed();
        }
        // The algorithm is named inside what is signed so that no one can name another outside it:
        // the two must be the same bytes.
        const inner = tbs.any() ?? malformed();
        if (!same(inner.encoded, algorithm.encoded)) {
            return malformed();
        }
        const signedWith = signedOf(algorithm.content) ?? malformed();
        const issuer = name(tbs);
        const [notBefore, notAfter] = validity(tbs) ?? malformed();
        const subject = name(tbs);
        const spki = tbs.any();
        if (spki?.tag !== SEQUENCE) {
            return malformed();
        }
        let key: PublicKey;
        try {
            key = PublicKey.fromSpki(spki.encoded);
        } catch {
            throw new X509Error('unreadable_key');
        }
        // The unique identifiers of version 2 are read past, and are never asked for.
        if (version === 3) {
            tbs.optional(implicit(1));
            tbs.optional(implicit(2));
        }
        const listed = tbs.optional(explicit(3));
        if (listed !== undefined && version !== 3) {
            return malformed();
        }
        const extensions = listed === undefined ? [] : extensionsOf(listed);
        if (!tbs.empty()) {
            return malformed();
        }
        return new Certificate(copy, {
            signed: signed.encoded,
            version,
            serial,
            signedWith,
            issuer,
            subject,
            notBefore,
            notAfter,
            key,
            extensions,
            constraints: parsed(extensions, BASIC_CONSTRAINTS, basicConstraints),
            usage: parsed(extensions, KEY_USAGE, keyUsage),
            purposes: parsed(extensions, EXTENDED_KEY_USAGE, purposesOf),
            signature,
        });
    }

    /** The certificate as it was read, a copy. */
    der(): Bytes {
        return this.#der.slice();
    }

    /** Its version: 1 or 3. */
    version(): number {
        return this.#parts.version;
    }

    /** Its serial number, unsigned and big-endian, a copy. */
    serial(): Bytes {
        return this.#parts.serial.slice();
    }

    /** The name of the authority that issued it. */
    issuer(): Name {
        return this.#parts.issuer;
    }

    /** The name of whom it is for. */
    subject(): Name {
        return this.#parts.subject;
    }

    /** The first second it holds, in seconds since the Unix epoch. */
    notBefore(): number {
        return this.#parts.notBefore;
    }

    /**
     * The last second it holds, in seconds since the Unix epoch: the last second of the year 9999
     * for a certificate that RFC 5280 gives no end.
     */
    notAfter(): number {
        return this.#parts.notAfter;
    }

    /** Whether it holds within the second `now` is in, both of its dates included. */
    holdsAt(now: Date): boolean {
        const second = Math.trunc(now.getTime() / 1000);
        return this.#parts.notBefore <= second && second <= this.#parts.notAfter;
    }

    /** The key it is for. */
    key(): PublicKey {
        return this.#parts.key;
    }

    /** Every extension it carries, in the order it writes them. */
    extensions(): readonly Extension[] {
        return this.#parts.extensions;
    }

    /** The extension of the type `oid`, where it carries one. */
    extension(oid: string): Extension | undefined {
        return this.#parts.extensions.find((extension) => extension.oid() === oid);
    }

    /** Its basic constraints, where it carries them. */
    basicConstraints(): BasicConstraints | undefined {
        return this.#parts.constraints;
    }

    /** Whether its key may sign certificates: where it says what its key may do, it says this. */
    maySignCertificates(): boolean {
        const usage = this.#parts.usage;
        return usage === undefined || (usage & KEY_CERT_SIGN) !== 0;
    }

    /** The purposes its extended key usage names, as dotted decimal, where it carries one. */
    purposes(): readonly string[] | undefined {
        return this.#parts.purposes;
    }

    /** The algorithm a certificate signed by `key` is signed under, where its name and that key make one. */
    signedWith(key: PublicKey): Algorithm | undefined {
        return SIGNS[this.#parts.signedWith]?.[key.kind()];
    }

    /** Whether every extension it marks critical is one understood here. */
    understood(): boolean {
        return this.#parts.extensions.every(
            (extension) => !extension.critical() || UNDERSTOOD.includes(extension.oid()),
        );
    }

    /** What a certificate shows of itself: whom it is for and who issued it. */
    toString(): string {
        const common = (of: Name): string => of.text('2.5.4.3') ?? '-';
        return `Certificate { subject: ${common(this.subject())}, issuer: ${common(this.issuer())} }`;
    }
}

/**
 * The algorithms a chain is checked under unless the caller says otherwise: every one a certificate
 * is signed under, but RSA over SHA-1, whose collisions are made to order.
 */
export const ACCEPTED: readonly Algorithm[] = [
    'RsaPkcs1Sha256',
    'RsaPkcs1Sha384',
    'RsaPkcs1Sha512',
    'EcdsaP256Sha256',
    'EcdsaP256Sha384',
    'EcdsaP384Sha256',
    'EcdsaP384Sha384',
    'Ed25519',
    'MlDsa44',
    'MlDsa65',
    'MlDsa87',
];

/** How a chain is checked: to which roots, at what moment, under which algorithms, and whether the key's own certificate is held to its dates. */
export class Check {
    readonly #roots: readonly Certificate[];
    readonly #now: Date;
    readonly #accepted: readonly Algorithm[];
    readonly #keysDates: boolean;

    /** A check to `roots` at `now`, under {@link ACCEPTED}, with every certificate held to its dates. */
    constructor(
        roots: readonly Certificate[],
        now: Date,
        accepted: readonly Algorithm[] = ACCEPTED,
        keysDates = true,
    ) {
        this.#roots = roots;
        this.#now = now;
        this.#accepted = accepted;
        this.#keysDates = keysDates;
    }

    /** The same check under the algorithms `accepted` alone: RSA over SHA-1 among them, for a chain an old authenticator carries. */
    accepting(accepted: readonly Algorithm[]): Check {
        return new Check(this.#roots, this.#now, accepted, this.#keysDates);
    }

    /** The same check, with the dates of the key's own certificate set aside, which the device that made the key wrote. */
    ignoringTheKeysDates(): Check {
        return new Check(this.#roots, this.#now, this.#accepted, false);
    }

    /**
     * That `chain`, the key's own certificate first, vouches for its key, as `verify` checks its
     * signatures. It throws the {@link ChainError} of the first rule of the module it breaks.
     */
    async verify(verify: Verify, chain: readonly Certificate[]): Promise<void> {
        const last = chain.at(-1);
        if (last === undefined) {
            throw new ChainError('empty');
        }
        if (chain.length > MOST_CHAIN) {
            throw new ChainError('too_long');
        }
        if (!chain.every((certificate) => certificate.understood())) {
            throw new ChainError('critical_extension');
        }
        const dated = chain.filter((_, at) => this.#keysDates || at > 0);
        if (!dated.every((certificate) => certificate.holdsAt(this.#now))) {
            throw new ChainError('out_of_date');
        }
        let lower: Certificate | undefined;
        for (const [at, upper] of chain.entries()) {
            if (lower === undefined) {
                lower = upper;
                continue;
            }
            if (!lower.issuer().is(upper.subject())) {
                throw new ChainError('unlinked');
            }
            const constraints = upper.basicConstraints();
            if (constraints?.authority() !== true || !upper.maySignCertificates()) {
                throw new ChainError('not_an_authority');
            }
            // `at - 1` authorities stand between this one and the key's own certificate.
            if (at - 1 > (constraints.longestPath() ?? Infinity)) {
                throw new ChainError('path_too_long');
            }
            await signedBy(lower, upper.key(), verify, this.#accepted);
            lower = upper;
        }
        const own = chain.length === 1;
        for (const root of this.#roots) {
            const itself =
                own && last.subject().is(root.subject()) && last.key().equals(root.key());
            // A root of the issuer's name that did not sign it is no root of it.
            if (last.issuer().is(root.subject()) && !itself) {
                try {
                    await signedBy(last, root.key(), verify, this.#accepted);
                    return;
                } catch {
                    // Another root of the name may have signed it.
                }
            }
        }
        throw new ChainError('no_root');
    }
}

/**
 * That `key` signed `certificate`, as `verify` checks it, under an algorithm among `accepted`: a
 * {@link ChainError} of `unaccepted_algorithm` where it is signed under another, and of `unsigned`
 * where the signature is not the key's or `verify` refuses the key.
 */
async function signedBy(
    certificate: Certificate,
    key: PublicKey,
    verify: Verify,
    accepted: readonly Algorithm[],
): Promise<void> {
    const algorithm = certificate.signedWith(key);
    if (algorithm === undefined || !accepted.includes(algorithm)) {
        throw new ChainError('unaccepted_algorithm');
    }
    const { signed, signature } = partsOf(certificate);
    // X.509 writes an ECDSA signature as DER, and the ports take `r` and `s` at the length of the
    // curve.
    const curve = curveOf(key.kind());
    const fixed = curve === undefined ? signature : signatureFromDer(curve, signature);
    let holds = false;
    try {
        holds =
            fixed !== undefined &&
            (await verify(algorithm, key, new Uint8Array(signed), new Uint8Array(fixed)));
    } catch {
        // A key the implementation refuses signed nothing.
    }
    if (!holds) {
        throw new ChainError('unsigned');
    }
}

function malformed(): never {
    throw new X509Error('malformed');
}

/**
 * What `parse` reads of the extension of the type `oid` among `extensions`, where there is one: an
 * {@link X509Error} of `malformed` where it is not written as it is read.
 */
function parsed<T>(
    extensions: readonly Extension[],
    oid: string,
    parse: (value: Bytes) => T | undefined,
): T | undefined {
    const found = extensions.find((extension) => extension.oid() === oid);
    return found === undefined ? undefined : (parse(found.value()) ?? malformed());
}

/** The name the next element of `reader` is. */
function name(reader: Reader): Name {
    const element = reader.any();
    const read =
        element?.tag === SEQUENCE ? Name.read(element.encoded, element.content) : undefined;
    if (read === undefined) {
        return malformed();
    }
    if (read.attributes().length > MOST_PARTS) {
        throw new X509Error('too_large');
    }
    return read;
}

/** The two moments of the validity that is the next element of `reader`. */
function validity(reader: Reader): [number, number] | undefined {
    const dates = new Reader(reader.element(SEQUENCE));
    const notBefore = moment(dates);
    const notAfter = moment(dates);
    return notBefore === undefined || notAfter === undefined || !dates.empty()
        ? undefined
        : [notBefore, notAfter];
}

/** The days of each month of a year that is not a leap year. */
const DAYS = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

/**
 * The moment the next element of `reader` writes: a `UTCTime` of `YYMMDDHHMMSSZ`, whose years from
 * 50 are of the 1900s, or a `GeneralizedTime` of `YYYYMMDDHHMMSSZ`, each in whole seconds of UTC, as
 * RFC 5280 has a certificate write them; in seconds since the Unix epoch. The days are counted here
 * rather than by `Date`, which reads the years 0 to 99 as of the 1900s.
 */
function moment(reader: Reader): number | undefined {
    const tag = reader.peek();
    const century = tag === UTC_TIME;
    const written = century || tag === GENERALIZED_TIME ? reader.element(tag) : undefined;
    const text = written === undefined ? undefined : textOf(written);
    const digits = text?.endsWith('Z') === true ? text.slice(0, -1) : '';
    if (!new RegExp(`^\\d{${century ? 12 : 14}}$`).test(digits)) {
        return undefined;
    }
    const field = (at: number, length = 2): number => Number(digits.slice(at, at + length));
    const short = field(0);
    const [year, rest] = century ? [short + (short >= 50 ? 1900 : 2000), 2] : [field(0, 4), 4];
    const [month, day, hour, minute, second] = [0, 2, 4, 6, 8].map((at) => field(rest + at)) as [
        number,
        number,
        number,
        number,
        number,
    ];
    const leap = year % 4 === 0 && (year % 100 !== 0 || year % 400 === 0);
    const days = (DAYS[month - 1] ?? 0) + (leap && month === 2 ? 1 : 0);
    if (day < 1 || day > days || hour > 23 || minute > 59 || second > 59) {
        return undefined;
    }
    // The days since the epoch of a civil date, counted in eras of 400 years from a year that
    // starts in March, so that a leap day is the last of its year.
    const shifted = month <= 2 ? year - 1 : year;
    const era = Math.floor(shifted / 400);
    const ofEra = shifted - era * 400;
    const ofYear = Math.floor((153 * (month + (month > 2 ? -3 : 9)) + 2) / 5) + day - 1;
    const ofEraDays = ofEra * 365 + Math.floor(ofEra / 4) - Math.floor(ofEra / 100) + ofYear;
    const sinceEpoch = era * 146_097 + ofEraDays - 719_468;
    return sinceEpoch * 86_400 + hour * 3600 + minute * 60 + second;
}

/** The extensions `written`, the content of `[3]`, holds: at least one, at most {@link MOST_PARTS}, and no type twice. */
function extensionsOf(written: Bytes): Extension[] {
    const list = new Reader(whole(written, SEQUENCE) ?? malformed());
    const read: Extension[] = [];
    while (!list.empty()) {
        if (read.length === MOST_PARTS) {
            throw new X509Error('too_large');
        }
        const extension = extensionOf(list.element(SEQUENCE)) ?? malformed();
        if (read.some((other) => other.oid() === extension.oid())) {
            return malformed();
        }
        read.push(extension);
    }
    return read.length === 0 ? malformed() : read;
}

/**
 * The extension whose `SEQUENCE` has the content `content`. A `critical` of `FALSE`, which DER
 * leaves out as the default, is read as it is written, as every reader of certificates reads it.
 */
function extensionOf(content: Bytes | undefined): Extension | undefined {
    if (content === undefined) {
        return undefined;
    }
    const reader = new Reader(content);
    const oid = dotted(reader.element(OID));
    const flag = reader.optional(BOOLEAN);
    const critical = flag === undefined ? false : boolean(flag);
    const value = reader.element(OCTET_STRING);
    return oid === undefined || critical === undefined || value === undefined || !reader.empty()
        ? undefined
        : new Extension(oid, critical, value);
}

/** The value of a `BOOLEAN`'s content, in DER's one spelling of each. */
function boolean(content: Bytes): boolean | undefined {
    const [only, ...rest] = content;
    if (rest.length > 0) {
        return undefined;
    }
    return only === 0xff ? true : only === 0x00 ? false : undefined;
}

/** The basic constraints `value` writes: whether it is an authority, and the length of path it allows, which only an authority's may say. */
function basicConstraints(value: Bytes): BasicConstraints | undefined {
    const content = whole(value, SEQUENCE);
    if (content === undefined) {
        return undefined;
    }
    const reader = new Reader(content);
    const flag = reader.optional(BOOLEAN);
    // `FALSE` is the default, which DER leaves out.
    const authority = flag === undefined ? false : boolean(flag) === true ? true : undefined;
    const written = reader.optional(INTEGER);
    const digits = written === undefined ? undefined : unsigned(written);
    if (
        authority === undefined ||
        (written !== undefined && (digits === undefined || digits.length > 4 || !authority)) ||
        !reader.empty()
    ) {
        return undefined;
    }
    const longest = digits?.reduce((sum, byte) => sum * 256 + byte, 0);
    return new BasicConstraints(authority, longest);
}

/**
 * The first byte of the bits of the key usage `value` writes, which holds every bit read here: at
 * least one byte of them, and fewer than eight bits unused.
 */
function keyUsage(value: Bytes): number | undefined {
    const [unused = 8, first] = whole(value, BIT_STRING) ?? [];
    return unused < 8 ? first : undefined;
}

/** The purposes the extended key usage `value` names: at least one. */
function purposesOf(value: Bytes): string[] | undefined {
    const content = whole(value, SEQUENCE);
    if (content === undefined) {
        return undefined;
    }
    const reader = new Reader(content);
    const named: string[] = [];
    while (!reader.empty()) {
        const purpose = dotted(reader.element(OID));
        if (named.length === MOST_PARTS || purpose === undefined) {
            return undefined;
        }
        named.push(purpose);
    }
    return named.length === 0 ? undefined : named;
}

/** The most an arc holds before seven more bits would take it past 64. */
const TOP_OF_AN_ARC = 2n ** 57n;

/**
 * The object identifier whose content is `content`, as dotted decimal: arcs in base 128, each in
 * its fewest bytes and within 64 bits, the first two written as one.
 */
function dotted(content: Bytes | undefined): string | undefined {
    if (content === undefined) {
        return undefined;
    }
    const arcs: bigint[] = [];
    let arc = 0n;
    let fresh = true;
    for (const byte of content) {
        if ((fresh && byte === 0x80) || arc >= TOP_OF_AN_ARC) {
            return undefined;
        }
        arc = arc * 128n + BigInt(byte & 0x7f);
        fresh = byte < 0x80;
        if (fresh) {
            arcs.push(arc);
            arc = 0n;
        }
    }
    const [first, ...rest] = arcs;
    if (!fresh || first === undefined) {
        return undefined;
    }
    const top = first / 40n < 2n ? first / 40n : 2n;
    return [top, first - top * 40n, ...rest].join('.');
}
