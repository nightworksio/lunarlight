// The values an event is placed by: a day or a time, and a length.

import {
    EARLIEST_TIMESTAMP,
    LATEST_TIMESTAMP,
    secondInDate,
    upper,
    utf8,
    wholeWithin,
} from '@nightworksio/lunarlight-shared';
import { iso8601Parts } from '@nightworksio/lunarlight-units';

import { Property } from './tree.ts';

/**
 * The most bytes of UTF-8 of the zone a `TZID` names that a time is read with. Each occurrence
 * holds its start, its end and which time of its recurrence it is, each with its zone's name, so a
 * name as long as a line would be held thousands of times over in the Rust crate. The longest name
 * of the IANA database is 32 bytes, and those Windows and other programs write are under a hundred.
 */
export const MOST_ZONE_NAME_BYTES = 256;

/**
 * The instant `at`, in seconds from 1970, or nothing where it is past the instants the Rust crate's
 * `jiff` holds, as no time there is one: the years -9999 to 9999 with room for any offset either
 * way.
 */
export function held(at: number): number | undefined {
    return at >= EARLIEST_TIMESTAMP && at <= LATEST_TIMESTAMP ? at : undefined;
}

/** Which of the four forms RFC 5545 writes a time in, by the name the vectors give it. */
export type Form = 'date' | 'floating' | 'utc' | 'zoned';

/**
 * Whether `day` is a day of `month` in `year`: one the calendar keeps, and does not roll on from. A
 * day the month has not rolls into another, whose day of the month is another number, and a part of
 * a day is cut off, so the day the moment falls on is `day` only where it is one.
 */
function named(year: number, month: number, day: number): boolean {
    return momentOf(year, month, day, 0, 0, 0).getUTCDate() === day;
}

/**
 * The moment a wall-clock time in UTC is. A year below 100 is a year of its own, which `Date.UTC`
 * would read as one of the 1900s.
 */
function momentOf(
    year: number,
    month: number,
    day: number,
    hour: number,
    minute: number,
    second: number,
): Date {
    const moment = new Date(0);
    moment.setUTCFullYear(year, month - 1, day);
    moment.setUTCHours(hour, minute, second, 0);
    return moment;
}

/** A time's year, month and day, and its hour, minute and second where it has a clock. */
type Parts = readonly [number, number, number, number?, number?, number?];

/**
 * When something starts or ends, in one of the four forms RFC 5545 writes.
 *
 * A moment that happened once everywhere is `utc`. A wall-clock time is `zoned` where its zone is
 * named, as a meeting at nine in Amsterdam stays at nine when the clocks change, and `floating`
 * where it is in whatever zone it is read, as a reminder to take a pill at eight is. A day is
 * `date`, and is the same day in every zone. A time is to the second, in the years -9999 to 9999 the
 * Rust crate's `jiff` holds, and only the years 0 to 9999 are written.
 */
export class When {
    /** Which of the four forms it is. */
    readonly form: Form;
    readonly year: number;
    readonly month: number;
    readonly day: number;
    readonly hour: number;
    readonly minute: number;
    readonly second: number;
    readonly #zone: string | undefined;

    /** @throws {RangeError} where the parts name no time */
    private constructor(
        form: Form,
        [year, month, day, hour = 0, minute = 0, second = 0]: Parts,
        zone?: string,
    ) {
        if (
            !wholeWithin(year, -9999, 9999) ||
            !wholeWithin(month, 1, 12) ||
            !named(year, month, day) ||
            !wholeWithin(hour, 0, 23) ||
            !wholeWithin(minute, 0, 59) ||
            !wholeWithin(second, 0, 59) ||
            zone === ''
        ) {
            throw new RangeError('the parts name no time');
        }
        this.form = form;
        [this.year, this.month, this.day] = [year, month, day];
        [this.hour, this.minute, this.second] = [hour, minute, second];
        this.#zone = zone;
    }

    /**
     * A whole day.
     *
     * @throws {RangeError} where there is no such day
     */
    static date(year: number, month: number, day: number): When {
        return new When('date', [year, month, day]);
    }

    /**
     * A wall-clock time in whatever zone it is read.
     *
     * @throws {RangeError} where there is no such time
     */
    static floating(
        year: number,
        month: number,
        day: number,
        hour: number,
        minute: number,
        second: number,
    ): When {
        return new When('floating', [year, month, day, hour, minute, second]);
    }

    /**
     * The moment `moment` is, to the second it is in.
     *
     * @throws {RangeError} where it is past the instants there are, from -009999-01-02T01:59:59Z to
     *     9999-12-30T22:00:00Z
     */
    static utc(moment: Date): When {
        // One past the instants held is no date, whose parts name no time.
        const second = new Date(Number(held(secondInDate(moment))) * 1000);
        return new When('utc', [
            second.getUTCFullYear(),
            second.getUTCMonth() + 1,
            second.getUTCDate(),
            second.getUTCHours(),
            second.getUTCMinutes(),
            second.getUTCSeconds(),
        ]);
    }

    /**
     * A wall-clock time in the zone `zone` names.
     *
     * @throws {RangeError} where there is no such time, or the zone has no name
     */
    static zoned(
        year: number,
        month: number,
        day: number,
        hour: number,
        minute: number,
        second: number,
        zone: string,
    ): When {
        return new When('zoned', [year, month, day, hour, minute, second], zone);
    }

    /** The zone's name, as the `TZID` parameter writes it, for a zoned time. */
    zone(): string | undefined {
        return this.#zone;
    }

    /** The moment it is, for a time in UTC; nothing for the other forms, which are no moment alone. */
    moment(): Date | undefined {
        if (this.form !== 'utc') {
            return undefined;
        }
        return momentOf(this.year, this.month, this.day, this.hour, this.minute, this.second);
    }
}

/** A day, eight digits. */
const DATE = /^(\d{4})(\d{2})(\d{2})$/u;

/** A wall-clock time to the second, its `T` and its `Z` in either case. */
const DATE_TIME = /^(\d{4})(\d{2})(\d{2})[Tt](\d{2})(\d{2})(\d{2})([Zz]?)$/u;

/** The numbers of the first six groups of `found`. */
function numbers(found: RegExpExecArray): number[] {
    return found.slice(1, 7).map(Number);
}

/**
 * The time `property` holds, or nothing where it is not one of the four forms: a `VALUE` other than
 * `DATE` or `DATE-TIME`, a day that does not exist, a second past 59, or a `TZID` with no name or a
 * name of more than {@link MOST_ZONE_NAME_BYTES}.
 *
 * Two things writers do that RFC 5545 does not ask are read as they mean: a day written without
 * `VALUE=DATE` is a day, and a `TZID` on a time in UTC is passed over, as the `Z` already says which
 * moment it is.
 */
export function readWhen(property: Property): When | undefined {
    return readValue(
        property.value(),
        property.findParam('VALUE')?.value(),
        property.findParam('TZID')?.value(),
    );
}

/** The time `value` writes, with the `VALUE` and `TZID` its property has, as {@link readWhen} says. */
export function readValue(value: string, kind?: string, zone?: string): When | undefined {
    const upperKind = kind === undefined ? undefined : upper(kind);
    if (upperKind !== undefined && upperKind !== 'DATE' && upperKind !== 'DATE-TIME') {
        return undefined;
    }
    if (upperKind === 'DATE' || (upperKind === undefined && value.length === 8)) {
        return DATE.test(value) ? bareWhen(value) : undefined;
    }
    const when = value.length === 8 ? undefined : bareWhen(value);
    if (when?.form !== 'floating' || zone === undefined) {
        return when;
    }
    if (utf8(zone).length > MOST_ZONE_NAME_BYTES) {
        return undefined;
    }
    try {
        return When.zoned(
            when.year,
            when.month,
            when.day,
            when.hour,
            when.minute,
            when.second,
            zone,
        );
    } catch {
        return undefined;
    }
}

/**
 * The time `value` writes with no parameter to say its form, as an `UNTIL` does: a day where it is
 * eight digits, else a date-time, in UTC where it ends in `Z`.
 */
export function bareWhen(value: string): When | undefined {
    try {
        const day = DATE.exec(value);
        if (day !== null) {
            return When.date(...(numbers(day) as [number, number, number]));
        }
        const found = DATE_TIME.exec(value);
        if (found === null) {
            return undefined;
        }
        const [year = 0, month = 0, day2 = 0, hour = 0, minute = 0, second = 0] = numbers(found);
        const wall = When.floating(year, month, day2, hour, minute, second);
        return found[7] === '' ? wall : When.utc(momentOf(year, month, day2, hour, minute, second));
    } catch {
        return undefined;
    }
}

/**
 * `when` written with no parameter, as an `UNTIL` is; nothing outside the years 0 to 9999, which
 * four digits write.
 */
export function writtenBare(when: When): string | undefined {
    if (when.year < 0) {
        return undefined;
    }
    const date = padded(when.year, 4) + padded(when.month, 2) + padded(when.day, 2);
    if (when.form === 'date') {
        return date;
    }
    const time = `${date}T${padded(when.hour, 2)}${padded(when.minute, 2)}${padded(when.second, 2)}`;
    return when.form === 'utc' ? `${time}Z` : time;
}

/**
 * The wall clock `when` is on, as seconds from 1970 as if it were UTC's: a day at midnight, the wall
 * clock, or the moment on UTC's clock.
 */
export function wallSeconds(when: When): number {
    return Math.floor(
        momentOf(when.year, when.month, when.day, when.hour, when.minute, when.second).getTime() /
            1000,
    );
}

/** The parts of the wall clock `seconds` from 1970 as if UTC's: year, month, day, hour, minute, second. */
export function wallParts(seconds: number): [number, number, number, number, number, number] {
    const moment = new Date(seconds * 1000);
    return [
        moment.getUTCFullYear(),
        moment.getUTCMonth() + 1,
        moment.getUTCDate(),
        moment.getUTCHours(),
        moment.getUTCMinutes(),
        moment.getUTCSeconds(),
    ];
}

/**
 * A stretch of time, as `RDATE` and `FREEBUSY` write one: a start and an end, or a start and a
 * length.
 */
export class Period {
    readonly start: When;
    readonly end: When | undefined;
    readonly duration: Duration | undefined;

    private constructor(start: When, end: When | undefined, duration: Duration | undefined) {
        this.start = start;
        this.end = end;
        this.duration = duration;
    }

    /** From `start` to `end`, before which it lasts. */
    static ending(start: When, end: When): Period {
        return new Period(start, end, undefined);
    }

    /** From `start`, for `duration`. */
    static lasting(start: When, duration: Duration): Period {
        return new Period(start, undefined, duration);
    }

    /**
     * The period `value` writes, `start/end` or `start/duration`, each time a date-time, in the zone
     * `zone` names where it has one; nothing where it is not one, or where its length is negative.
     */
    static read(value: string, zone?: string): Period | undefined {
        // Neither a time nor a length holds a `/`, so a period is two parts, or none.
        const parts = value.split('/');
        const start = readValue(String(parts[0]), 'DATE-TIME', zone);
        const rest = String(parts[1]);
        if (parts.length !== 2 || start === undefined) {
            return undefined;
        }
        const duration = Duration.parse(rest);
        if (duration !== undefined) {
            return duration.negative ? undefined : Period.lasting(start, duration);
        }
        const end = readValue(rest, 'DATE-TIME', zone);
        return end === undefined ? undefined : Period.ending(start, end);
    }

    /** `start/end` or `start/duration`, or nothing where a time is outside the years 0 to 9999. */
    written(): string | undefined {
        const start = writtenBare(this.start);
        const rest = this.end === undefined ? this.duration?.toString() : writtenBare(this.end);
        return start === undefined || rest === undefined ? undefined : `${start}/${rest}`;
    }
}

/** `count` with at least `width` digits. */
function padded(count: number, width: number): string {
    return String(count).padStart(width, '0');
}

/**
 * The property `name` that holds `when`, or nothing where it is outside the years 0 to 9999, which
 * four digits write.
 */
export function whenProperty(when: When, name: string): Property | undefined {
    const value = writtenBare(when);
    if (value === undefined) {
        return undefined;
    }
    const property = Property.raw(name, value);
    if (when.form === 'date') {
        return property.withParam('VALUE', ['DATE']);
    }
    // Only a zoned time has a zone.
    const zone = when.zone();
    return zone === undefined ? property : property.withParam('TZID', [zone]);
}

/** `moment` written in UTC to the second it is in, or nothing outside the years 0 to 9999. */
export function writtenUtc(moment: Date): string | undefined {
    try {
        return writtenBare(When.utc(moment));
    } catch {
        return undefined;
    }
}

/** The most days, and the most seconds, a length counts: what a Rust `u32` holds. */
const MOST = 4_294_967_295;

/** The number `digits` writes, ASCII digits alone, at least one; nothing past `most`. */
export function number(digits: string, most: number = MOST): number | undefined {
    const value = Number(digits);
    return /^\d+$/u.test(digits) && value <= most ? value : undefined;
}

/** The letters after a `dur-value`'s `T`, in their order, each with its seconds. */
const CLOCK: readonly (readonly [string, number])[] = [
    ['H', 3600],
    ['M', 60],
    ['S', 1],
];

/** `digits` times `size`, 0 where there are none, or nothing past what is counted. */
function counted(digits: string | undefined, size: number): number | undefined {
    // Digits past a double's are past the most either way.
    const value = Number(digits ?? '') * size;
    return value > MOST ? undefined : value;
}

/**
 * How long something lasts, as RFC 5545 writes it: a number of days, which are days on a wall clock
 * and so may be 23 or 25 hours long across a change of the clocks, and a number of seconds, which
 * are exact.
 *
 * One length has one spelling, which `toString` writes: weeks where it is whole weeks and nothing
 * else, then days, then hours, minutes and seconds, and `PT0S` for none. Hours are never made days,
 * as a day is not always 24 hours. Each count is at most what a Rust `u32` holds, as in the crate.
 */
export class Duration {
    /** Whether it runs back from where it is measured from. */
    readonly negative: boolean;
    /** Its days, each a day on a wall clock. */
    readonly days: number;
    /** Its seconds beside its days, which may be more than a day's. */
    readonly seconds: number;

    /** @throws {RangeError} where a count is not a whole number from 0 to what a `u32` holds */
    constructor(negative: boolean, days: number, seconds: number) {
        if (!wholeWithin(days, 0, MOST) || !wholeWithin(seconds, 0, MOST)) {
            throw new RangeError('a length counts from 0 to 4294967295 days and seconds');
        }
        this.negative = negative && (days !== 0 || seconds !== 0);
        this.days = days;
        this.seconds = seconds;
    }

    /**
     * The length `text` writes, RFC 5545's `dur-value`: `[+|-]P`, then weeks alone, or days, a `T`
     * and hours, minutes and seconds, each of those after the `T` optional but one, in that order.
     * ASCII's letters are read in either case. Nothing where it is not one, or is past what is
     * counted. The units package walks the parts after the sign; which letters are taken, and no
     * fraction, is RFC 5545's rule here.
     */
    static parse(text: string): Duration | undefined {
        const negative = text.startsWith('-');
        const parts = iso8601Parts(negative || text.startsWith('+') ? text.slice(1) : text);
        if (parts === undefined || parts.some((part) => part.fraction !== undefined)) {
            return undefined;
        }
        const [first] = parts;
        if (parts.length === 1 && first?.letter === 'W' && !first.timed) {
            const days = counted(first.whole, 7);
            return days === undefined ? undefined : new Duration(negative, days, 0);
        }
        const dated = parts.filter((part) => !part.timed);
        const [day] = dated;
        if (dated.length > 1 || (day !== undefined && day.letter !== 'D')) {
            return undefined;
        }
        const days = counted(day?.whole, 1);
        let units: readonly (readonly [string, number])[] = CLOCK;
        let total = 0;
        for (const part of parts.filter((each) => each.timed)) {
            // A letter that is not left is at -1, where there is nothing.
            const found = units.findIndex(([letter]) => letter === part.letter);
            const unit = units[found];
            const value = unit === undefined ? undefined : counted(part.whole, unit[1]);
            if (value === undefined || total + value > MOST) {
                return undefined;
            }
            units = units.slice(found + 1);
            total += value;
        }
        return days === undefined ? undefined : new Duration(negative, days, total);
    }

    /** `-P1DT2H30M`, `P2W`, `PT0S`: the one spelling of the length. */
    toString(): string {
        const written = `${this.negative ? '-' : ''}P`;
        if (this.seconds === 0 && this.days !== 0 && this.days % 7 === 0) {
            return `${written}${String(this.days / 7)}W`;
        }
        const days = this.days === 0 ? '' : `${String(this.days)}D`;
        if (this.seconds === 0 && this.days !== 0) {
            return written + days;
        }
        const hours = Math.floor(this.seconds / 3600);
        const minutes = Math.floor((this.seconds % 3600) / 60);
        const seconds = this.seconds % 60;
        return (
            `${written}${days}T` +
            (hours === 0 ? '' : `${String(hours)}H`) +
            (minutes === 0 ? '' : `${String(minutes)}M`) +
            (seconds !== 0 || this.seconds === 0 ? `${String(seconds)}S` : '')
        );
    }
}
