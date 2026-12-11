// The sums a value's characters hold to, which a number in prose rarely does.

/**
 * A sum the characters of a value hold to, asked of what a shape's pattern finds before it is
 * removed.
 *
 * A pattern finds a number of the right length; a checksum tells a number that is one from a number
 * that only looks like one. Most of what a log or a letter writes in nine digits is an amount, a
 * count or an order, and about one in eleven of those passes the 11-test; most of what starts with a
 * country's letters and two digits is a code, and one in 97 passes mod 97.
 *
 * - `iban`: an IBAN, by ISO 13616: the length its country's code gives it, its check digits two
 *   digits, and what is left over modulo 97 one, with the first four characters moved to the end and
 *   each letter read as two digits (`A` is 10, `Z` 35). It is read in capitals, as ISO 13616 writes
 *   one, electronically or in groups of four with a space between them, and what follows it is a
 *   space or nothing: a run that goes on past its length is a longer code that only starts like an
 *   IBAN.
 * - `bsn`: a Dutch citizen service number (BSN), by the 11-test: nine digits, not all of them zero,
 *   the first eight weighed from 9 down to 2 and the last by -1, whose sum divides by eleven.
 */
export type Checksum = 'iban' | 'bsn';

/** Every checksum, in the order of their names. */
export const CHECKSUMS: readonly Checksum[] = ['bsn', 'iban'];

/**
 * The length of an IBAN in each country that has one, by the country's code of ISO 3166-1: SWIFT's
 * IBAN Registry, release 101. SWIFT keeps the registry for ISO 13616, and a code it does not list
 * has no IBAN. They are the Rust crate's, and a test holds them to it.
 */
export const IBAN_LENGTHS: Readonly<Record<string, number>> = {
    AD: 24,
    AE: 23,
    AL: 28,
    AT: 20,
    AZ: 28,
    BA: 20,
    BE: 16,
    BG: 22,
    BH: 22,
    BI: 27,
    BR: 29,
    BY: 28,
    CH: 21,
    CR: 22,
    CY: 28,
    CZ: 24,
    DE: 22,
    DJ: 27,
    DK: 18,
    DO: 28,
    EE: 20,
    EG: 29,
    ES: 24,
    FI: 18,
    FK: 18,
    FO: 18,
    FR: 27,
    GB: 22,
    GE: 22,
    GI: 23,
    GL: 18,
    GR: 27,
    GT: 28,
    HN: 28,
    HR: 21,
    HU: 28,
    IE: 22,
    IL: 23,
    IQ: 23,
    IS: 26,
    IT: 27,
    JO: 30,
    KW: 30,
    KZ: 20,
    LB: 28,
    LC: 32,
    LI: 21,
    LT: 20,
    LU: 20,
    LV: 21,
    LY: 25,
    MC: 27,
    MD: 24,
    ME: 22,
    MK: 19,
    MN: 20,
    MR: 27,
    MT: 31,
    MU: 30,
    NI: 28,
    NL: 18,
    NO: 15,
    OM: 23,
    PK: 24,
    PL: 28,
    PS: 29,
    PT: 25,
    QA: 29,
    RO: 24,
    RS: 22,
    RU: 33,
    SA: 24,
    SC: 31,
    SD: 18,
    SE: 24,
    SI: 19,
    SK: 24,
    SM: 27,
    SO: 23,
    ST: 25,
    SV: 28,
    TL: 23,
    TN: 24,
    TR: 26,
    UA: 29,
    VA: 22,
    VG: 24,
    XK: 20,
    YE: 30,
};

/**
 * The weights of the 11-test, from the first digit of a BSN to its last. The last digit's weight is
 * -1, written as 10, which is the same modulo 11.
 */
const BSN_WEIGHTS = [9, 8, 7, 6, 5, 4, 3, 2, 10] as const;

const SPACE = 0x20;

/** Whether `byte` is a digit or a capital, and so a character of an IBAN. */
const ibanCharacter = (byte: number) =>
    (byte >= 0x30 && byte <= 0x39) || (byte >= 0x41 && byte <= 0x5a);

/**
 * How many bytes of `found`, from its start, are a value whose sum holds, or nothing where none is.
 *
 * The value may be shorter than what was found. An IBAN written in groups of four is found with what
 * follows in more groups, as a pattern does not know how long the country's IBAN is:
 * `BE68 5390 0754 7034 2026` is a Belgian IBAN and a year.
 */
export function kept(checksum: Checksum, found: Uint8Array): number | undefined {
    return checksum === 'iban' ? iban(found) : bsn(found);
}

/** How long the IBAN at the start of `found` is, written with its spaces, if one is there. */
function iban(found: Uint8Array): number | undefined {
    const length = IBAN_LENGTHS[String.fromCharCode(...found.subarray(0, 2))];
    if (length === undefined) {
        return undefined;
    }
    const value: number[] = [];
    let end = 0;
    let spaced = false;
    for (const [at, byte] of found.entries()) {
        if (value.length === length) {
            break;
        }
        if (byte === SPACE && !spaced && value.length % 4 === 0) {
            // A space stands between groups of four, and one at a time. The country's letters are
            // before the first.
            spaced = true;
        } else if (ibanCharacter(byte)) {
            value.push(byte);
            spaced = false;
        } else {
            return undefined;
        }
        end = at + 1;
    }
    const ends = end === found.length || found[end] === SPACE;
    const digits = value.slice(2, 4).every((byte) => byte >= 0x30 && byte <= 0x39);
    return value.length === length && ends && digits && mod97(value) === 1 ? end : undefined;
}

/**
 * What is left of `value` modulo 97, with its first four characters moved to its end and each letter
 * read as the two digits of its place after the digits: `A` is 10.
 */
function mod97(value: readonly number[]): number {
    return [...value.slice(4), ...value.slice(0, 4)].reduce((left, byte) => {
        const digit = Number.parseInt(String.fromCharCode(byte), 36);
        return (left * (digit < 10 ? 10 : 100) + digit) % 97;
    }, 0);
}

/** Nine, where `found` is nine digits that pass the 11-test. */
function bsn(found: Uint8Array): number | undefined {
    if (
        found.length !== BSN_WEIGHTS.length ||
        !found.every((byte) => byte >= 0x30 && byte <= 0x39)
    ) {
        return undefined;
    }
    const sum = found.reduce((sum, byte, at) => sum + (byte - 0x30) * Number(BSN_WEIGHTS[at]), 0);
    return sum % 11 === 0 && found.some((byte) => byte !== 0x30) ? found.length : undefined;
}
