// What a certificate and a revocation list are both written of, as `x509.ts` and `revocation.ts`
// read them: the algorithm each is signed under, a serial number, a name and the extensions, and
// what of either an authority's key signs.

import type { Bytes } from '@nightworksio/lunarlight-shared';

import type { Algorithm, KeyKind } from '../algorithm.ts';
import { BOOLEAN, NULL, OCTET_STRING, OID, Reader, SEQUENCE, unsigned, whole } from '../der.ts';
import type { PublicKey } from '../public.ts';
import { Extension, MOST_PARTS, Name, type Reading } from '../x509.ts';
import { X509Error } from './errors.ts';
import { boolean, dotted } from './fields.ts';

/** The most bytes of a serial number (RFC 5280, section 4.1.2.2). */
const MOST_SERIAL_BYTES = 20;

/**
 * What a certificate's signature algorithm names: the scheme and its hash, which with the issuer's
 * key is an algorithm; `other` for one not read here, such as RSASSA-PSS, whose parameters say
 * which hash.
 */
export type Signed =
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

/** What the identifiers of the Edwards curves' algorithms begin with (RFC 8410, section 3). */
const EDWARDS = '1.3.101';

/** The algorithms by their object identifiers. */
const SIGNED: Readonly<Record<string, Signed>> = {
    '1.2.840.113549.1.1.5': 'rsa-sha1',
    '1.2.840.113549.1.1.11': 'rsa-sha256',
    '1.2.840.113549.1.1.12': 'rsa-sha384',
    '1.2.840.113549.1.1.13': 'rsa-sha512',
    '1.2.840.10045.4.3.2': 'ecdsa-sha256',
    '1.2.840.10045.4.3.3': 'ecdsa-sha384',
    [`${EDWARDS}.112`]: 'ed25519',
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
 * The algorithm an `AlgorithmIdentifier` whose content is `content` names, read as `reading` says.
 * An RSA algorithm takes a `NULL` or no parameters, as RFC 4055 lets a writer write either; ECDSA
 * takes none and, read leniently, a `NULL`, which RFC 5758 has a writer leave out and some
 * authenticators write; every other takes none.
 */
export function signedOf(content: Bytes, reading: Reading): Signed {
    const reader = new Reader(content);
    const named = dotted(reader.element(OID)) ?? malformed();
    const signed = Object.hasOwn(SIGNED, named) ? SIGNED[named] : undefined;
    if (signed === undefined) {
        return 'other';
    }
    const ecdsa = signed.startsWith('ecdsa-');
    const nulls = ecdsa || signed.startsWith('rsa-') ? reader.optional(NULL) : undefined;
    if ((nulls?.length ?? 0) > 0 || !reader.empty()) {
        return malformed();
    }
    // The shape is asked first, so that a parameter that is no `NULL` is malformed however a
    // certificate is read.
    if (ecdsa && nulls !== undefined && reading === 'strict') {
        throw new X509Error('null_parameters');
    }
    return signed;
}

/**
 * The magnitude of the serial number whose `INTEGER` has the content `content`, in its fewest
 * bytes, and whether it is negative: written in its fewest bytes, neither zero nor of more than
 * {@link MOST_SERIAL_BYTES} bytes of magnitude.
 */
export function serialOf(content: Bytes): [Bytes, boolean] {
    const [first = 0, second = 0] = content;
    const negative = first >= 0x80;
    let magnitude: Bytes | undefined;
    if (negative) {
        // DER writes a negative number in its fewest bytes: a leading `ff` only where the next
        // byte would read as positive.
        if (first === 0xff && second >= 0x80) {
            return malformed();
        }
        // Its magnitude is its two's complement, taken from the last byte up; its first byte is
        // at least `80`, so nothing carries past it.
        const complement = content.map((byte) => ~byte & 0xff);
        for (let at = complement.length - 1; at >= 0; at -= 1) {
            complement[at] = (Number(complement[at]) + 1) & 0xff;
            if (complement[at] !== 0) {
                break;
            }
        }
        const start = complement.findIndex((byte) => byte !== 0);
        magnitude = complement.subarray(start);
    } else {
        magnitude = unsigned(content);
    }
    // Zero is written as the one byte `00`, whose magnitude is no bytes.
    if (magnitude === undefined || magnitude.length > MOST_SERIAL_BYTES || magnitude.length === 0) {
        return malformed();
    }
    return [magnitude, negative];
}

/** What an authority's key signs: a certificate's or a revocation list's signed part, and the signature over it. */
export interface Sealed {
    /** What the signature's algorithm is named. */
    readonly with: Signed;
    /** The signed part, as it is written. */
    readonly bytes: Bytes;
    /** The signature, as it is written. */
    readonly signature: Bytes;
}

/** The algorithm a key signs `sealed` under, where its name and that key make one. */
export function signedAs(sealed: Sealed, key: PublicKey): Algorithm | undefined {
    return SIGNS[sealed.with]?.[key.kind()];
}

/** The name the next element of `reader` is. */
export function name(reader: Reader): Name {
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

/** The extensions `written`, the content of `[3]`, holds: at least one, at most {@link MOST_PARTS}, and no type twice. */
export function extensionsOf(written: Bytes): Extension[] {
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
    // Nothing, where the element is no `SEQUENCE`, is read as no type.
    const reader = new Reader(content);
    const oid = dotted(reader.element(OID));
    const flag = reader.optional(BOOLEAN);
    const critical = flag === undefined ? false : boolean(flag);
    const value = reader.element(OCTET_STRING);
    return oid === undefined || critical === undefined || value === undefined || !reader.empty()
        ? undefined
        : new Extension(oid, critical, value);
}

/** Refuses what is not one certificate in DER. */
export function malformed(): never {
    throw new X509Error('malformed');
}
