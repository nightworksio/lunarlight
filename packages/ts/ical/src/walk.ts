// The wall-clock times a rule names from a start, period by period, within a bound of work, as the
// Rust crate walks them. A wall clock is seconds from 1970 as if it were UTC's.
//
// Each period of the rule (a year, a month, a week, a day, or for a rule of hours, minutes or
// seconds a day of them) is taken in turn, every `INTERVAL`-th one from the start's. Its days are
// every day of the period that passes each `BY` part about days, once the defaults from the start
// are set; its times of day those `BYHOUR`, `BYMINUTE` and `BYSECOND` name, the start's where they
// name none. A period's times are each of its days at each time of day, in order, reached one at a
// time: `BYSETPOS` finds the one at a place from its day and its time of day by arithmetic, so a
// period of every second of a year costs no more than the times it picks. A walk ends once it has
// named `MOST_TIMES` times, or once the days of the periods it examined would pass a 400-year cycle
// of the calendar, and then says it was cut short.

import { civil, days as fromCivil } from '@nightworksio/lunarlight-bytes';
import { daysIn, leap, weekday as sundayFirst } from '@nightworksio/lunarlight-schedule';

import type { Rule } from './rule.ts';

/** The seconds of a day. */
export const DAY = 86_400;

/** The days of a 400-year cycle of the calendar: the most days a walk examines. */
export const CYCLE = 146_097;

/** The most times one walk names before it is cut short. */
export const MOST_TIMES = 10_000;

/** The last day `jiff` holds a wall clock on, from 1970. */
const LAST_DAY = 2_932_896;

/** What a walk found: the times in order, from the start on, and whether a bound of work ended it. */
export interface Walked {
    readonly times: number[];
    cutShort: boolean;
}

/** Where a walk ends. */
export interface Ends {
    /** The last day a time may be on, from 1970. */
    readonly lastDay: number;
    /** The day to start from where the rule has no `COUNT`. */
    readonly skipTo: number | undefined;
    /** Whether a time is past the rule's `UNTIL`. */
    readonly pastUntil: (wall: number) => boolean;
}

/** The day of the week of the day `day` from 1970, Monday as 0. */
export function weekdayOf(day: number): number {
    const [year, month, date] = civil(day);
    return (sundayFirst(year, month, date) + 6) % 7;
}

/** The days of `year`. */
function yearLength(year: number): number {
    return leap(year) ? 366 : 365;
}

/** The `BY` parts about days, with the defaults from the start. */
class Filter {
    readonly yearly: boolean;
    months: readonly number[];
    readonly weeks: readonly number[];
    readonly yearDays: readonly number[];
    monthDays: readonly number[];
    days: readonly (readonly [number, number])[];
    readonly weekStart: number;

    constructor(rule: Rule, startDay: number) {
        const [, startMonth, startDate] = civil(startDay);
        this.yearly = rule.frequency === 'YEARLY';
        this.months = rule.months;
        this.weeks = rule.weeks;
        this.yearDays = rule.yearDays;
        this.monthDays = rule.monthDays;
        this.days = rule.days.map((day) => [day.weekday, day.ordinal ?? 0] as const);
        this.weekStart = rule.weekStart;
        const named =
            this.weeks.length + this.yearDays.length + this.monthDays.length + this.days.length > 0;
        if (!named && rule.frequency === 'YEARLY') {
            this.months = this.months.length === 0 ? [startMonth] : this.months;
            this.monthDays = [startDate];
        } else if (!named && rule.frequency === 'MONTHLY') {
            this.monthDays = [startDate];
        } else if (!named && rule.frequency === 'WEEKLY') {
            this.days = [[weekdayOf(startDay), 0]];
        }
    }

    /** Whether the day `day` passes every part. */
    passes(day: number): boolean {
        const [year, month, date] = civil(day);
        const monthFirst = fromCivil(year, month, 1);
        const monthLast = monthFirst + daysIn(year, month) - 1;
        const yearFirst = fromCivil(year, 1, 1);
        const yearDay = day - yearFirst + 1;
        if (this.months.length > 0 && !this.months.includes(month)) {
            return false;
        }
        if (this.weeks.length > 0 && !this.#inWeeks(day, year)) {
            return false;
        }
        if (!Filter.#named(this.yearDays, yearDay, yearLength(year))) {
            return false;
        }
        if (!Filter.#named(this.monthDays, date, daysIn(year, month))) {
            return false;
        }
        if (this.days.length === 0) {
            return true;
        }
        // An nth weekday is counted in its month, or in its year where a yearly rule names no month.
        const [first, last] =
            this.yearly && this.months.length === 0
                ? [yearFirst, yearFirst + yearLength(year) - 1]
                : [monthFirst, monthLast];
        const nth = Math.floor((day - first) / 7) + 1;
        const back = -(Math.floor((last - day) / 7) + 1);
        const today = weekdayOf(day);
        return this.days.some(
            ([weekday, ordinal]) =>
                weekday === today && (ordinal === 0 || ordinal === nth || ordinal === back),
        );
    }

    /** Whether `at`, of `length`, is named by `values` from the start or the end, or none are named. */
    static #named(values: readonly number[], at: number, length: number): boolean {
        return values.length === 0 || values.includes(at) || values.includes(at - length - 1);
    }

    /** The first day of week 1 of `year`: the week, starting on the week's first day, that holds the 4th of January. */
    #weekOne(year: number): number {
        const fourth = fromCivil(year, 1, 4);
        return fourth - ((weekdayOf(fourth) - this.weekStart + 7) % 7);
    }

    /** Whether `day`, of the calendar year `year`, is in a week `BYWEEKNO` names, by the week's own year. */
    #inWeeks(day: number, year: number): boolean {
        let owner = year;
        if (day < this.#weekOne(year)) {
            owner = year - 1;
        } else if (day >= this.#weekOne(year + 1)) {
            owner = year + 1;
        }
        const first = this.#weekOne(owner);
        const weeks = (this.#weekOne(owner + 1) - first) / 7;
        const week = Math.floor((day - first) / 7) + 1;
        return this.weeks.includes(week) || this.weeks.includes(week - weeks - 1);
    }
}

/** The values of `named`, or `fallback` where it names none; a second of 60 is left out. */
function orElse(named: readonly number[], fallback: readonly number[]): number[] {
    return named.length === 0 ? [...fallback] : named.filter((value) => value < 60);
}

/** The places of a list of `count` that `positions` names, from one and from the end where negative. */
function positioned(positions: readonly number[], count: number): number[] {
    const places = new Set<number>();
    for (const position of positions) {
        // Stryker disable next-line EqualityOperator: no position is 0, the one place `>` and `>=` part.
        const place = position > 0 ? position - 1 : count + position;
        if (place >= 0 && place < count) {
            places.add(place);
        }
    }
    return [...places].sort((a, b) => a - b);
}

/**
 * The places a rule takes of `count` things it holds in order: every one where it names no
 * `BYSETPOS`, else those its positions name. They are given one at a time, so a period of many
 * times is never listed.
 */
function* places(positions: readonly number[], count: number): Generator<number> {
    if (positions.length === 0) {
        for (let place = 0; place < count; place += 1) {
            yield place;
        }
    } else {
        yield* positioned(positions, count);
    }
}

/**
 * The times at the places `taken` of a period of `days` each at `times`, as seconds from 1970: the
 * day `place / times`, at the time of day `place % times`.
 */
function* grid(
    days: readonly number[],
    times: readonly number[],
    taken: Iterable<number>,
): Generator<number> {
    for (const place of taken) {
        yield (
            Number(days[Math.floor(place / times.length)]) * DAY +
            Number(times[place % times.length])
        );
    }
}

/** Every whole number from 0 up to `to`. */
function upTo(to: number): number[] {
    return Array.from({ length: to }, (_, at) => at);
}

/**
 * The times `rule` names from `start`, within `ends`. The start is the first time whether the rule
 * names it or not, and counts toward its `COUNT`; it is not among the times answered.
 */
export function walk(rule: Rule, start: number, ends: Ends): Walked {
    const startDay = Math.floor(start / DAY);
    const filter = new Filter(rule, startDay);
    const walked: Walked = { times: [], cutShort: false };
    let counted = 1;
    let examined = 0;
    /** 'go', 'done' or 'cut' for the time `seconds`. */
    const offer = (seconds: number): 'go' | 'done' | 'cut' => {
        // A start past the last day or the `UNTIL` ends the walk here, and so does the time offered
        // after it, as it is later still, where `<=` would read the start as one before it.
        // Stryker disable next-line EqualityOperator: as said above, the walk ends with the same times either way.
        if (seconds < start) {
            return 'go';
        }
        const day = Math.floor(seconds / DAY);
        if (day > ends.lastDay || day > LAST_DAY || ends.pastUntil(seconds)) {
            return 'done';
        }
        if (seconds === start) {
            return 'go';
        }
        if (rule.count !== undefined && counted >= rule.count) {
            return 'done';
        }
        if (walked.times.length >= MOST_TIMES) {
            return 'cut';
        }
        walked.times.push(seconds);
        counted += 1;
        return 'go';
    };
    /** Whether to stop before a period from `firstDay`, `length` days long. */
    const stops = (firstDay: number, length: number): boolean => {
        if (firstDay > ends.lastDay) {
            return true;
        }
        if (examined + length > CYCLE) {
            walked.cutShort = true;
            return true;
        }
        examined += length;
        return false;
    };
    /** Offers each of `times`, and says whether the walk is over. */
    const offerAll = (times: Iterable<number>): boolean => {
        for (const time of times) {
            const step = offer(time);
            if (step !== 'go') {
                walked.cutShort ||= step === 'cut';
                return true;
            }
        }
        return false;
    };
    const skip = rule.count === undefined ? ends.skipTo : undefined;
    if (rule.withinADay()) {
        withinDays(rule, start, filter, skip, stops, offerAll);
    } else {
        periods(rule, start, filter, skip, stops, offerAll);
    }
    return walked;
}

/** The walk of a rule of days, weeks, months or years. */
function periods(
    rule: Rule,
    start: number,
    filter: Filter,
    skip: number | undefined,
    stops: (firstDay: number, length: number) => boolean,
    offerAll: (times: Iterable<number>) => boolean,
): void {
    const startDay = Math.floor(start / DAY);
    const of = start - startDay * DAY;
    const hours = orElse(rule.hours, [Math.floor(of / 3600)]);
    const minutes = orElse(rule.minutes, [Math.floor((of % 3600) / 60)]);
    const seconds = orElse(rule.seconds, [of % 60]);
    const times = hours.flatMap((hour) =>
        minutes.flatMap((minute) => seconds.map((second) => hour * 3600 + minute * 60 + second)),
    );
    // The `index`-th week starts on `7 * index` plus this, from 1970. The 1st of January 1970 was a
    // Thursday, so the first Monday was four days on, and a week from another day starts as many
    // days later again; a whole week more starts the same weeks.
    const weekOffset = filter.weekStart + 4;
    const indexOf = (day: number): number => {
        const [year, month] = civil(day);
        switch (rule.frequency) {
            case 'YEARLY':
                return year;
            case 'MONTHLY':
                return year * 12 + month - 1;
            case 'WEEKLY':
                return Math.floor((day - weekOffset) / 7);
            default:
                return day;
        }
    };
    const period = (index: number): [number, number] => {
        switch (rule.frequency) {
            case 'YEARLY':
                return [fromCivil(index, 1, 1), yearLength(index)];
            case 'MONTHLY': {
                const [year, month] = [Math.floor(index / 12), (((index % 12) + 12) % 12) + 1];
                return [fromCivil(year, month, 1), daysIn(year, month)];
            }
            case 'WEEKLY':
                return [index * 7 + weekOffset, 7];
            default:
                return [index, 1];
        }
    };
    const first = indexOf(startDay);
    let index = first;
    if (skip !== undefined) {
        index =
            first +
            Math.max(0, Math.floor((indexOf(skip) - first) / rule.interval)) * rule.interval;
    }
    for (;;) {
        const [firstDay, length] = period(index);
        if (stops(firstDay, length)) {
            return;
        }
        const days = upTo(length)
            .map((at) => firstDay + at)
            .filter((day) => filter.passes(day));
        const found = grid(days, times, places(rule.positions, days.length * times.length));
        if (offerAll(found)) {
            return;
        }
        index += rule.interval;
    }
}

/** The walk of a rule of hours, minutes or seconds: day by day, each day's places that count. */
function withinDays(
    rule: Rule,
    start: number,
    filter: Filter,
    skip: number | undefined,
    stops: (firstDay: number, length: number) => boolean,
    offerAll: (times: Iterable<number>) => boolean,
): void {
    const unit = rule.frequency === 'SECONDLY' ? 1 : rule.frequency === 'MINUTELY' ? 60 : 3600;
    const perDay = DAY / unit;
    const startDay = Math.floor(start / DAY);
    const of = start - startDay * DAY;
    const hours = orElse(rule.hours, upTo(24));
    const minutes = orElse(rule.minutes, unit <= 60 ? upTo(60) : [Math.floor((of % 3600) / 60)]);
    const seconds = orElse(rule.seconds, unit === 1 ? upTo(60) : [of % 60]);
    // The periods of a day the rule names, by their place in the day, and the times within one:
    // each in order, as the lists are sorted and each part rises within the one before it.
    const periods = new Set<number>();
    const within = new Set<number>();
    for (const hour of hours) {
        for (const minute of minutes) {
            for (const second of seconds) {
                const at = hour * 3600 + minute * 60 + second;
                periods.add(Math.floor(at / unit));
                within.add(at % unit);
            }
        }
    }
    const inner = [...within];
    const picked = [...places(rule.positions, inner.length)].map((place) => Number(inner[place]));
    const interval = rule.interval;
    const firstPlace = Math.floor(start / unit);
    // The periods by their remainder over the interval, so that a day's are found at once. Where the
    // interval is longer than a day, each period is a remainder of its own.
    const buckets = new Map<number, number[]>();
    for (const place of periods) {
        const remainder = place % interval;
        const bucket = buckets.get(remainder);
        if (bucket === undefined) {
            buckets.set(remainder, [place]);
        } else {
            bucket.push(place);
        }
    }
    let day = skip === undefined ? startDay : Math.max(startDay, skip);
    for (;;) {
        const dayPlace = day * perDay;
        // The first place from this day's that counts a whole number of intervals from the start's.
        const behind = (((dayPlace - firstPlace) % interval) + interval) % interval;
        const place = behind === 0 ? dayPlace : dayPlace + interval - behind;
        if (place >= dayPlace + perDay) {
            // A day that holds no place is not examined: on to the day of the next.
            day = Math.floor(place / perDay);
            continue;
        }
        if (stops(day, 1)) {
            return;
        }
        if (filter.passes(day)) {
            const aligned = buckets.get(place - dayPlace) ?? [];
            const found = aligned.flatMap((each) =>
                picked.map((offset) => (dayPlace + each) * unit + offset),
            );
            if (offerAll(found)) {
                return;
            }
        }
        day += 1;
    }
}
