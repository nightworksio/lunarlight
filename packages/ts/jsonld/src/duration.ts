// ISO 8601 durations, as schema.org's `Duration` writes a recipe's cooking time or an episode's
// length: `PT1H30M`, `PT2M3.5S`, `P1DT2H`, read and written as the Rust crate reads and writes
// them.
//
// A length of time is exact, and a year or a month has no one length, so a duration that counts
// years or months is refused rather than guessed at. A day is 24 hours and a week 7 days, as a
// length of time that is not placed on a calendar has them.

import { MOST_I64, trimmedEnd, upper } from '@nightworksio/lunarlight-bytes';
import type { Message, Said, Says } from '@nightworksio/lunarlight-said';
import { type TimeUnit, readDecimalDuration } from '@nightworksio/lunarlight-units';

import * as messages from './messages.ts';

/**
 * The longest duration read, in seconds: 2^63 − 1, the most a signed 64-bit integer holds, so that
 * every language holds it whole.
 */
export const MOST_SECONDS: bigint = MOST_I64;

/** A second, in nanoseconds. */
const SECOND = 1_000_000_000n;

/**
 * The longest duration the Rust crate's `Duration` holds, in nanoseconds: 2^64 seconds less a
 * nanosecond, the most {@link writeDuration} writes.
 */
const LONGEST = (1n << 64n) * SECOND - 1n;

/**
 * Why a text is not read as a duration, by the name it has in every language: `syntax` where it is
 * not written as ISO 8601 writes a duration, `calendar` where it counts years or months, and
 * `too_long` where it is longer than {@link MOST_SECONDS}.
 */
export type DurationKind = 'syntax' | 'calendar' | 'too_long';

/** Every kind, in the order the Rust crate lists them. */
export const DURATION_KINDS: readonly DurationKind[] = ['syntax', 'calendar', 'too_long'];

/** What each kind says, as the Rust crate says it. */
const SAID: Readonly<Record<DurationKind, () => Message>> = {
    syntax: () => messages.durationSyntax(),
    calendar: () => messages.durationCalendar(),
    too_long: () => messages.durationTooLong(),
};

/** What `kind` says. */
export function durationSays(kind: DurationKind): string {
    return SAID[kind]().english;
}

/** Why a text is not read as a duration. It never quotes the text. */
export class DurationError extends Error implements Says {
    override readonly name = 'DurationError';
    /** The kind's name, the same in every language. */
    readonly kind: DurationKind;
    /** What it says, in no language. */
    readonly said: Said;

    /** @internal */
    constructor(kind: DurationKind) {
        const message = SAID[kind]();
        super(message.english);
        this.kind = kind;
        this.said = message.said;
    }
}

/** What a part of a duration counts: a stretch of the calendar, or a unit of time. */
type Counts = 'calendar' | TimeUnit;

/** The parts of the date, in the order they are written. */
const DATE: readonly (readonly [string, Counts])[] = [
    ['Y', 'calendar'],
    ['M', 'calendar'],
    ['W', 'w'],
    ['D', 'd'],
];

/** The parts of the time, after `T`, in the order they are written. */
const TIME: readonly (readonly [string, Counts])[] = [
    ['H', 'h'],
    ['M', 'm'],
    ['S', 's'],
];

/** An ASCII letter. */
const LETTER = /[A-Za-z]/u;

/** A part's number: ASCII digits, with perhaps a fraction of them after `.` or `,`. */
const NUMBER = /^\d+([.,]\d+)?$/u;

/**
 * The length of time an ISO 8601 duration says, in nanoseconds: `P`, then any of years, months,
 * weeks and days in that order, then `T` and any of hours, minutes and seconds in that order, each
 * part a number and its letter, at least one part, and at least one after a `T`. The letters are
 * read in either case. The last part may have a fraction, after `.` or `,`, read exactly, a part of
 * a nanosecond taken as a whole one. A week is 7 days and a day 24 hours.
 *
 * @throws {DurationError} `syntax` for a text not written so, a sign or a space among them;
 * `calendar` for years or months that are not zero; and `too_long` for a duration longer than
 * {@link MOST_SECONDS}
 */
export function readDuration(text: string): bigint {
    const read = parts(text);
    if (read === undefined) {
        throw new DurationError('syntax');
    }
    let total = 0n;
    for (const [number, counts] of read) {
        if (counts === 'calendar') {
            if (/^[0.]+$/u.test(number)) {
                continue;
            }
            throw new DurationError('calendar');
        }
        const part = readDecimalDuration(number, counts);
        if (part === undefined) {
            throw new DurationError('too_long');
        }
        total += part;
    }
    if (total / SECOND > MOST_SECONDS) {
        throw new DurationError('too_long');
    }
    return total;
}

/** The parts of `text`, each a number and what it counts, or nothing where it is no duration. */
function parts(text: string): (readonly [string, Counts])[] | undefined {
    if (!text.startsWith('P') && !text.startsWith('p')) {
        return undefined;
    }
    const rest = text.slice(1);
    const split = rest.search(/[Tt]/u);
    const date = split < 0 ? rest : rest.slice(0, split);
    const read: (readonly [string, Counts])[] = [];
    if (!readParts(date, DATE, read)) {
        return undefined;
    }
    if (split >= 0) {
        // A `T` is followed by at least one part of the time.
        const before = read.length;
        if (!readParts(rest.slice(split + 1), TIME, read) || read.length === before) {
            return undefined;
        }
    }
    // At least one part is given, and only the last may have a fraction.
    if (read.length === 0 || read.slice(0, -1).some(([number]) => number.includes('.'))) {
        return undefined;
    }
    return read;
}

/**
 * Reads each part of `written` into `read`, each letter one of `letters` after the one before it;
 * whether `written` is all such parts.
 */
function readParts(
    written: string,
    letters: readonly (readonly [string, Counts])[],
    read: (readonly [string, Counts])[],
): boolean {
    let rest = written;
    let next = 0;
    while (rest !== '') {
        // Where there is no letter, there is none of `letters` either.
        const length = rest.search(LETTER);
        const letter = upper(rest.charAt(length));
        const left = letters.slice(next);
        // A letter that is not left is at -1, where there is nothing.
        const found = left.findIndex(([listed]) => listed === letter);
        const listed = left[found];
        const number = numberOf(rest.slice(0, length));
        if (listed === undefined || number === undefined) {
            return false;
        }
        next += found + 1;
        read.push([number, listed[1]]);
        rest = rest.slice(length + 1);
    }
    return true;
}

/**
 * The number a part writes, digits with perhaps a fraction after `.` or `,`, written with a `.`;
 * nothing where it is not one.
 */
function numberOf(written: string): string | undefined {
    return NUMBER.test(written) ? written.replace(',', '.') : undefined;
}

/**
 * `nanoseconds` written as an ISO 8601 duration of hours, minutes and seconds, as a recipe's or an
 * episode's length is written: `PT1H2M3S`, the parts that are zero left out, a fraction of a
 * second written to the nanosecond without the zeros it ends in, and `PT0S` for no time at all.
 * Hours are not gathered into days, which a reader of a length may take as a day of the calendar.
 *
 * @throws {RangeError} where `nanoseconds` is below nothing, or longer than the Rust crate's
 * `Duration` holds, 2^64 seconds less a nanosecond
 */
export function writeDuration(nanoseconds: bigint): string {
    if (nanoseconds < 0n || nanoseconds > LONGEST) {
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
