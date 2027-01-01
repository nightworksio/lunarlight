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
// Two things RFC 5280 has an authority never write are read all the same, as `Reading` says, since
// real authenticators' certificates write them: a negative serial number, which section 4.1.2.2
// asks a reader to handle gracefully, and ECDSA named with a `NULL` parameter, which RFC 5758 has a
// writer leave out. A caller that wants neither reads strictly. A basic constraint's default
// written out is refused however a certificate is read: DER leaves a default out, and a reader that
// took it would take two spellings of one certificate.
//
// A certificate signed under an algorithm not named in `ACCEPTED` or RSA over SHA-1, RSASSA-PSS
// among them, is read, and signs nothing a chain is checked with: no authenticator or root checked
// here signs under RSASSA-PSS, and it is checked once one does.
//
// A chain is refused by the first rule it breaks, in one order, so that every implementation names
// the same one:
//
// 1. It holds at least one certificate, the key's own first, and at most `MOST_CHAIN`.
// 2. No certificate marks critical an extension that is not understood here. Policy and any-policy
//    constraints are read by no one here, so a certificate that marks one critical is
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
// 6. Each certificate bears only names the authorities above it, that root among them, may vouch
//    for, as `NameConstraints` says, marked critical or not. A certificate issued under its own
//    name is not held to them unless it is the key's own (RFC 5280, section 6.1.4). Names are asked
//    last, so only what a root vouches for costs a comparison, and where several roots signed the
//    last certificate, one whose constraints are met is enough.
// 7. Where the caller hands over revocation lists (`Check.against`), a list of its issuer's answers
//    for each certificate and takes none back, as `RevocationList` says. A certificate nobody
//    answers for is refused.
//
// The roots are held to no dates. A root is a trust anchor the caller chose, a name and a key, and
// not a certificate the chain relies on for its validity (RFC 5280, section 6.1.1, takes the
// anchor's name and key alone), so one past its own dates still anchors a chain.
//
// Nothing here asks anybody anything: the caller fetches each revocation list from where
// `Certificate.revocationPoints` says it is, and the roots are the caller's.
//
// A certificate is made here too, signed by its own key for the names and the addresses a server is
// reached by (`SelfSigned`), for a party that pins it, by the SHA-256 of its DER, rather than
// trusting a root; or issued by an `Authority` the caller holds.

import { type Bytes, same, secondsOf, textOf } from '@nightworksio/lunarlight-shared';

import type { Algorithm } from './algorithm.ts';
import {
    BIT_STRING,
    BOOLEAN,
    IA5_STRING,
    INTEGER,
    OID,
    PRINTABLE_STRING,
    Reader,
    SEQUENCE,
    SET,
    UTF8_STRING,
    bits,
    explicit,
    implicit,
    unsigned,
    whole,
    write,
} from './der.ts';
import { PublicKey } from './public.ts';
import { NameConstraints } from './x509/constraints.ts';
import { X509Error } from './x509/errors.ts';
import { boolean, dotted, keyUsage, validity } from './x509/fields.ts';
import { type AlternativeName, alternativeNames } from './x509/names.ts';
import {
    type Sealed,
    extensionsOf,
    malformed,
    name,
    serialOf,
    signedAs,
    signedOf,
} from './x509/parts.ts';
import { points } from './x509/revocation.ts';

export { Authority } from './x509/authority.ts';
export { ACCEPTED, Check } from './x509/chain.ts';
export { NameConstraints } from './x509/constraints.ts';
export { ChainError, type ChainReason, X509Error, type X509Reason } from './x509/errors.ts';
export { type AlternativeName, MOST_NAMES, alternativeNames } from './x509/names.ts';
export {
    FIRST_SECOND,
    LAST_SECOND,
    MOST_COMMON_NAME,
    MadeError,
    type MadeReason,
    Named,
    type Purpose,
    type PublicOf,
    SelfSigned,
} from './x509/made.ts';
export { Network, SelfSignedAuthority } from './x509/own.ts';
export { MOST_LIST_BYTES, RevocationList } from './x509/revocation.ts';

/**
 * The most bytes a certificate is read from: room for one that carries the longest ML-DSA key and
 * is signed by another, near 7.5 KiB, twice.
 */
export const MOST_CERTIFICATE_BYTES: number = 16 * 1024;

/** The most certificates a chain holds, a root at its end included. */
export const MOST_CHAIN = 10;

/** The most extensions a certificate carries, and the most attributes a name holds. */
export const MOST_PARTS = 64;

/** The extensions read here, by their object identifiers. */
const BASIC_CONSTRAINTS = '2.5.29.19';
const KEY_USAGE = '2.5.29.15';
const EXTENDED_KEY_USAGE = '2.5.29.37';
const SUBJECT_ALT_NAME = '2.5.29.17';
const NAME_CONSTRAINTS = '2.5.29.30';
const DISTRIBUTION_POINTS = '2.5.29.31';

/**
 * The extensions a certificate may mark critical: those read here, the policies, which nothing is
 * asked of, and the identifiers of the keys, which only help find an issuer.
 */
const UNDERSTOOD: ReadonlySet<string> = new Set([
    BASIC_CONSTRAINTS,
    KEY_USAGE,
    EXTENDED_KEY_USAGE,
    SUBJECT_ALT_NAME,
    NAME_CONSTRAINTS,
    '2.5.29.32',
    '2.5.29.14',
    '2.5.29.35',
]);

/** The version of a certificate that writes its version, as it is written. */
const VERSION_3 = write(INTEGER, Uint8Array.of(2));

/** The bit of a key usage that lets a key sign certificates. */
const KEY_CERT_SIGN = 0x04;

/** The bit of a key usage that lets a key sign revocation lists. */
const LIST_SIGN = 0x02;

/** The tags a name's value is text under. */
const TEXT: ReadonlySet<number> = new Set([UTF8_STRING, PRINTABLE_STRING, IA5_STRING]);

/**
 * How a certificate is read: `lenient` by default, as RFC 5280 asks of a reader, so that a negative
 * serial number and ECDSA named with a `NULL` parameter, which some authenticators write and
 * neither of which changes what a certificate says, are read; `strict` refuses the first as
 * `negative_serial` and the second as `null_parameters`.
 */
export type Reading = 'lenient' | 'strict';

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
        return TEXT.has(this.#tag) ? textOf(this.#value) : undefined;
    }
}

/** A name, an issuer's or a subject's: the bytes it is written as, which one name is matched to another by, and the attributes it holds. */
export class Name {
    readonly #der: Bytes;
    readonly #relative: readonly (readonly Attribute[])[];

    private constructor(der: Bytes, relative: readonly (readonly Attribute[])[]) {
        this.#der = der;
        this.#relative = relative;
    }

    /** The name whose `SEQUENCE` is `der`, and has the content `content`. */
    static read(der: Bytes, content: Bytes): Name | undefined {
        const relative: Attribute[][] = [];
        const names = new Reader(content);
        while (!names.empty()) {
            const written = names.element(SET);
            // A relative name holds at least one attribute.
            if (written === undefined || written.length === 0) {
                return undefined;
            }
            const attributes: Attribute[] = [];
            const set = new Reader(written);
            while (!set.empty()) {
                // An element that is no `SEQUENCE` is read as nothing, which holds no type.
                const reader = new Reader(set.element(SEQUENCE));
                const oid = dotted(reader.element(OID));
                const value = reader.any();
                if (oid === undefined || value === undefined || !reader.empty()) {
                    return undefined;
                }
                attributes.push(new Attribute(oid, value.tag, value.content));
            }
            relative.push(attributes);
        }
        return new Name(der, relative);
    }

    /** The name as it is written, a `SEQUENCE` of sets of attributes, a copy. */
    der(): Bytes {
        return this.#der.slice();
    }

    /** Every attribute of the name, in the order it is written. */
    attributes(): readonly Attribute[] {
        return this.#relative.flat();
    }

    /** The attributes of each relative name, in the order they are written. */
    relative(): readonly (readonly Attribute[])[] {
        return this.#relative;
    }

    /** The text of the first attribute of the type `oid`, where it is text. */
    text(oid: string): string | undefined {
        return this.attributes()
            .find((attribute) => attribute.oid() === oid)
            ?.text();
    }

    /** Whether the name holds no attribute. */
    isEmpty(): boolean {
        return this.#relative.length === 0;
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
    readonly sealed: Sealed;
    readonly version: number;
    readonly serial: Bytes;
    readonly negativeSerial: boolean;
    readonly issuer: Name;
    readonly subject: Name;
    readonly notBefore: number;
    readonly notAfter: number;
    readonly key: PublicKey;
    readonly extensions: readonly Extension[];
    readonly constraints: BasicConstraints | undefined;
    readonly usage: number | undefined;
    readonly purposes: readonly string[] | undefined;
}

/** A certificate, read. */
export class Certificate {
    readonly #der: Bytes;
    readonly #parts: Parts;

    private constructor(der: Bytes, parts: Parts) {
        this.#der = der;
        this.#parts = parts;
    }

    /**
     * The certificate `der` is, alone, read as `reading` says, leniently unless it says otherwise.
     * It throws an {@link X509Error} of `too_large` past {@link MOST_CERTIFICATE_BYTES} or
     * {@link MOST_PARTS}; of `unreadable_key` where its key is not one that is read here; of
     * `malformed` where it is not one certificate as the module says; and, read strictly, of
     * `negative_serial` and `null_parameters`, each asked where the part it is about is read, once
     * that part is otherwise well written.
     */
    static read(der: Bytes, reading: Reading = 'lenient'): Certificate {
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
        // Version 1 is the default, which DER leaves out, and version 2 is read by none: version 3,
        // the `INTEGER` 2, is the one written.
        const written = tbs.optional(explicit(0));
        let version = 1;
        if (written !== undefined) {
            version = same(written, VERSION_3) ? 3 : malformed();
        }
        const [serial, negativeSerial] = serialOf(tbs.element(INTEGER) ?? malformed());
        if (negativeSerial && reading === 'strict') {
            throw new X509Error('negative_serial');
        }
        // The algorithm is named inside what is signed so that no one can name another outside it:
        // the two must be the same bytes.
        const inner = tbs.any() ?? malformed();
        if (!same(inner.encoded, algorithm.encoded)) {
            return malformed();
        }
        const signedWith = signedOf(algorithm.content, reading);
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
            sealed: { with: signedWith, bytes: signed.encoded, signature },
            version,
            serial,
            negativeSerial,
            issuer,
            subject,
            notBefore,
            notAfter,
            key,
            extensions,
            constraints: parsed(extensions, BASIC_CONSTRAINTS, basicConstraints),
            usage: parsed(extensions, KEY_USAGE, keyUsage),
            purposes: parsed(extensions, EXTENDED_KEY_USAGE, purposesOf),
        });
    }

    /** What of it its issuer signed, for the key of an authority to be held to. @internal */
    sealed(): Sealed {
        return this.#parts.sealed;
    }

    /** The certificate as it was read, a copy. */
    der(): Bytes {
        return this.#der.slice();
    }

    /** Its version: 1 or 3. */
    version(): number {
        return this.#parts.version;
    }

    /**
     * Its serial number's magnitude, unsigned and big-endian, in the fewest bytes, a copy: the number
     * itself unless it is negative.
     */
    serial(): Bytes {
        return this.#parts.serial.slice();
    }

    /** Whether its serial number is negative, which a lenient reading takes. */
    negativeSerial(): boolean {
        return this.#parts.negativeSerial;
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

    /**
     * Whether it holds within the second `now` is in, both of its dates included: at no moment a
     * timestamp does not hold, such as an Invalid Date's.
     */
    holdsAt(now: Date): boolean {
        // No second at all is within no dates.
        const second = secondsOf(now) ?? Number.NaN;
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

    /** Whether its key may sign revocation lists: where it says what its key may do, it says this. */
    maySignLists(): boolean {
        const usage = this.#parts.usage;
        return usage === undefined || (usage & LIST_SIGN) !== 0;
    }

    /** The purposes its extended key usage names, as dotted decimal, where it carries one. */
    purposes(): readonly string[] | undefined {
        return this.#parts.purposes;
    }

    /**
     * The names its subject alternative name extension makes it out to, each by its kind, in the
     * order it writes them, and none where it carries no such extension. They are read when they
     * are asked for; one that is not written as its kind is refuses them all, as
     * {@link alternativeNames} says.
     */
    alternativeNames(): AlternativeName[] {
        const held = this.extension(SUBJECT_ALT_NAME);
        return held === undefined ? [] : alternativeNames(held.value());
    }

    /**
     * What names it lets the certificates below it bear, where it constrains them. It throws the
     * {@link X509Error} `unreadable_constraints` as {@link NameConstraints.read} does.
     */
    nameConstraints(): NameConstraints | undefined {
        const held = this.extension(NAME_CONSTRAINTS);
        return held === undefined ? undefined : NameConstraints.read(held.value());
    }

    /**
     * The URIs its issuer publishes its whole revocation list at, in the order the certificate
     * names them. A point that holds the list for some reasons alone, or another authority's list,
     * is passed over, and so is one named by anything but a URI. An extension that is not written as
     * RFC 5280 writes it names none, so a chain checked against lists is refused for the one that
     * was never found, rather than taken.
     */
    revocationPoints(): string[] {
        const held = this.extension(DISTRIBUTION_POINTS);
        return held === undefined ? [] : points(held.value());
    }

    /** The algorithm a certificate signed by `key` is signed under, where its name and that key make one. */
    signedWith(key: PublicKey): Algorithm | undefined {
        return signedAs(this.#parts.sealed, key);
    }

    /** Whether every extension it marks critical is one understood here. */
    understood(): boolean {
        return this.#parts.extensions.every(
            (extension) => !extension.critical() || UNDERSTOOD.has(extension.oid()),
        );
    }

    /** What a certificate shows of itself: whom it is for and who issued it. */
    toString(): string {
        const common = (of: Name): string => of.text('2.5.4.3') ?? '-';
        return `Certificate { subject: ${common(this.subject())}, issuer: ${common(this.issuer())} }`;
    }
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

/** The basic constraints `value` writes: whether it is an authority, and the length of path it allows, which only an authority's may say. */
function basicConstraints(value: Bytes): BasicConstraints | undefined {
    const content = whole(value, SEQUENCE);
    if (content === undefined) {
        return undefined;
    }
    const reader = new Reader(content);
    const flag = reader.optional(BOOLEAN);
    // `FALSE` is the default, which DER leaves out, so only `TRUE` is written: a written `FALSE` is
    // not DER, and refuses the constraints.
    let authority: boolean | undefined = false;
    if (flag !== undefined) {
        authority = boolean(flag) === true ? true : undefined;
    }
    const written = reader.optional(INTEGER);
    const digits = unsigned(written);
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

/** The purposes the extended key usage `value` names: at least one. */
function purposesOf(value: Bytes): string[] | undefined {
    // A value that is no `SEQUENCE` is read as one of no purposes, which is refused.
    const reader = new Reader(whole(value, SEQUENCE));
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
