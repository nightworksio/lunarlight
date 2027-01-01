// A duration as ISO 8601 writes one, `P1DT2H30M`: its parts walked, and a length of time written,
// as the Rust crate's `time::iso8601` walks and writes them.
//
// A JSON Schema's `duration` format, schema.org's `Duration` and an iCalendar `DURATION` each write
// a length this way, and each takes a different set of it. What they share is the walk, `P`, the
// parts of the date, `T` and the parts of the time, which {@link iso8601Parts} does once; which
// letters a reader takes, in which order, and what a fraction or a sign means stay its own.

import { trimmedEnd } from '@nightworksio/lunarlight-shared';

/** A part of a duration: a number and the letter after it. */
export interface Iso8601Part {
    /** The digits of its number before any fraction, one at least. */
    readonly whole: string;
    /** The digits after a `.` or a `,`, one at least; `undefined` where it has no fraction. */
    readonly fraction: string | undefined;
    /** Its letter, in capitals, whichever case it is written in. */
    readonly letter: string;
    /** Whether it is written after the `T`, as a minute's `M` is and a month's is not. */
    readonly timed: boolean;
}

/** A part: its whole digits, a fraction after `.` or `,`, and an ASCII letter. */
const PART = /^(\d+)(?:[.,](\d+))?([A-Za-z])/u;

/** A second, in nanoseconds. */
const SECOND = 1_000_000_000n;

/**
 * The parts of the duration `text`, in the order they are written: `P` in either case, then parts,
 * then where the time has any a `T` in either case and the parts of the time. A part is ASCII
 * digits, a fraction of them after a `.` or a `,` where it has one, and an ASCII letter. At least
 * one part is given, and a `T` is followed by one. Nothing where `text` is not written so.
 *
 * Which letters are taken, in which order, how often, and where a fraction may be, is the
 * reader's: `P1Y1Y` is two parts here.
 */
export function iso8601Parts(text: string): Iso8601Part[] | undefined {
    if (!text.startsWith('P') && !text.startsWith('p')) {
        return undefined;
    }
    const rest = text.slice(1);
    const at = rest.search(/[Tt]/u);
    const parts: Iso8601Part[] = [];
    if (!walk(at < 0 ? rest : rest.slice(0, at), false, parts)) {
        return undefined;
    }
    if (at >= 0) {
        const before = parts.length;
        if (!walk(rest.slice(at + 1), true, parts) || parts.length === before) {
            return undefined;
        }
    }
    return parts.length === 0 ? undefined : parts;
}

/** Adds the parts `written` holds to `parts`; whether it is all such parts. */
function walk(written: string, timed: boolean, parts: Iso8601Part[]): boolean {
    let rest = written;
    while (rest !== '') {
        const part = PART.exec(rest);
        if (part === null) {
            return false;
        }
        parts.push({
            whole: String(part[1]),
            fraction: part[2],
            letter: String(part[3]).toUpperCase(),
            timed,
        });
        rest = rest.slice(part[0].length);
    }
    return true;
}

/**
 * `nanoseconds` written as ISO 8601 writes a duration: `PT`, then its hours, minutes and seconds,
 * each left out where it is none, and `PT0S` for no time at all. Seconds have their fraction after
 * a `.`, to the nanosecond and without zeros after its last digit: `PT1H2M3S`, `PT1H30M`,
 * `PT0.25S`. A length of a day or more is written in hours, `PT36H`, since what reads it as days on
 * a calendar may count a day as other than 24 hours.
 *
 * @throws {RangeError} where `nanoseconds` is below nothing
 */
export function writeIso8601(nanoseconds: bigint): string {
    if (nanoseconds < 0n) {
        throw new RangeError(`${String(nanoseconds)} nanoseconds is no length of time`);
    }
    const whole = nanoseconds / SECOND;
    const part = nanoseconds % SECOND;
    const hours = whole / 3600n;
    const minutes = (whole % 3600n) / 60n;
    const seconds = whole % 60n;
    let written = 'PT';
    if (hours !== 0n) {
        written += `${String(hours)}H`;
    }
    if (minutes !== 0n) {
        written += `${String(minutes)}M`;
    }
    if (seconds !== 0n || part !== 0n || (hours === 0n && minutes === 0n)) {
        written += String(seconds);
        if (part !== 0n) {
            written += `.${trimmedEnd(String(part).padStart(9, '0'), '0')}`;
        }
        written += 'S';
    }
    return written;
}
