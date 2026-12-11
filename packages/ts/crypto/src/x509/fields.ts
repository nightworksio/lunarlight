// The fields of a certificate that are read alone, each to what it says or to nothing where it is
// not written as RFC 5280 writes it, for `x509.ts` to refuse.

import { type Bytes, days, lossy } from '@nightworksio/lunarlight-bytes';

import { BIT_STRING, GENERALIZED_TIME, Reader, SEQUENCE, UTC_TIME, whole } from '../der.ts';

/** The two moments of the validity that is the next element of `reader`. */
export function validity(reader: Reader): [number, number] | undefined {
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
 * RFC 5280 has a certificate write them; in seconds since the Unix epoch. The days are counted by
 * `bytes` rather than by `Date`, which reads the years 0 to 99 as of the 1900s.
 */
function moment(reader: Reader): number | undefined {
    const tag = reader.peek();
    const century = tag === UTC_TIME;
    const written = century || tag === GENERALIZED_TIME ? reader.element(tag) : undefined;
    // Nothing read is no time, and a byte that is no UTF-8 reads as a character that is no digit.
    const text = lossy(written ?? new Uint8Array());
    if (!new RegExp(`^\\d{${century ? 12 : 14}}Z$`).test(text)) {
        return undefined;
    }
    const field = (at: number, length = 2): number => Number(text.slice(at, at + length));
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
    const longest = (DAYS[month - 1] ?? 0) + (leap && month === 2 ? 1 : 0);
    if (day < 1 || day > longest || hour > 23 || minute > 59 || second > 59) {
        return undefined;
    }
    return days(year, month, day) * 86_400 + hour * 3600 + minute * 60 + second;
}

/** The value of a `BOOLEAN`'s content, in DER's one spelling of each. */
export function boolean(content: Bytes): boolean | undefined {
    const [only, ...rest] = content;
    if (rest.length > 0) {
        return undefined;
    }
    return only === 0xff ? true : only === 0x00 ? false : undefined;
}

/**
 * The first byte of the bits of the key usage `value` writes, which holds every bit read here: at
 * least one byte of them, and fewer than eight bits unused.
 */
export function keyUsage(value: Bytes): number | undefined {
    const [unused = 8, first] = whole(value, BIT_STRING) ?? [];
    return unused < 8 ? first : undefined;
}

/** The most an arc holds before seven more bits would take it past 64. */
const TOP_OF_AN_ARC = 2n ** 57n;

/**
 * The object identifier whose content is `content`, as dotted decimal: arcs in base 128, each in
 * its fewest bytes and within 64 bits, the first two written as one.
 */
export function dotted(content: Bytes | undefined): string | undefined {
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
    // The first two arcs are written as one, 40 times the first and the second: the first is 0 or 1
    // where they make less than 80, and 2 for every second beyond.
    const top = first / 40n > 1n ? 2n : first / 40n;
    return [top, first - top * 40n, ...rest].join('.');
}
