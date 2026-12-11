// A recurrence rule, `RRULE`, read strictly and written in one spelling, as the Rust crate reads
// and writes one.

import { upper } from '@nightworksio/lunarlight-bytes';

import { IcalError } from './error.ts';
import { type When, bareWhen, writtenBare } from './value.ts';

/** How often a rule's periods come, as RFC 5545 writes it. */
export type Frequency =
    'SECONDLY' | 'MINUTELY' | 'HOURLY' | 'DAILY' | 'WEEKLY' | 'MONTHLY' | 'YEARLY';

/** Every frequency, from the shortest period. */
export const FREQUENCIES: readonly Frequency[] = [
    'SECONDLY',
    'MINUTELY',
    'HOURLY',
    'DAILY',
    'WEEKLY',
    'MONTHLY',
    'YEARLY',
];

/** The two letters of each day of the week, from Monday, which is 0. */
export const WEEKDAYS: readonly string[] = ['MO', 'TU', 'WE', 'TH', 'FR', 'SA', 'SU'];

/**
 * A day of the week a rule names in `BYDAY`: every one of a period, or with an ordinal the first,
 * second or last of a month or a year. The weekday is Monday as 0.
 */
export interface ByDay {
    readonly ordinal: number | undefined;
    readonly weekday: number;
}

/** The most a count or an interval is: what a Rust `u32` holds. */
const MOST = 4_294_967_295;

/** The number ASCII digits write, at least one, or nothing past `most`. */
function digits(text: string, most: number): number | undefined {
    if (!/^\d+$/u.test(text)) {
        return undefined;
    }
    const trimmed = text.replace(/^0+/u, '');
    const value = trimmed.length > 10 ? Infinity : Number(trimmed);
    return value > most ? undefined : value;
}

/** A number from `least` to `most`, digits alone. */
function small(least: number, most: number): (text: string) => number | undefined {
    return (text) => {
        const value = digits(text, most);
        return value === undefined || value < least ? undefined : value;
    };
}

/** A number from 1 to `most` or from -1 to `-most`, with a sign or none. */
function signed(most: number): (text: string) => number | undefined {
    return (text) => {
        const sign = text.startsWith('-') ? -1 : 1;
        const rest = text.startsWith('-') || text.startsWith('+') ? text.slice(1) : text;
        const value = digits(rest, most);
        return value === undefined || value === 0 ? undefined : sign * value;
    };
}

/** A `BYDAY` value: two letters, after an ordinal or none. */
function byDay(text: string): ByDay | undefined {
    const weekday = WEEKDAYS.indexOf(upper(text.slice(-2)));
    if (text.length < 2 || weekday < 0) {
        return undefined;
    }
    const written = text.slice(0, -2);
    if (written === '') {
        return { ordinal: undefined, weekday };
    }
    const ordinal = signed(53)(written);
    return ordinal === undefined ? undefined : { ordinal, weekday };
}

/** The order `BYDAY` is written in: by weekday, every one before the nth ones, those from the first. */
function dayOrder(day: ByDay): number {
    return day.weekday * 1000 + (day.ordinal === undefined ? 0 : 500 + day.ordinal);
}

/** `-1FR`, `MO`. */
function dayWritten(day: ByDay): string {
    return (day.ordinal === undefined ? '' : String(day.ordinal)) + (WEEKDAYS[day.weekday] ?? '');
}

/** The values of a list, each read by `read`, sorted by `order` and each once; nothing where one is not. */
function list<T>(
    value: string,
    read: (text: string) => T | undefined,
    order: (each: T) => number,
): T[] | undefined {
    const values: T[] = [];
    for (const text of value.split(',')) {
        const each = read(text);
        if (each === undefined) {
            return undefined;
        }
        if (!values.some((held) => order(held) === order(each))) {
            values.push(each);
        }
    }
    return values.sort((a, b) => order(a) - order(b));
}

/** The numbers of a list, sorted and each once. */
function numbers(value: string, read: (text: string) => number | undefined): number[] | undefined {
    return list(value, read, (each) => each);
}

/** A rule's parts as they are read. */
interface Parts {
    frequency: Frequency;
    interval: number;
    count: number | undefined;
    until: When | undefined;
    seconds: readonly number[];
    minutes: readonly number[];
    hours: readonly number[];
    days: readonly ByDay[];
    monthDays: readonly number[];
    yearDays: readonly number[];
    weeks: readonly number[];
    months: readonly number[];
    positions: readonly number[];
    weekStart: number;
}

/** Reads `value` into `parts` as the part `name`, and says whether it could. */
function part(parts: Parts, name: string, value: string): boolean {
    const set = <K extends keyof Parts>(key: K, read: Parts[K] | undefined): boolean => {
        if (read === undefined) {
            return false;
        }
        parts[key] = read;
        return true;
    };
    const weekday = WEEKDAYS.indexOf(upper(value));
    const reads: Record<string, () => boolean> = {
        FREQ: () =>
            set(
                'frequency',
                FREQUENCIES.find((each) => each === upper(value)),
            ),
        INTERVAL: () => set('interval', small(1, MOST)(value)),
        COUNT: () => set('count', small(1, MOST)(value)),
        UNTIL: () => set('until', bareWhen(value)),
        BYSECOND: () => set('seconds', numbers(value, small(0, 60))),
        BYMINUTE: () => set('minutes', numbers(value, small(0, 59))),
        BYHOUR: () => set('hours', numbers(value, small(0, 23))),
        BYDAY: () => set('days', list(value, byDay, dayOrder)),
        BYMONTHDAY: () => set('monthDays', numbers(value, signed(31))),
        BYYEARDAY: () => set('yearDays', numbers(value, signed(366))),
        BYWEEKNO: () => set('weeks', numbers(value, signed(53))),
        BYMONTH: () => set('months', numbers(value, small(1, 12))),
        BYSETPOS: () => set('positions', numbers(value, signed(366))),
        WKST: () => set('weekStart', weekday < 0 ? undefined : weekday),
    };
    return reads[name]?.() ?? false;
}

/** Whether RFC 5545 allows the parts together. */
function allowed(parts: Parts): boolean {
    const { frequency } = parts;
    const nth = parts.days.some((day) => day.ordinal !== undefined);
    const anyBy = [
        parts.seconds,
        parts.minutes,
        parts.hours,
        parts.days,
        parts.monthDays,
        parts.yearDays,
        parts.weeks,
        parts.months,
    ].some((each) => each.length > 0);
    return !(
        (parts.count !== undefined && parts.until !== undefined) ||
        (parts.weeks.length > 0 && frequency !== 'YEARLY') ||
        (parts.yearDays.length > 0 && ['DAILY', 'WEEKLY', 'MONTHLY'].includes(frequency)) ||
        (parts.monthDays.length > 0 && frequency === 'WEEKLY') ||
        (nth && frequency !== 'YEARLY' && frequency !== 'MONTHLY') ||
        (nth && parts.weeks.length > 0) ||
        (parts.positions.length > 0 && !anyBy)
    );
}

/**
 * A recurrence rule: RFC 5545's `RRULE`, every part of it, read strictly as the Rust crate reads
 * one: each part once, `FREQ` among them, each number in its range, no part RFC 5545 does not name,
 * and none of the combinations it forbids. Names and words are read in any case; a second of 60 is
 * read and matches no time. `toString` is its one spelling.
 */
export class Rule {
    readonly frequency: Frequency;
    readonly interval: number;
    readonly count: number | undefined;
    readonly until: When | undefined;
    readonly seconds: readonly number[];
    readonly minutes: readonly number[];
    readonly hours: readonly number[];
    readonly days: readonly ByDay[];
    readonly monthDays: readonly number[];
    readonly yearDays: readonly number[];
    readonly weeks: readonly number[];
    readonly months: readonly number[];
    readonly positions: readonly number[];
    /** The day a week starts on, Monday as 0. */
    readonly weekStart: number;

    private constructor(parts: Parts) {
        this.frequency = parts.frequency;
        this.interval = parts.interval;
        this.count = parts.count;
        this.until = parts.until;
        this.seconds = parts.seconds;
        this.minutes = parts.minutes;
        this.hours = parts.hours;
        this.days = parts.days;
        this.monthDays = parts.monthDays;
        this.yearDays = parts.yearDays;
        this.weeks = parts.weeks;
        this.months = parts.months;
        this.positions = parts.positions;
        this.weekStart = parts.weekStart;
    }

    /**
     * The rule `text` writes: `FREQ=WEEKLY;BYDAY=MO,WE;COUNT=10`.
     *
     * @throws {IcalError} `value` where it is not one
     */
    static parse(text: string): Rule {
        const parts: Parts = {
            frequency: 'DAILY',
            interval: 1,
            count: undefined,
            until: undefined,
            seconds: [],
            minutes: [],
            hours: [],
            days: [],
            monthDays: [],
            yearDays: [],
            weeks: [],
            months: [],
            positions: [],
            weekStart: 0,
        };
        const seen = new Set<string>();
        for (const each of text.split(';')) {
            const equals = each.indexOf('=');
            const name = upper(each.slice(0, equals));
            if (equals < 0 || seen.has(name) || !part(parts, name, each.slice(equals + 1))) {
                throw new IcalError('value');
            }
            seen.add(name);
        }
        if (!seen.has('FREQ') || !allowed(parts)) {
            throw new IcalError('value');
        }
        return new Rule(parts);
    }

    /** Whether its period is shorter than a day. */
    withinADay(): boolean {
        return ['SECONDLY', 'MINUTELY', 'HOURLY'].includes(this.frequency);
    }

    /** `FREQ=MONTHLY;COUNT=10;BYDAY=1FR`: the one spelling of the rule. */
    toString(): string {
        const parts = [`FREQ=${this.frequency}`];
        if (this.interval !== 1) {
            parts.push(`INTERVAL=${String(this.interval)}`);
        }
        if (this.count !== undefined) {
            parts.push(`COUNT=${String(this.count)}`);
        }
        const until = this.until === undefined ? undefined : writtenBare(this.until);
        if (until !== undefined) {
            parts.push(`UNTIL=${until}`);
        }
        for (const [name, values] of [
            ['BYSECOND', this.seconds.map(String)],
            ['BYMINUTE', this.minutes.map(String)],
            ['BYHOUR', this.hours.map(String)],
            ['BYDAY', this.days.map(dayWritten)],
            ['BYMONTHDAY', this.monthDays.map(String)],
            ['BYYEARDAY', this.yearDays.map(String)],
            ['BYWEEKNO', this.weeks.map(String)],
            ['BYMONTH', this.months.map(String)],
            ['BYSETPOS', this.positions.map(String)],
        ] as const) {
            if (values.length > 0) {
                parts.push(`${name}=${values.join(',')}`);
            }
        }
        if (this.weekStart !== 0) {
            parts.push(`WKST=${WEEKDAYS[this.weekStart] ?? ''}`);
        }
        return parts.join(';');
    }
}
