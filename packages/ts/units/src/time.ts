// Lengths of time and rates, read and written in words as the Rust crate's `time` module reads and
// writes them: `250ms`, `45s`, `30m`, `12h`, `14d`, `2w` and `120/m`.

import { longerThan, lower, trimmedAscii } from '@nightworksio/lunarlight-shared';
import { nearest } from '@nightworksio/lunarlight-named';
import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import { MOST_TEXT_BYTES } from './read.ts';
import * as messages from './messages.ts';

/** A unit of time, by its one symbol: a millisecond, a second, a minute, an hour, a day, a week. */
export type TimeUnit = 'ms' | 's' | 'm' | 'h' | 'd' | 'w';

/** How many milliseconds one of each unit is, smallest first. */
const LENGTHS: Readonly<Record<TimeUnit, number>> = {
    ms: 1,
    s: 1_000,
    m: 60_000,
    h: 3_600_000,
    d: 86_400_000,
    w: 604_800_000,
};

/** Every unit of time, smallest first. A month and a year are no fixed length, and none of them. */
export const TIME_UNITS: readonly TimeUnit[] = Object.keys(LENGTHS) as TimeUnit[];

/**
 * The units in the order a slip is matched to them: the one-letter symbols first, so that a letter
 * typed twice, as `ss`, is taken for that letter and not for `ms`, which is as near.
 */
const NEAREST: readonly TimeUnit[] = ['s', 'm', 'h', 'd', 'w', 'ms'];

/** How many milliseconds one `unit` is. */
export function millisecondsOf(unit: TimeUnit): number {
    return LENGTHS[unit];
}

/**
 * The most milliseconds a length of time is: 2⁵³ − 1, the most a JavaScript number holds whole,
 * about 285,000 years, which every language reads alike.
 */
export const MOST_MILLISECONDS: number = Number.MAX_SAFE_INTEGER;

/** Why a text is not a length of time or a rate. */
export type TimeKind =
    | 'empty'
    | 'too_long'
    | 'number'
    | 'unit'
    | 'ambiguous'
    | 'too_large'
    | 'rate'
    | 'zero'
    | 'too_many';

/** What each kind says, in the order the Rust crate declares them. */
const SAID: Readonly<Record<TimeKind, () => Message>> = {
    empty: messages.timeEmpty,
    too_long: messages.timeTooLong,
    number: messages.timeNumber,
    unit: messages.timeUnit,
    ambiguous: messages.timeAmbiguous,
    too_large: messages.timeTooLarge,
    rate: messages.timeRate,
    zero: messages.timeZero,
    too_many: messages.timeTooMany,
};

/** Every kind, in the order the Rust crate declares them. */
export const TIME_KINDS: readonly TimeKind[] = Object.keys(SAID) as TimeKind[];

/** What `kind` says, without the symbol it may have meant. */
export function timeSays(kind: TimeKind): string {
    return SAID[kind]().english;
}

/**
 * Why a text is not a length of time or a rate: the kind of fault and nothing else, so it may be
 * printed wherever the text may not.
 */
export class TimeError extends Error implements Says {
    override readonly name = 'TimeError';
    /** What it says, in no language. */
    readonly said: Said;
    /** The kind's name, the same in every language. */
    readonly kind: TimeKind;
    /**
     * Where a unit there is not is a slip of a symbol, as `hh` is of `h`, that symbol. It is one of
     * the units' own symbols, so the error still holds nothing of the text.
     */
    readonly meant: TimeUnit | undefined;

    /** @internal */
    constructor(kind: TimeKind, meant?: TimeUnit) {
        const what = SAID[kind]();
        const message = meant === undefined ? what : messages.meant(what, meant);
        super(message.english);
        this.said = message.said;
        this.kind = kind;
        this.meant = meant;
    }
}

/** Where the number ends: at the first ASCII letter or white space. */
const NUMBER_END = /[A-Za-z \t\n\f\r]/;

/** Decimal digits alone. */
const DIGITS = /^\d+$/;

/**
 * The unit `written` is the symbol of: refused as `ambiguous` where it is a symbol in another case,
 * since `M` is a month to some programs, and as `unit` for anything else, nothing among it, with the
 * symbol it most likely meant.
 */
export function readTimeUnit(written: string): TimeUnit {
    // No unit at all is no slip of one: a bare number is seconds to one program and milliseconds
    // to another.
    if (written === '') {
        throw new TimeError('unit');
    }
    const unit = TIME_UNITS.find((symbol) => symbol === written);
    if (unit !== undefined) {
        return unit;
    }
    // ASCII's letters alone are folded, as the crate folds them.
    if ((TIME_UNITS as readonly string[]).includes(lower(written))) {
        throw new TimeError('ambiguous');
    }
    const meant = nearest(written, NEAREST);
    throw new TimeError(
        'unit',
        TIME_UNITS.find((symbol) => symbol === meant),
    );
}

/** `text` with ASCII white space trimmed, held first to {@link MOST_TEXT_BYTES} and to some text. */
function bounded(text: string): string {
    if (longerThan(text, MOST_TEXT_BYTES)) {
        throw new TimeError('too_long');
    }
    const trimmed = trimmedAscii(text);
    if (trimmed === '') {
        throw new TimeError('empty');
    }
    return trimmed;
}

/** `number`, where it is decimal digits alone. */
function digits(number: string): string {
    if (!DIGITS.test(number)) {
        throw new TimeError('number');
    }
    return number;
}

/**
 * The length of time `text` writes, in milliseconds: a whole number and a unit's symbol, as it is
 * written, case included, with ASCII white space around both and between them. None at all, `0s`, is
 * a length like any other. A {@link TimeError} says why a text is no length: a number that is not
 * digits alone, no unit or an unknown one, a symbol in another case, or more than
 * {@link MOST_MILLISECONDS}.
 */
export function readDuration(text: string): number {
    const trimmed = bounded(text);
    // The number runs to the first letter or white space, so that a sign, a point or a digit of
    // another script is the number's fault, and not taken for a unit.
    const number = String(trimmed.split(NUMBER_END, 1)[0]);
    const count = digits(number);
    const unit = readTimeUnit(trimmedAscii(trimmed.slice(number.length)));
    const milliseconds = BigInt(count) * BigInt(LENGTHS[unit]);
    if (milliseconds > BigInt(MOST_MILLISECONDS)) {
        throw new TimeError('too_large');
    }
    return Number(milliseconds);
}

/**
 * `milliseconds` in the largest unit that holds it whole, as `90m`, `2d` or `1500ms`; none at all is
 * `0s`. A fraction of a millisecond is left off. {@link readDuration} reads it back.
 *
 * @throws {RangeError} where it is not a number of at least 0 and at most {@link MOST_MILLISECONDS}
 */
export function writeDuration(milliseconds: number): string {
    if (!Number.isFinite(milliseconds) || milliseconds < 0 || milliseconds > MOST_MILLISECONDS) {
        throw new RangeError(`${String(milliseconds)} is no length this writes`);
    }
    const whole = Math.floor(milliseconds);
    if (whole === 0) {
        return '0s';
    }
    const dividing = [...TIME_UNITS].reverse().filter((symbol) => whole % LENGTHS[symbol] === 0);
    // A millisecond divides every length, so some unit does.
    const [unit] = dividing as [TimeUnit];
    return `${String(whole / LENGTHS[unit])}${unit}`;
}

/** The most a rate counts: the most a count of 32 bits holds. */
const MOST_COUNT = 4_294_967_295n;

/**
 * How many of something are allowed in a length of time: `120/m` is 120 in each minute. It is
 * written as it was read, `120/m` and not `2/s`: the unit says the window it is counted over.
 */
export class Rate {
    /** How many, at least one. */
    readonly count: number;
    /** In how long. */
    readonly per: TimeUnit;

    private constructor(count: number, per: TimeUnit) {
        this.count = count;
        this.per = per;
    }

    /**
     * The rate `text` writes: a whole count, a slash and a unit, ASCII white space allowed around
     * each. A {@link TimeError} says why a text is no rate.
     */
    static read(text: string): Rate {
        const trimmed = bounded(text);
        const slash = trimmed.indexOf('/');
        if (slash < 0) {
            throw new TimeError('rate');
        }
        const count = digits(trimmedAscii(trimmed.slice(0, slash)));
        const per = readTimeUnit(trimmedAscii(trimmed.slice(slash + 1)));
        const value = BigInt(count);
        if (value > MOST_COUNT) {
            throw new TimeError('too_many');
        }
        if (value === 0n) {
            throw new TimeError('zero');
        }
        return new Rate(Number(value), per);
    }

    /** Whether it allows more than `other` over any length of time: `3/s` exceeds `120/m`. */
    exceeds(other: Rate): boolean {
        const mine = BigInt(this.count) * BigInt(LENGTHS[other.per]);
        const theirs = BigInt(other.count) * BigInt(LENGTHS[this.per]);
        return mine > theirs;
    }

    /** The count, a slash and the unit: `120/m`. */
    toString(): string {
        return `${String(this.count)}/${this.per}`;
    }
}
