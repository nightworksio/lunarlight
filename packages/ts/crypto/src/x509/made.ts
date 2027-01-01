// A certificate made: signed by its own key, for the names and the addresses a server is reached
// by, written in DER and signed through the implementation of the ports a caller hands over, as
// the Rust crate's `crypto::x509::SelfSigned` makes it, byte for byte.

import {
    type Bytes,
    holdsControl,
    hostNameFault,
    joined,
    sha256,
    utf8,
} from '@nightworksio/lunarlight-shared';
import { civil } from '@nightworksio/lunarlight-calendar';
import { KindedError, type Message } from '@nightworksio/lunarlight-said';

import * as messages from '../messages.ts';
import { CryptoError } from '../agreement.ts';
import { type Algorithm, type KeyKind, curveOf, fits } from '../algorithm.ts';
import {
    BIT_STRING,
    GENERALIZED_TIME,
    INTEGER,
    NULL,
    OCTET_STRING,
    Reader,
    SEQUENCE,
    SET,
    UTC_TIME,
    UTF8_STRING,
    explicit,
    implicit,
    oid,
    whole,
    write,
} from '../der.ts';
import { signatureToDer } from '../ecdsa.ts';
import type { Sign } from '../jws.ts';
import type { PrivateKey } from '../private.ts';
import type { PublicKey } from '../public.ts';
import { Certificate, MOST_CERTIFICATE_BYTES } from '../x509.ts';
import { X509Error } from './errors.ts';

/** The first second a certificate's date is written for: `00000101000000Z`. */
export const FIRST_SECOND = -62_167_219_200;

/** The last second a certificate's date is written for: `99991231235959Z`, which RFC 5280 gives a certificate with no end. */
export const LAST_SECOND = 253_402_300_799;

/** The most characters of a common name (RFC 5280's `ub-common-name`). */
export const MOST_COMMON_NAME = 64;

/** The seconds of a day. */
const DAY = 86_400;

/**
 * How many bytes of the SHA-256 of a key's bits its identifier keeps: RFC 7093's 160 bits, as long
 * as an identifier of RFC 5280's is.
 */
const IDENTIFIER_BYTES = 20;

/** The contents of the object identifiers written here. */
const COMMON_NAME = Uint8Array.of(0x55, 0x04, 0x03);
export const BASIC_CONSTRAINTS = Uint8Array.of(0x55, 0x1d, 0x13);
export const NAME_CONSTRAINTS = Uint8Array.of(0x55, 0x1d, 0x1e);
export const KEY_USAGE = Uint8Array.of(0x55, 0x1d, 0x0f);
const EXTENDED_KEY_USAGE = Uint8Array.of(0x55, 0x1d, 0x25);
const SUBJECT_ALT_NAME = Uint8Array.of(0x55, 0x1d, 0x11);
const SUBJECT_KEY_IDENTIFIER = Uint8Array.of(0x55, 0x1d, 0x0e);
const AUTHORITY_KEY_IDENTIFIER = Uint8Array.of(0x55, 0x1d, 0x23);
const SERVER_AUTH = Uint8Array.of(0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x01);
const CLIENT_AUTH = Uint8Array.of(0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x02);

/**
 * The `AlgorithmIdentifier` of each algorithm a certificate is signed under here: RSA's with a
 * `NULL` parameter, as RFC 4055 writes it, and ECDSA's and Ed25519's with none.
 */
const IDENTIFIERS: Readonly<Partial<Record<Algorithm, readonly [Bytes, boolean]>>> = {
    RsaPkcs1Sha256: [Uint8Array.of(0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0b), true],
    RsaPkcs1Sha384: [Uint8Array.of(0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0c), true],
    RsaPkcs1Sha512: [Uint8Array.of(0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0d), true],
    EcdsaP256Sha256: [Uint8Array.of(0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x02), false],
    EcdsaP384Sha256: [Uint8Array.of(0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x02), false],
    EcdsaP256Sha384: [Uint8Array.of(0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x03), false],
    EcdsaP384Sha384: [Uint8Array.of(0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x03), false],
    Ed25519: [Uint8Array.of(0x2b, 0x65, 0x70), false],
};

/** The algorithm a key of each kind signs a certificate under where the caller names none. */
const DEFAULTS: Readonly<Partial<Record<KeyKind, Algorithm>>> = {
    ec_p256: 'EcdsaP256Sha256',
    ec_p384: 'EcdsaP384Sha384',
    ed25519: 'Ed25519',
};

/** The key usage of a key that signs: `digitalSignature` alone. */
const SIGNS = Uint8Array.of(0x03, 0x02, 0x07, 0x80);

/** The key usage of an RSA key: `digitalSignature` and `keyEncipherment`. */
const SIGNS_AND_ENCIPHERS = Uint8Array.of(0x03, 0x02, 0x05, 0xa0);

/** The basic constraints of a certificate that is no authority's: an empty `SEQUENCE`. */
const NO_AUTHORITY = Uint8Array.of(0x30, 0x00);

/** The `BOOLEAN` true that marks an extension critical. */
const CRITICAL = Uint8Array.of(0x01, 0x01, 0xff);

/** The version, 3, as `[0]` around its `INTEGER` of 2. */
const VERSION_3 = Uint8Array.of(0xa0, 0x03, 0x02, 0x01, 0x02);

/** Why a certificate is not made, by its name in every language. */
export type MadeReason =
    | 'no_name'
    | 'name'
    | 'network'
    | 'common_name'
    | 'dates'
    | 'algorithm'
    | 'not_an_authority'
    | 'unreadable_constraints'
    | 'unpaired'
    | 'outside_constraints';

/** What each reason means. */
const MADE_SAID: Readonly<Record<MadeReason, () => Message>> = {
    no_name: () => messages.madeNoName(),
    name: () => messages.madeName(),
    network: () => messages.madeNetwork(),
    common_name: () => messages.madeCommonName(MOST_COMMON_NAME),
    dates: () => messages.madeDates(),
    algorithm: () => messages.madeAlgorithm(),
    not_an_authority: () => messages.madeNotAnAuthority(),
    unreadable_constraints: () => messages.madeUnreadableConstraints(),
    unpaired: () => messages.madeUnpaired(),
    outside_constraints: () => messages.madeOutsideConstraints(),
};

/**
 * Why a certificate is not made: `no_name`, `name`, `common_name`, `dates` or `algorithm`; and
 * where an authority issues it, `not_an_authority`, `unreadable_constraints`, `unpaired` or
 * `outside_constraints`. A
 * certificate too large to be read is refused with the {@link X509Error} `too_large`, and a key
 * the implementation of the ports refuses with its `CryptoError`.
 */
export class MadeError extends KindedError<MadeReason> {
    override readonly name = 'MadeError';

    constructor(kind: MadeReason) {
        super(kind, MADE_SAID[kind]());
    }
}

/** A purpose a certificate's key is for, which its extended key usage names. */
export type Purpose = 'server' | 'client';

/**
 * The public half of a private key, as an implementation of the ports works it out, such as
 * `publicOf` of `@nightworksio/lunarlight-crypto-rustcrypto`.
 */
export type PublicOf = (key: PrivateKey) => Promise<PublicKey>;

/** What a name is written as, a `GeneralName`, and the host's name it is, where it is one. */
let writtenOf: (named: Named) => readonly [Bytes, string | undefined];

/** A name a certificate is made out to: a host's name in DNS, or an address. */
export class Named {
    readonly #general: Bytes;
    readonly #dns: string | undefined;

    private constructor(general: Bytes, dns: string | undefined) {
        this.#general = general;
        this.#dns = dns;
    }

    static {
        writtenOf = (named) => [named.#general, named.#dns];
    }

    /**
     * The host's name `name`: at most 253 bytes of labels joined by dots, each of one to 63
     * letters, digits and hyphens that neither starts nor ends with a hyphen, the first of them `*`
     * alone where at least one label follows it, and the last of them no number. It is kept as it
     * is written. It throws the {@link MadeError} `name` where it is not one: a name in another
     * script is written as its A-labels, a name ends without a dot, and an address is
     * {@link Named.address}, since a client matches an address only against an address.
     */
    static dns(name: string): Named {
        if (hostNameFault(name, { wildcard: true }) !== undefined) {
            throw new MadeError('name');
        }
        return new Named(write(implicit(2), utf8(name)), name);
    }

    /**
     * The address whose bytes are `octets`, four of IPv4 or sixteen of IPv6, written as an
     * `iPAddress`. It throws the {@link MadeError} `name` for bytes of another length, which are no
     * address.
     */
    static address(octets: Bytes): Named {
        if (octets.length !== 4 && octets.length !== 16) {
            throw new MadeError('name');
        }
        return new Named(write(implicit(7), octets), undefined);
    }
}

/** The seconds a certificate holds between, both included. */
export interface Dates {
    readonly notBefore: number;
    readonly notAfter: number;
}

/**
 * From the second `notBefore` to the second `notAfter`. It throws the {@link MadeError} `dates`
 * where either is not one a date is written for, or the first is after the last.
 */
export function datesOf(notBefore: number, notAfter: number): Dates {
    const written = (second: number): boolean =>
        Number.isSafeInteger(second) && second >= FIRST_SECOND && second <= LAST_SECOND;
    if (!written(notBefore) || !written(notAfter) || notBefore > notAfter) {
        throw new MadeError('dates');
    }
    return { notBefore, notAfter };
}

/**
 * `name` as a common name. It throws the {@link MadeError} `common_name` where it is empty, longer
 * than {@link MOST_COMMON_NAME} characters, or holds a control character.
 */
export function commonName(name: string): string {
    const count = characters(name);
    if (count === 0 || count > MOST_COMMON_NAME || holdsControl(name)) {
        throw new MadeError('common_name');
    }
    return name;
}

/** What a certificate to be made holds, which each of its methods copies with one part changed. */
interface Asked extends Dates {
    readonly names: readonly Named[];
    readonly commonName: string | undefined;
    readonly purposes: readonly Purpose[];
    readonly algorithm: Algorithm | undefined;
}

/** What a certificate to be made holds. */
let askedOf: (made: SelfSigned) => Asked;

/**
 * A certificate to be made, signed by its own key: the names and addresses it is made out to, its
 * common name, the dates it holds between, the purposes of its key and the algorithm it is signed
 * under. What is written is fixed by what is asked, so every implementation writes the same bytes
 * for the same key, names and dates, as the Rust crate's `SelfSigned` says byte by byte: version
 * 3; a serial number of 20 bytes from the SHA-256 of the key, the subject, the validity and the
 * extensions, its first bit cleared and its second set; the issuer and the subject the common name
 * given, or the first name in DNS that fits in 64 characters, or empty with the names marked
 * critical; the dates as `UTCTime` from 1950 to 2049 and `GeneralizedTime` otherwise, from the
 * Unix epoch to `99991231235959Z` by default, since nothing renews a certificate that is pinned;
 * and the extensions: no authority, critical; a digital signature and, for RSA, a key's
 * encipherment, critical; the purposes, a server's by default; the names in their order; and the
 * key's identifier, the first 20 bytes of the SHA-256 of its `BIT STRING`'s bytes, as RFC 7093's
 * first method derives one. An `Authority` the caller holds issues the same certificate, but for
 * the parts that say who signed it.
 */
export class SelfSigned {
    readonly #asked: Asked;

    private constructor(asked: Asked) {
        this.#asked = asked;
    }

    static {
        askedOf = (made) => made.#asked;
    }

    /**
     * A certificate made out to `names`, in their order, for a server, holding from the Unix epoch
     * to {@link LAST_SECOND}. It throws the {@link MadeError} `no_name` where `names` is empty.
     */
    static of(names: readonly Named[]): SelfSigned {
        if (names.length === 0) {
            throw new MadeError('no_name');
        }
        return new SelfSigned({
            names: [...names],
            commonName: undefined,
            notBefore: 0,
            notAfter: LAST_SECOND,
            purposes: ['server'],
            algorithm: undefined,
        });
    }

    /**
     * The same certificate, of the common name `name`. It throws the {@link MadeError}
     * `common_name` where it is empty, longer than {@link MOST_COMMON_NAME} characters, or holds a
     * control character.
     */
    withCommonName(name: string): SelfSigned {
        return new SelfSigned({ ...this.#asked, commonName: commonName(name) });
    }

    /**
     * The same certificate, holding from the second `notBefore` to the second `notAfter`, both
     * included, each in whole seconds since the Unix epoch. It throws the {@link MadeError} `dates`
     * where either is not a whole second from {@link FIRST_SECOND} to {@link LAST_SECOND}, or the
     * first is after the last.
     */
    holding(notBefore: number, notAfter: number): SelfSigned {
        return new SelfSigned({ ...this.#asked, ...datesOf(notBefore, notAfter) });
    }

    /** The same certificate, its key for `purposes`, and for no purpose named where they are none. */
    forPurposes(purposes: readonly Purpose[]): SelfSigned {
        return new SelfSigned({ ...this.#asked, purposes: [...purposes] });
    }

    /**
     * The same certificate, signed under `algorithm`, which must fit the key it is signed with and
     * be one a certificate is signed under here: RSASSA-PKCS1-v1_5 over SHA-256, SHA-384 or
     * SHA-512, ECDSA over either hash, or Ed25519.
     */
    signedUnder(algorithm: Algorithm): SelfSigned {
        return new SelfSigned({ ...this.#asked, algorithm });
    }

    /**
     * The certificate, signed by `sign` with `key`, which it is made for: its public half is the
     * one `publicOf` works out. It throws the {@link MadeError} `algorithm` where the algorithm
     * does not fit the key or is not one a certificate is signed under here, the `CryptoError` of
     * `publicOf` or `sign` where either refuses the key, and the {@link X509Error} `too_large`
     * where the certificate would be larger than one is read. The signed part alone is held to that
     * size before `sign` is asked to sign it, so a signed part that fits can still make a
     * certificate the signature and its algorithm take past the size, which is then refused as it
     * is read.
     */
    async sign(sign: Sign, publicOf: PublicOf, key: PrivateKey): Promise<Certificate> {
        const signed = under(this.#asked.algorithm, key.kind());
        const tbs = toBeSigned(this, signed.identifier, await publicOf(key));
        return certificateOf(signed, sign, key, tbs);
    }
}

/** Who issues a certificate, where that is not its own key: the name it issues under, as DER, and the identifier of its key. */
export interface Issuer {
    readonly name: Bytes;
    readonly identifier: Bytes;
}

/** What a certificate is signed under: the algorithm, and the `AlgorithmIdentifier` that names it. */
export interface Under {
    readonly algorithm: Algorithm;
    readonly identifier: Bytes;
}

/**
 * The algorithm a key of the kind `kind` signs a certificate under: `asked`, where the caller names
 * one. It throws the
 * {@link MadeError} `algorithm` where it does not fit the key or is not one a certificate is signed
 * under here.
 */
export function under(asked: Algorithm | undefined, kind: KeyKind): Under {
    const algorithm = asked ?? DEFAULTS[kind] ?? 'RsaPkcs1Sha256';
    const named = IDENTIFIERS[algorithm];
    if (named === undefined || !fits(algorithm, kind)) {
        throw new MadeError('algorithm');
    }
    const [content, isNull] = named;
    const identifier = write(SEQUENCE, oid(content), ...(isNull ? [write(NULL)] : []));
    return { algorithm, identifier };
}

/**
 * The certificate whose signed part is `tbs`, signed by `sign` with `key` as `signed` says, read
 * back. The signed part alone is held to the size a certificate is read from before `sign` is asked.
 */
export async function certificateOf(
    signed: Under,
    sign: Sign,
    key: PrivateKey,
    tbs: Bytes,
): Promise<Certificate> {
    if (tbs.length > MOST_CERTIFICATE_BYTES) {
        throw new X509Error('too_large');
    }
    const signature = new Uint8Array(await sign(signed.algorithm, key, tbs));
    // X.509 writes an ECDSA signature as DER, and the ports make `r` and `s` at the length of the
    // curve.
    const curve = curveOf(key.kind());
    const written = curve === undefined ? signature : signatureToDer(curve, signature);
    if (written === undefined) {
        throw new CryptoError('refused', key.name());
    }
    const bits = write(BIT_STRING, Uint8Array.of(0), written);
    return Certificate.read(write(SEQUENCE, tbs, signed.identifier, bits));
}

/**
 * The characters of `name`, as RFC 5280 counts them and the crate's `chars()` does: code points,
 * not UTF-16's units.
 */
function characters(name: string): number {
    return Array.from(name).length;
}

/** The common name `asked` is given, or the first name in DNS that fits one. */
function common(asked: Asked): string | undefined {
    return (
        asked.commonName ??
        asked.names
            .map((name) => writtenOf(name)[1])
            .find((name) => name !== undefined && characters(name) <= MOST_COMMON_NAME)
    );
}

/** The algorithm what is `asked` is signed under, where the caller names one. */
export function algorithmOf(asked: SelfSigned): Algorithm | undefined {
    return askedOf(asked).algorithm;
}

/** The name of the subject of what is `asked`, as DER. */
export function subjectOf(asked: SelfSigned): Bytes {
    return subjectNamed(common(askedOf(asked)));
}

/** The name of the common name `named` alone, as DER, or an empty one. */
export function subjectNamed(named: string | undefined): Bytes {
    return named === undefined
        ? write(SEQUENCE)
        : write(
              SEQUENCE,
              write(SET, write(SEQUENCE, oid(COMMON_NAME), write(UTF8_STRING, utf8(named)))),
          );
}

/** The names `asked` is made out to, as the `GeneralNames` its extension holds. */
export function generalNames(asked: SelfSigned): Bytes {
    return write(SEQUENCE, ...askedOf(asked).names.map((name) => writtenOf(name)[0]));
}

/**
 * The signed part of the certificate of `key` that is `asked`, under the algorithm `identifier`
 * names, issued by `issuer`, or by the key itself where there is none.
 */
export function toBeSigned(
    asked: SelfSigned,
    identifier: Bytes,
    key: PublicKey,
    issuer?: Issuer,
): Bytes {
    const spki = key.toSpki();
    return signedPart(identifier, spki, {
        subject: subjectOf(asked),
        dates: askedOf(asked),
        extensions: extensionsOf(asked, key, spki, issuer),
        issuer: issuer?.name,
    });
}

/**
 * What a certificate says beside its key, each but the dates as DER: its subject, its extensions,
 * and the name it is issued under where that is not its own.
 */
export interface Part {
    readonly subject: Bytes;
    readonly dates: Dates;
    readonly extensions: Bytes;
    readonly issuer?: Bytes | undefined;
}

/**
 * The signed part of the certificate of the key whose `SubjectPublicKeyInfo` is `spki`, which says
 * `part`, under the algorithm `identifier` names.
 */
export function signedPart(identifier: Bytes, spki: Bytes, part: Part): Bytes {
    const { subject, dates, extensions, issuer } = part;
    const validity = write(SEQUENCE, moment(dates.notBefore), moment(dates.notAfter));
    const serial = sha256(joined([spki, subject, validity, extensions])).slice(0, 20);
    const first = new DataView(serial.buffer);
    first.setUint8(0, (first.getUint8(0) & 0x7f) | 0x40);
    return write(
        SEQUENCE,
        VERSION_3,
        write(INTEGER, serial),
        identifier,
        issuer ?? subject,
        validity,
        subject,
        spki,
        write(explicit(3), extensions),
    );
}

/**
 * The `SEQUENCE` of the extensions of the certificate of `key`, whose `SubjectPublicKeyInfo` is
 * `spki`, that is `asked`: its names marked critical where its subject is empty, and the key of
 * `issuer` named last where there is one.
 */
function extensionsOf(
    asked: SelfSigned,
    key: PublicKey,
    spki: Bytes,
    issuer: Issuer | undefined,
): Bytes {
    const parts = askedOf(asked);
    const usage = key.kind() === 'rsa' ? SIGNS_AND_ENCIPHERS : SIGNS;
    const written = [
        extension(BASIC_CONSTRAINTS, true, NO_AUTHORITY),
        extension(KEY_USAGE, true, usage),
    ];
    written.push(...keyPurposes(parts.purposes));
    const unnamed = common(parts) === undefined;
    written.push(
        extension(SUBJECT_ALT_NAME, unnamed, generalNames(asked)),
        identified(spki),
    );
    if (issuer !== undefined) {
        const named = write(SEQUENCE, write(implicit(0), issuer.identifier));
        written.push(extension(AUTHORITY_KEY_IDENTIFIER, false, named));
    }
    return write(SEQUENCE, ...written);
}

/**
 * The identifier of the key whose `SubjectPublicKeyInfo` is `spki`, as RFC 7093's first method
 * derives one.
 */
export function keyIdentifier(spki: Bytes): Bytes {
    return sha256(subjectKey(spki)).slice(0, IDENTIFIER_BYTES);
}

/** The extended key usage that names `purposes`, a server's first, or none where they are none. */
export function keyPurposes(purposes: readonly Purpose[]): readonly Bytes[] {
    const named = (
        [
            ['server', SERVER_AUTH],
            ['client', CLIENT_AUTH],
        ] as const
    )
        .filter(([purpose]) => purposes.includes(purpose))
        .map(([, purpose]) => oid(purpose));
    return named.length === 0
        ? []
        : [extension(EXTENDED_KEY_USAGE, false, write(SEQUENCE, ...named))];
}

/** The extension that identifies the key whose `SubjectPublicKeyInfo` is `spki`. */
export function identified(spki: Bytes): Bytes {
    return extension(SUBJECT_KEY_IDENTIFIER, false, write(OCTET_STRING, keyIdentifier(spki)));
}

/**
 * One extension of the type whose object identifier's content is `named`, marked critical where
 * `critical` says so, whose value is `value`.
 */
export function extension(named: Bytes, critical: boolean, value: Bytes): Bytes {
    return write(SEQUENCE, oid(named), ...(critical ? [CRITICAL] : []), write(OCTET_STRING, value));
}

/**
 * The bytes of the `BIT STRING` of the `SubjectPublicKeyInfo` `spki`, which `PublicKey` writes:
 * what follows its algorithm is the `BIT STRING` whole, its tag, its length in one byte or in the
 * bytes the first counts, and the byte of its unused bits, none, before the key.
 */
function subjectKey(spki: Bytes): Bytes {
    const info = new Reader(whole(spki, SEQUENCE));
    info.element(SEQUENCE);
    const element = info.rest();
    const length = new DataView(element.buffer, element.byteOffset, element.byteLength).getUint8(1);
    // A first byte below 0x80 is the length itself; from 0x80 on, it counts the bytes that follow.
    const header = 2 + (length >> 7) * (length & 0x7f);
    return element.subarray(header + 1);
}

/**
 * The second `seconds` since the Unix epoch, as RFC 5280 has a certificate write it: a `UTCTime`
 * of `YYMMDDHHMMSSZ` from 1950 to 2049, and a `GeneralizedTime` of `YYYYMMDDHHMMSSZ` otherwise.
 * The dates are counted by `calendar` rather than by `Date`, which writes the years 0 to 99 as of
 * the 1900s.
 */
function moment(seconds: number): Bytes {
    const days = Math.floor(seconds / DAY);
    const within = seconds - days * DAY;
    const [year, month, day] = civil(days);
    const two = (value: number): string => String(value).padStart(2, '0');
    const time = [
        month,
        day,
        Math.floor(within / 3600),
        Math.floor((within % 3600) / 60),
        within % 60,
    ]
        .map(two)
        .join('');
    return year >= 1950 && year < 2050
        ? write(UTC_TIME, utf8(`${two(year % 100)}${time}Z`))
        : write(GENERALIZED_TIME, utf8(`${String(year).padStart(4, '0')}${time}Z`));
}
