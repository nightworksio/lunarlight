// The functions for dates and times: `:date`, `:time` and `:datetime`, written by the platform's
// `Intl.DateTimeFormat`, as the Rust crate writes them with ICU4X. Each runtime has its own release
// of CLDR, which can write a date otherwise than the crate's does.
import { byBytes } from '@nightworksio/lunarlight-shared';
import type { Tag } from '@nightworksio/lunarlight-locale';

import type { FunctionErrorKind } from './error.ts';
import type { Called, Resolved, Taken } from './function.ts';
import { Asked } from './numeric.ts';

/**
 * The options that go with a date to the next function for dates. The others say how one function
 * writes it.
 */
const KEPT: ReadonlySet<string> = new Set(['calendar', 'hour12', 'timeZone']);

/** Which parts of a date are written. */
interface Fields {
    readonly year?: true;
    readonly month?: true;
    readonly day?: true;
    readonly weekday?: true;
}

/** The fields of a date there are, each with the parts it is written in. */
const FIELDS: ReadonlyMap<string, Fields> = new Map<string, Fields>([
    ['weekday', { weekday: true }],
    ['day-weekday', { day: true, weekday: true }],
    ['month-day', { month: true, day: true }],
    ['month-day-weekday', { month: true, day: true, weekday: true }],
    ['year-month-day', { year: true, month: true, day: true }],
    ['year-month-day-weekday', { year: true, month: true, day: true, weekday: true }],
]);

type Length = 'long' | 'medium' | 'short';

const LENGTHS: ReadonlyMap<string, Length> = new Map<string, Length>([
    ['long', 'long'],
    ['medium', 'medium'],
    ['short', 'short'],
]);

type Precision = 'hour' | 'minute' | 'second';

const PRECISIONS: ReadonlyMap<string, Precision> = new Map<string, Precision>([
    ['hour', 'hour'],
    ['minute', 'minute'],
    ['second', 'second'],
]);

const CYCLES: ReadonlyMap<string, 'h12' | 'h23'> = new Map<string, 'h12' | 'h23'>([
    ['true', 'h12'],
    ['false', 'h23'],
]);

/**
 * Whether `value` is that of a Unicode keyword, as `buddhist`: subtags of 3 to 8 letters and
 * digits, or none.
 */
function keyword(value: string): boolean {
    return value === '' || value.split('-').every((subtag) => /^[0-9A-Za-z]{3,8}$/.test(subtag));
}

/** How long the month and the weekday are written, by the length of the date. */
const WRITTEN: Readonly<
    Record<Length, { month: 'long' | 'short' | 'numeric'; weekday: 'long' | 'short' }>
> = {
    long: { month: 'long', weekday: 'long' },
    medium: { month: 'short', weekday: 'short' },
    short: { month: 'numeric', weekday: 'short' },
};

/** The options that say what each part of a date is written as, none for a part that is not. */
interface Parts {
    readonly date?: string;
    readonly length?: string;
    readonly time?: string;
}

/** What `:datetime` names them, which writes both parts. */
const BOTH: Parts = { date: 'dateFields', length: 'dateLength', time: 'timePrecision' };

/** What the functions of one part name them. A time has no length. */
const NAMED: ReadonlyMap<string, Parts> = new Map([
    ['date', { date: 'fields', length: 'length' }],
    ['time', { time: 'precision' }],
]);

/** What a date is asked to be written with: what goes on from `before`, and what `call` names. */
function askedOf(before: Taken['options'], call: Called): Asked {
    const asked = new Asked();
    const options = [...before].filter(([option]) => KEPT.has(option));
    for (const [option, value] of call.options) {
        if (KEPT.has(option) || !call.variable.includes(option)) {
            options.push([option, value]);
        } else {
            asked.errors.push('bad_option');
        }
    }
    for (const [option, value] of sorted(options)) {
        asked.options.set(option, value);
    }
    return asked;
}

/**
 * `:date`, `:time` and `:datetime`.
 *
 * The time is written as it is in the value. No clock and no time zone of the machine has a say in
 * it, so a message is the same wherever it is written.
 */
export function dated(name: string, call: Called): Resolved | FunctionErrorKind {
    const operand = call.operand;
    if (operand === undefined || typeof operand.value !== 'string') {
        return 'bad_operand';
    }
    const read = moment(operand.value);
    if (read === undefined) {
        return 'bad_operand';
    }
    const [at, offset, leap] = read;
    const asked = askedOf(operand.options, call);
    const zone = asked.take('timeZone', (value) => [value])?.[0];
    if (zone === 'input' && offset === undefined) {
        asked.errors.push('bad_operand');
    } else if (
        zone !== undefined &&
        zone !== 'input' &&
        offset !== undefined &&
        same(zone) !== offset
    ) {
        // Another zone means another time, and the rules of every time zone are not here to say
        // which.
        return 'bad_option';
    }
    if (asked.options.has('timeZoneStyle')) {
        asked.errors.push('unsupported_operation');
    }
    const { date, length, time } = NAMED.get(name) ?? BOTH;
    const fields =
        date === undefined
            ? undefined
            : (asked.pick(date, FIELDS)?.[0] ?? FIELDS.get('year-month-day'));
    const long = (length === undefined ? undefined : asked.pick(length, LENGTHS)?.[0]) ?? 'medium';
    const precision =
        time === undefined ? undefined : (asked.pick(time, PRECISIONS)?.[0] ?? 'minute');
    const cycle = asked.pick('hour12', CYCLES)?.[0];
    const calendar = asked.take('calendar', (value) => (keyword(value) ? [value] : undefined))?.[0];
    const format = formatOf(fields, long, precision);
    return {
        value: operand.value,
        text: written(
            call.locale,
            leap,
            {
                ...format,
                hourCycle: cycle,
                // A keyword with no value names no calendar.
                calendar: calendar === '' ? undefined : calendar,
                timeZone: 'UTC',
            },
            at,
        ),
        options: asked.options,
        direction: call.locale.direction(),
        errors: asked.errors,
    };
}

/** The options in the order of their names. */
function sorted(options: [string, Taken][]): [string, Taken][] {
    return options.sort(([one], [other]) => byBytes(one, other));
}

/**
 * What `Intl` is asked for a date of these fields and this length, and a time of this precision.
 * A year, a month and a day are written as the locale writes a date of the length, and with a time
 * to the minute or the second as it writes the time of the short or medium length beside it, as
 * ICU4X does; the rest are written by their fields.
 */
function formatOf(
    fields: Fields | undefined,
    length: Length,
    precision: Precision | undefined,
): Intl.DateTimeFormatOptions {
    const plain = fields?.year === true && fields.weekday === undefined;
    if (plain && precision !== 'hour') {
        return {
            dateStyle: length,
            ...(precision === undefined
                ? {}
                : { timeStyle: precision === 'minute' ? 'short' : 'medium' }),
        };
    }
    const written: Intl.DateTimeFormatOptions = {};
    if (fields?.year === true) {
        written.year = 'numeric';
    }
    if (fields?.month === true) {
        written.month = WRITTEN[length].month;
    }
    if (fields?.day === true) {
        written.day = 'numeric';
    }
    if (fields?.weekday === true) {
        written.weekday = WRITTEN[length].weekday;
    }
    if (precision !== undefined) {
        written.hour = 'numeric';
    }
    if (precision === 'minute' || precision === 'second') {
        written.minute = '2-digit';
    }
    if (precision === 'second') {
        written.second = '2-digit';
    }
    return written;
}

/**
 * The text of `at` in the locale. A leap second is written as the 60th second, which a `Date` has
 * no place for: `at` is the second before it.
 */
function written(
    locale: Tag,
    leap: boolean,
    options: Intl.DateTimeFormatOptions,
    at: Date,
): string {
    const tag = locale.canonical().toString();
    // ICU4X writes a locale it has no data for as CLDR's root does, which `Intl` has no name for;
    // it would write it in the machine's own locale, and English is written in its place.
    const known = supported(tag) ? tag : 'en';
    const format = new Intl.DateTimeFormat(known, options);
    if (!leap) {
        return format.format(at);
    }
    const sixty = new Intl.NumberFormat(known).format(60);
    return format
        .formatToParts(at)
        .map(({ type, value }) => (type === 'second' ? sixty : value))
        .join('');
}

/** Whether `Intl` has data for the locale of `tag`, which it may not be able to read. */
function supported(tag: string): boolean {
    try {
        return Intl.DateTimeFormat.supportedLocalesOf(tag).length === 1;
    } catch {
        return false;
    }
}

/**
 * A date with or without a time, and its offset from UTC where it has one:
 * `2026-01-02T15:04:06+01:00`. A fraction of a second is read, and never written.
 */
const MOMENT =
    /^(\d{4})-(\d{2})-(\d{2})(?:T(\d{2}):(\d{2}):(\d{2})(?:\.\d{1,3})?(Z|[+-]\d{2}:\d{2})?)?$/;

/**
 * A date of `MOMENT`, its offset from UTC where it has one, and whether its second is a leap
 * second. A day past the end of its month falls in another month, which is how it is found.
 */
function moment(text: string): [Date, string | undefined, boolean] | undefined {
    const found = MOMENT.exec(text);
    if (found === null) {
        return undefined;
    }
    // A date alone is at midnight.
    const [years, months, days, hours, minutes, seconds] = (
        found.slice(1, 7) as (string | undefined)[]
    ).map((part) => Number(part ?? 0)) as [number, number, number, number, number, number];
    const zone = found[7];
    const at = new Date(0);
    at.setUTCFullYear(years, months - 1, days);
    at.setUTCHours(hours, minutes, Math.min(seconds, 59));
    const real =
        years > 0 && at.getUTCMonth() === months - 1 && hours < 24 && minutes < 60 && seconds <= 60;
    return real ? [at, zone === undefined ? undefined : same(zone), seconds === 60] : undefined;
}

/**
 * A time zone as the offset it has, where it is one that is always UTC: any other is compared as
 * it is written, which only the offset it writes is the same as.
 */
function same(zone: string): string {
    return ['Z', 'UTC', '-00:00'].includes(zone) ? '+00:00' : zone;
}
