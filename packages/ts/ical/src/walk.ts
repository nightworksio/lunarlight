// The wall-clock times a rule names from a start, period by period, within a bound of work, as the
// Rust crate walks them. A wall clock is seconds from 1970 as if it were UTC's.
//
// Each period of the rule (a year, a month, a week, a day, or for a rule of hours, minutes or
// seconds a day of them) is taken in turn, every `INTERVAL`-th one from the start's. Its days are
// every day of the period that passes each `BY` part about days, once the defaults from the start
// are set; its times of day those `BYHOUR`, `BYMINUTE` and `BYSECOND` name, the start's where they
// name none. A period's times are each of its days at each time of day, in order, reached one at a
// time: `BYSETPOS` finds the one at a place from its day and its time of day by arithmetic, so a
// period of every second of a year costs no more than the times it picks.
//
// A walk is asked for the times from a wall clock on, the earliest that can matter to its caller,
// and names none before it. A rule with no `COUNT` is walked from the period that holds that clock;
// one with a `COUNT` numbers its times from its start. Where each of its periods holds as many
// times, as a rule of days with no `BY` part about days does, the periods between the start's and
// that clock's are counted by division; else they are each taken from the start's, and the times of
// one before that clock are counted by how many there are. Within a period, the place of its first
// time at or after that clock, or after the start, is found by halves, so no time before it is
// reached. A walk ends once it has named `MOST_TIMES` times, or once the days of the periods it
// examined would pass a 400-year cycle of the calendar, and then says it was cut short.
//
// A file holds as many rules as it has properties, so the bounds of one walk are no bound of all of
// them. The walks of one expansion, its zones' among them, share a `Budget`: times named and steps
// taken, a step being a day examined or a time of day a rule lays out before its first day. A
// period wholly before the earliest time that matters names nothing and is only counted. A year
// whose first weekday and whose leap years around it, or a month whose number, first weekday and
// length, are those of one whose days were examined holds as many days as that one, so it is
// counted from it in one step: a calendar of hundreds of counted rules from decades ago examines a
// few dozen periods of each. A week or a day is examined, a step a day, being few. A walk that
// would spend past what is left is cut short there, and each walk after it at once. An expansion
// takes a time for each `RDATE` and a step for each `EXDATE` from the same budget.

import {
    civil,
    days as fromCivil,
    daysIn,
    ERA,
    leap,
    weekday,
} from '@nightworksio/lunarlight-calendar';

import type { Frequency, Rule } from './rule.ts';

/** The seconds of a day. */
export const DAY = 86_400;

/** The days of a 400-year cycle of the calendar: the most days a walk examines. */
export const CYCLE: number = ERA;

/** The most times one walk names before it is cut short. */
export const MOST_TIMES = 10_000;

/**
 * The most times the walks of one expansion name together: twenty walks' worth. An expansion walks
 * each rule no further than the latest time it may still answer, so only a file made to spin comes
 * near it, as twenty thousand rules of every second would name two hundred million.
 */
export const MOST_TIMES_OF_AN_EXPANSION = 200_000;

/**
 * The most steps the walks of one expansion take together, each day examined and each time of day a
 * rule lays out: as many as 32 walks through a whole 400-year cycle, as a rule of a day there is
 * none of takes, of which a file may hold tens of thousands.
 */
export const MOST_STEPS_OF_AN_EXPANSION: number = CYCLE * 32;

/** What the walks of one expansion may still do together: the times they name, and their steps. */
export class Budget {
    times: number;
    steps: number;

    /** The whole budget of one expansion, or as much as is given. */
    constructor(
        times: number = MOST_TIMES_OF_AN_EXPANSION,
        steps: number = MOST_STEPS_OF_AN_EXPANSION,
    ) {
        this.times = times;
        this.steps = steps;
    }

    /** Takes one time to name and says so, or, where none is left, says not. */
    names(): boolean {
        if (this.times === 0) {
            return false;
        }
        this.times -= 1;
        return true;
    }

    /** Takes `steps` and says so, or, where fewer are left, takes none and says not. */
    takes(steps: number): boolean {
        if (steps > this.steps) {
            return false;
        }
        this.steps -= steps;
        return true;
    }
}

/** The last day `jiff` holds a wall clock on, from 1970. */
const LAST_DAY = 2_932_896;

/** What a walk found: the times in order, from the start on, and whether a bound of work ended it. */
export interface Walked {
    readonly times: number[];
    cutShort: boolean;
    /** How many times were offered, the start among them: the work of the walk. */
    offered: number;
    /** How many days were looked at by the rule's parts about days in periods of days or longer. */
    checked: number;
}

/** Where a walk starts and ends, as wall clocks: the times it names are between the two. */
export interface Ends {
    /** The earliest time that matters: none before it is named. Nothing names every time from the start. */
    readonly from: number | undefined;
    /** The last time that matters: a walk ends at the first after it, and passes no period after it. */
    readonly last: number;
    /** Whether a time is past the rule's `UNTIL`. */
    readonly pastUntil: (wall: number) => boolean;
}

/** The days of `year`. */
function yearLength(year: number): number {
    return leap(year) ? 366 : 365;
}

/** The first day of `month`, from 1 to 12, of `year`: a day every year has, so it always counts. */
function firstOf(year: number, month: number): number {
    return Number(fromCivil(year, month, 1));
}

/** The `BY` parts about days, with the defaults from the start. */
class Filter {
    readonly frequency: Frequency;
    readonly yearly: boolean;
    months: readonly number[];
    readonly weeks: readonly number[];
    readonly yearDays: readonly number[];
    monthDays: readonly number[];
    days: readonly (readonly [number, number])[];
    readonly weekStart: number;

    constructor(rule: Rule, startDay: number) {
        const [, startMonth, startDate] = civil(startDay);
        this.frequency = rule.frequency;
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
            this.days = [[weekday(startDay), 0]];
        }
    }

    /** Whether the day `day` passes every part. */
    passes(day: number): boolean {
        const [year, month, date] = civil(day);
        const monthFirst = firstOf(year, month);
        const monthLast = monthFirst + daysIn(year, month) - 1;
        const yearFirst = firstOf(year, 1);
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
        const today = weekday(day);
        return this.days.some(
            ([weekday, ordinal]) =>
                weekday === today && (ordinal === 0 || ordinal === nth || ordinal === back),
        );
    }

    /**
     * How many days each period holds where every period of the rule holds as many, known
     * without looking at one: a day with no part, a week of the weekdays named, a month of days
     * of the month every month has, a year of those in each month named, or of days of the year
     * every year has. Nothing where the parts may pass more days in one period than in another.
     * RFC 5545 allows no other part about days on a rule of its frequency than those looked at,
     * and a rule holds each of its lists sorted and each value once, so a list's length is how
     * many it names.
     */
    daysOfEach(): number | undefined {
        const none = (...parts: (readonly unknown[])[]): boolean =>
            parts.every((part) => part.length === 0);
        switch (this.frequency) {
            case 'DAILY':
                return none(this.months, this.monthDays, this.days) ? 1 : undefined;
            case 'WEEKLY':
                return none(this.months) ? this.days.length : undefined;
            case 'MONTHLY':
                return none(this.months, this.days)
                    ? inEvery(this.monthDays, SHORTEST_MONTH)
                    : undefined;
            // A year: a rule of hours or less holds no days to count.
            default: {
                if (none(this.weeks, this.yearDays, this.days)) {
                    const months = this.months.length === 0 ? 12 : this.months.length;
                    const days = inEvery(this.monthDays, SHORTEST_MONTH);
                    return days === undefined ? undefined : days * months;
                }
                return none(this.months, this.weeks, this.monthDays, this.days)
                    ? inEvery(this.yearDays, SHORTEST_YEAR)
                    : undefined;
            }
        }
    }

    /**
     * What decides which days of the period from `firstDay`, `length` days long, pass the rule,
     * where that is known: of a year, its first weekday and the lengths of it and the years either
     * side, which place its weeks; of a month, its first weekday, its number and its length.
     * Nothing for a week or a day, which are examined, being a few days.
     */
    shape(firstDay: number, length: number): string | undefined {
        const [year, month] = civil(firstDay);
        const first = weekday(firstDay);
        if (this.frequency === 'YEARLY') {
            return `${first} ${yearLength(year - 1)} ${length} ${yearLength(year + 1)}`;
        }
        if (this.frequency === 'MONTHLY' && this.weeks.length + this.yearDays.length === 0) {
            return `${first} ${month} ${length}`;
        }
        return undefined;
    }

    /** Whether `at`, of `length`, is named by `values` from the start or the end, or none are named. */
    static #named(values: readonly number[], at: number, length: number): boolean {
        return values.length === 0 || values.includes(at) || values.includes(at - length - 1);
    }

    /** The first day of week 1 of `year`: the week, starting on the week's first day, that holds the 4th of January. */
    #weekOne(year: number): number {
        const fourth = firstOf(year, 1) + 3;
        return fourth - ((weekday(fourth) - this.weekStart + 7) % 7);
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

/** The days of the shortest month, February's of a common year. */
const SHORTEST_MONTH = 28;

/** The days of a common year. */
const SHORTEST_YEAR = 365;

/**
 * How many days `values`, at least one, names in every month, or year, of at least `least` days,
 * where that is known: each counted from the start, or each from the end, and each within `least`,
 * so that each names a day of its own in every one. Counted from both ends, the 28th and the last
 * are one day in a February of 28 days and two in every other month. The defaults from the start
 * name a day of the month where a rule names no day, so a list looked at here names one.
 */
function inEvery(values: readonly number[], least: number): number | undefined {
    const fromStart = values.every((value) => value >= 1 && value <= least);
    const fromEnd = values.every((value) => value >= -least && value <= -1);
    return fromStart || fromEnd ? values.length : undefined;
}

/** The values of `named`, or `fallback` where it names none; a second of 60 is left out. */
function orElse(named: readonly number[], fallback: readonly number[]): number[] {
    return named.length === 0 ? [...fallback] : named.filter((value) => value < 60);
}

/** The places of a list of `count` that `positions` names, from one and from the end where negative. */
function positioned(positions: readonly number[], count: number): number[] {
    const places = new Set<number>();
    for (const position of positions) {
        // A position from the start is 1 or more, and one from the end -1 or less.
        const place = position >= 1 ? position - 1 : count + position;
        if (place >= 0 && place < count) {
            places.add(place);
        }
    }
    return [...places].sort((a, b) => a - b);
}

/** Things held in order by place: how many there are, and the one at a place. */
interface Placed {
    readonly length: number;
    at(place: number): number;
}

/**
 * The times of a period, as wall clocks: each of `units` at each of `within`, in order, a unit's
 * start `base` plus it, times `seconds`. They are held as the two lists, so that the time at a place
 * is found without those before it.
 */
function grid(
    units: readonly number[],
    base: number,
    seconds: number,
    within: readonly number[],
): Placed {
    return {
        length: units.length * within.length,
        at: (place) =>
            (base + Number(units[Math.floor(place / within.length)])) * seconds +
            Number(within[place % within.length]),
    };
}

/** Of `all`, those a rule takes: every one where it names no `BYSETPOS`, else those its positions name. */
function taken(positions: readonly number[], all: Placed): Placed {
    if (positions.length === 0) {
        return all;
    }
    const places = positioned(positions, all.length);
    return { length: places.length, at: (place) => all.at(Number(places[place])) };
}

/** How many of the places from 0 to `length` `before` holds of, it holding of each up to one and none after. */
export function search(length: number, before: (place: number) => boolean): number {
    let [low, high] = [0, length];
    while (low < high) {
        const middle = Math.floor((low + high) / 2);
        if (before(middle)) {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    return low;
}

/** Every whole number from 0 up to `to`. */
function upTo(to: number): number[] {
    return Array.from({ length: to }, (_, at) => at);
}

/**
 * The times `rule` names from `start`, within `ends`, its work taken from `budget`. The start is
 * the first time whether the rule names it or not, and counts toward its `COUNT`; it is not among
 * the times answered.
 */
export function walk(rule: Rule, start: number, ends: Ends, budget: Budget): Walked {
    const startDay = Math.floor(start / DAY);
    const filter = new Filter(rule, startDay);
    const walked: Walked = { times: [], cutShort: false, offered: 0, checked: 0 };
    let counted = 1;
    let examined = 0;
    /** Whether the time `seconds` is within the ends: by the last, of the years held, by the `UNTIL`. */
    const within = (seconds: number): boolean =>
        seconds <= ends.last && Math.floor(seconds / DAY) <= LAST_DAY && !ends.pastUntil(seconds);
    /** 'go', 'done' or 'cut' for the time `seconds`, the start or a later one. */
    const offer = (seconds: number): 'go' | 'done' | 'cut' => {
        walked.offered += 1;
        if (!within(seconds)) {
            return 'done';
        }
        if (seconds === start) {
            return 'go';
        }
        if (rule.count !== undefined && counted >= rule.count) {
            return 'done';
        }
        if (walked.times.length >= MOST_TIMES || !budget.names()) {
            return 'cut';
        }
        walked.times.push(seconds);
        counted += 1;
        return 'go';
    };
    /** Takes a step for each of `count` times of day before they are laid out, or cuts the walk. */
    const laysOut = (count: number): boolean => {
        if (budget.takes(count)) {
            return true;
        }
        walked.cutShort = true;
        return false;
    };
    /**
     * Whether to stop before a period from `firstDay`, `length` days long, taking `steps` from the
     * budget: one a day where its days are to be examined, one where it is counted from a period of
     * its shape.
     */
    const stops = (firstDay: number, length: number, steps: number): boolean => {
        if (firstDay * DAY > ends.last) {
            return true;
        }
        if (examined + length > CYCLE || !budget.takes(steps)) {
            walked.cutShort = true;
            return true;
        }
        examined += length;
        return false;
    };
    /**
     * Offers the times of a period, and says whether the walk is over. A time before the start or
     * the earliest that matters is not offered: those after the start are counted toward the
     * `COUNT` by their number, and the last of them ends the walk where it is past the ends, as
     * the first such would, the times rising with their place.
     */
    const offerAll = (times: Placed): boolean => {
        const before = (seconds: number): number =>
            search(times.length, (place) => times.at(place) < seconds);
        const first = before(Math.max(ends.from ?? start, start));
        const passed = first - before(start + 1);
        if (passed > 0) {
            counted += passed;
            if (
                !within(times.at(first - 1)) ||
                (rule.count !== undefined && counted > rule.count)
            ) {
                return true;
            }
        }
        for (let place = first; place < times.length; place += 1) {
            const step = offer(times.at(place));
            if (step !== 'go') {
                walked.cutShort ||= step === 'cut';
                return true;
            }
        }
        return false;
    };
    /** Counts `times` more of the rule's, passed over, and says whether its `COUNT` is reached. */
    const counts = (times: number): boolean => {
        counted += times;
        return rule.count !== undefined && counted >= rule.count;
    };
    /** Counts the `length` days of a period as looked at by the rule's parts about days. */
    const checks = (length: number): void => {
        walked.checked += length;
    };
    const steps = { stops, laysOut, counts, within, checks };
    if (rule.withinADay()) {
        const from = rule.count === undefined ? ends.from : undefined;
        withinDays(rule, start, filter, from, steps, offerAll);
    } else {
        periods(rule, start, filter, ends.from, steps, offerAll);
    }
    return walked;
}

/**
 * Whether to stop before a period from `firstDay`, `length` days long, taking `steps`, whether the
 * budget lays out `count` times of day, each step taken where it is, the times passed over counted,
 * whether a time is within the ends, and the days looked at counted.
 */
interface Steps {
    readonly stops: (firstDay: number, length: number, steps: number) => boolean;
    readonly laysOut: (count: number) => boolean;
    readonly counts: (times: number) => boolean;
    readonly within: (seconds: number) => boolean;
    readonly checks: (length: number) => void;
}

/**
 * The walk of a rule of days, weeks, months or years, from the period that holds `from` where it
 * has no `COUNT`, else from the start's.
 */
function periods(
    rule: Rule,
    start: number,
    filter: Filter,
    from: number | undefined,
    { stops, laysOut, counts, within, checks }: Steps,
    offerAll: (times: Placed) => boolean,
): void {
    const startDay = Math.floor(start / DAY);
    const of = start - startDay * DAY;
    const hours = orElse(rule.hours, [Math.floor(of / 3600)]);
    const minutes = orElse(rule.minutes, [Math.floor((of % 3600) / 60)]);
    const seconds = orElse(rule.seconds, [of % 60]);
    if (!laysOut(hours.length * minutes.length * seconds.length)) {
        return;
    }
    const times = hours.flatMap((hour) =>
        minutes.flatMap((minute) => seconds.map((second) => hour * 3600 + minute * 60 + second)),
    );
    // The `index`-th week starts on `7 * index` plus this, from 1970: the days from the 1st of
    // January 1970 to the week's first day nearest it, by the weekday `calendar` says that day was,
    // so that no week here counts from a day of its own. A whole week more starts the same weeks.
    const weekOffset = filter.weekStart - weekday(0);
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
                return [firstOf(index, 1), yearLength(index)];
            case 'MONTHLY': {
                const [year, month] = [Math.floor(index / 12), (((index % 12) + 12) % 12) + 1];
                return [firstOf(year, month), daysIn(year, month)];
            }
            case 'WEEKLY':
                return [index * 7 + weekOffset, 7];
            default:
                return [index, 1];
        }
    };
    const first = indexOf(startDay);
    // The periods the rule takes from the start's to the one at or before the earliest time that
    // matters.
    const ahead =
        from === undefined
            ? 0
            : Math.max(0, Math.floor((indexOf(Math.floor(from / DAY)) - first) / rule.interval));
    let index = rule.count === undefined ? first + ahead * rule.interval : first;
    // How many times each period holds, where every one holds as many: its days by its times of
    // day, those `BYSETPOS` takes of them where it names any.
    const daysOfEach = filter.daysOfEach();
    const all = daysOfEach === undefined ? undefined : daysOfEach * times.length;
    const each =
        all === undefined || rule.positions.length === 0
            ? all
            : positioned(rule.positions, all).length;
    // How many days pass the rule in a period of each shape examined, so that a later period of the
    // shape before the earliest time that matters is counted without its days being examined.
    const shapes = new Map<string, number>();
    for (;;) {
        const [firstDay, length] = period(index);
        const end = (firstDay + length) * DAY;
        // A period of a rule with a `COUNT`, wholly before the earliest time that matters, whose
        // last second, and so every time it names, is within the ends. The start's is examined
        // before any other, so it is never counted from one of its shape.
        const passed =
            rule.count !== undefined && from !== undefined && end <= from && within(end - 1);
        const shape = passed ? filter.shape(firstDay, length) : undefined;
        const known = shape === undefined ? undefined : shapes.get(shape);
        if (known !== undefined) {
            // Counted as the period of its shape that was examined, in one step.
            if (stops(firstDay, length, 1)) {
                return;
            }
            const all = known * times.length;
            const held = rule.positions.length === 0 ? all : positioned(rule.positions, all).length;
            if (counts(held)) {
                return;
            }
            index += rule.interval;
            continue;
        }
        if (stops(firstDay, length, length)) {
            return;
        }
        checks(length);
        const days = upTo(length)
            .map((at) => firstDay + at)
            .filter((day) => filter.passes(day));
        if (shape !== undefined) {
            shapes.set(shape, days.length);
        }
        if (offerAll(taken(rule.positions, grid(days, 0, DAY, times)))) {
            return;
        }
        if (index === first && ahead > 1 && each !== undefined) {
            // The periods between the start's and the one `ahead` on are after the start and before
            // the earliest time that matters, each of `each` times: counted, not taken.
            if (counts((ahead - 1) * each)) {
                return;
            }
            index = first + ahead * rule.interval;
        } else {
            index += rule.interval;
        }
    }
}

/** The seconds a rule of seconds or minutes steps by; a rule of hours steps by 3600. */
const UNIT_SECONDS: Partial<Readonly<Record<Frequency, number>>> = { SECONDLY: 1, MINUTELY: 60 };

/**
 * The periods of `unit` seconds of a day the rule names by its `hours`, `minutes` and `seconds`, by
 * their place in the day, and the times within one: each in order, as the lists are sorted and each
 * part rises within the one before it.
 */
function dayParts(
    hours: readonly number[],
    minutes: readonly number[],
    seconds: readonly number[],
    unit: number,
): [Set<number>, Set<number>] {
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
    return [periods, within];
}

/**
 * The `periods` by their remainder over `interval`, so that a day's are found at once. Where the
 * interval is longer than a day, each period is a remainder of its own.
 */
function bucketed(periods: Iterable<number>, interval: number): Map<number, number[]> {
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
    return buckets;
}

/** The walk of a rule of hours, minutes or seconds: day by day, each day's places that count. */
function withinDays(
    rule: Rule,
    start: number,
    filter: Filter,
    from: number | undefined,
    { stops, laysOut }: Steps,
    offerAll: (times: Placed) => boolean,
): void {
    const unit = UNIT_SECONDS[rule.frequency] ?? 3600;
    const perDay = DAY / unit;
    const startDay = Math.floor(start / DAY);
    const of = start - startDay * DAY;
    const hours = orElse(rule.hours, upTo(24));
    const minutes = orElse(rule.minutes, unit <= 60 ? upTo(60) : [Math.floor((of % 3600) / 60)]);
    const seconds = orElse(rule.seconds, unit === 1 ? upTo(60) : [of % 60]);
    if (!laysOut(hours.length * minutes.length * seconds.length)) {
        return;
    }
    const [periods, within] = dayParts(hours, minutes, seconds, unit);
    const inner = [...within];
    const picks = taken(rule.positions, {
        length: inner.length,
        at: (place) => Number(inner[place]),
    });
    const picked = Array.from({ length: picks.length }, (_, place) => picks.at(place));
    const interval = rule.interval;
    const firstPlace = Math.floor(start / unit);
    const buckets = bucketed(periods, interval);
    let day = from === undefined ? startDay : Math.max(startDay, Math.floor(from / DAY));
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
        if (stops(day, 1, 1)) {
            return;
        }
        const aligned = buckets.get(place - dayPlace) ?? [];
        if (filter.passes(day) && offerAll(grid(aligned, dayPlace, unit, picked))) {
            return;
        }
        day += 1;
    }
}
