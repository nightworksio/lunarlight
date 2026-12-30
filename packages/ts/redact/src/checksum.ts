// The sums a value's characters hold to, which a number in prose rarely does. Each sum, and the
// length of each country's IBAN, is `@nightworksio/lunarlight-ident`'s, which reads these
// identifiers. What is here is how much of a run of text one of them is: an IBAN in capitals,
// electronically or in groups of four, and a BSN of nine digits on its own.

import { IBAN_LENGTHS, elevenTest, mod97And10 } from '@nightworksio/lunarlight-ident';
import { fromPoints } from '@nightworksio/lunarlight-shared';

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

const SPACE = 0x20;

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

/**
 * How long the IBAN at the start of `found` is, written with its spaces, if one is there. A country
 * with no IBANs has none, and nothing past its code is read: what the pattern found after it may be
 * a stranger's run of any length, which only a country's length bounds.
 *
 * Every other byte is taken into the value, and MOD 97-10 refuses one that is no digit and no
 * capital: such a value is none.
 */
function iban(found: Uint8Array): number | undefined {
    const country = fromPoints(found.subarray(0, 2));
    const length = IBAN_LENGTHS.find(([code]) => code === country)?.[1];
    if (length === undefined) {
        return undefined;
    }
    const value: number[] = [];
    let end = 0;
    // Where the last space between two groups is.
    let space: number | undefined;
    for (const [at, byte] of found.entries()) {
        if (value.length === length) {
            break;
        }
        if (byte === SPACE && space !== at - 1 && value.length % 4 === 0) {
            // A space stands between groups of four, and one at a time.
            space = at;
        } else {
            value.push(byte);
        }
        end = at + 1;
    }
    const ends = end === found.length || found[end] === SPACE;
    // A capital is no check digit, and the sum refuses what is neither.
    const digits = value.slice(2, 4).every((byte) => byte <= 0x39);
    // The country and the check digits moved to the end, as MOD 97-10 reads an IBAN. Check digits
    // that are never given out, `00`, `01` and `99`, pass where `97`, `98` and `02` do, and a value
    // with them is removed as one with those is: what holds to the sum is removed, whether a bank
    // gave it out or not.
    const moved = fromPoints([...value.slice(4), ...value.slice(0, 4)]);
    return value.length === length && ends && digits && mod97And10(moved) === 1 ? end : undefined;
}

/**
 * Nine, where `found` is nine digits that pass the 11-test and are not all zeros, which pass the sum
 * and are no one's number.
 */
function bsn(found: Uint8Array): number | undefined {
    return elevenTest(found) && found.some((byte) => byte !== 0x30) ? found.length : undefined;
}
