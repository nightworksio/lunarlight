import { longerThan, lower } from '@nightworksio/lunarlight-bytes';
import { nearest } from '@nightworksio/lunarlight-named';

import { UnitsError } from './error.ts';
import { type System, type Unit, UNITS, UNITS_OF, bytesOf } from './unit.ts';
import { rounded } from './write.ts';

/**
 * The most bytes of a size's text, as UTF-8: a size is a number and a unit, and a text longer than
 * this is no size anybody wrote, so it is refused before it is read.
 */
export const MOST_TEXT_BYTES = 64;

/**
 * The most digits after the point that are read, once the zeros at their end are left off. The
 * largest unit is 2⁶⁰ bytes, less than 10¹⁹, so a nineteenth digit of any unit is worth less than a
 * byte.
 */
export const MOST_FRACTION_DIGITS = 18;

/**
 * The most bytes a size is: the most a signed count of 64 bits holds, 8 EiB less a byte. A file's
 * size is signed 64 bits on every system, and so is PHP's integer, so every language reads the same
 * sizes and none holds one another cannot.
 */
export const MOST_BYTES: bigint = 2n ** 63n - 1n;

/**
 * What a bare letter, `K`, `M`, `G`, `T`, `P` or `E` in either case, means: `refused`, the default,
 * since a download client writes `10G` for 1024³ bytes and a disk tool for 1000³ and nothing in the
 * letter says which; or the system the program read from means by one.
 */
export type Bare = 'refused' | System;

/** ASCII's white space, as Rust's `trim_ascii` takes it: no vertical tab. */
const SPACE = /^[ \t\n\f\r]+|[ \t\n\f\r]+$/g;

/** Where the number ends: at the first ASCII letter or white space. */
const NUMBER_END = /[A-Za-z \t\n\f\r]/;

/** Digits, with at most one point between two of them. */
const NUMBER = /^([0-9]+)(?:\.([0-9]+))?$/;

/** The letters a unit's prefix starts with, smallest first: kilo or kibi, mega or mebi, and so on. */
const PREFIXES = 'kmgtpe';

/**
 * The count of bytes `text` writes, a number and a unit, as a `bigint`.
 *
 * The number is digits, with at most one point between two of them; the unit is a symbol as it is
 * written, case included, or nothing, which is bytes. ASCII white space may stand around both and
 * between them. A fraction is read to the nearest byte, a half up. A spelling that names a unit
 * only by a convention some programs keep and others do not is refused: `KB`, `kb`, `Mb`, `kib`; a
 * bare letter is read as `bare` says, and refused where it says nothing. A {@link UnitsError} says
 * why a text is no size.
 */
export function read(text: string, bare: Bare = 'refused'): bigint {
    if (longerThan(text, MOST_TEXT_BYTES)) {
        throw new UnitsError('too_long');
    }
    const trimmed = text.replace(SPACE, '');
    if (trimmed === '') {
        throw new UnitsError('empty');
    }
    // The number runs to the first letter or white space, so that a sign, a comma or a digit of
    // another script is the number's fault, and not taken for a unit.
    const end = trimmed.search(NUMBER_END);
    const number = end < 0 ? trimmed : trimmed.slice(0, end);
    const digits = NUMBER.exec(number);
    if (digits === null) {
        throw new UnitsError('number');
    }
    const unit = unitOf(end < 0 ? '' : trimmed.slice(end).replace(SPACE, ''), bare);
    // Zeros at the end of a fraction say nothing of its size.
    const fraction = (digits[2] ?? '').replace(/0+$/, '');
    if (fraction.length > MOST_FRACTION_DIGITS) {
        throw new UnitsError('places');
    }
    if (unit === 'B' && fraction !== '') {
        throw new UnitsError('partial_byte');
    }
    const size = bytesOf(unit);
    const part =
        fraction === '' ? 0n : rounded(BigInt(fraction) * size, 10n ** BigInt(fraction.length));
    const bytes = BigInt(digits[1] ?? '0') * size + part;
    if (bytes > MOST_BYTES) {
        throw new UnitsError('too_large');
    }
    return bytes;
}

/** The unit `written` names, a bare letter read as `bare` says. */
function unitOf(written: string, bare: Bare): Unit {
    if (written === '') {
        return 'B';
    }
    // A symbol is read as it is written, case included.
    const named = UNITS.find((unit) => unit === written);
    if (named !== undefined) {
        return named;
    }
    const folded = lower(written);
    const prefix = folded.length === 1 ? PREFIXES.indexOf(folded) : -1;
    if (prefix >= 0 && bare !== 'refused') {
        return UNITS_OF[bare][prefix + 1] ?? 'B';
    }
    const spelt = prefix >= 0 || UNITS.some((unit) => lower(unit) === folded);
    // A spelling that could mean several sizes is told apart from a slip of one: `KB` names no one
    // symbol to suggest, and `MBB` names `MB`.
    throw spelt ? new UnitsError('ambiguous') : new UnitsError('unit', nearest(written, UNITS));
}
