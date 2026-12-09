// A five-field cron expression, or one of the four shortcuts that stand for one, and the
// wall-clock minutes it names.

import { utf8 } from '@nightworksio/lunarlight-bytes';

import { LAST_YEAR, type Wall, daysIn, weekday } from './calendar.ts';
import { BOUNDS, type Field, ScheduleError } from './error.ts';

/** The most bytes an expression may have, as UTF-8. */
export const MOST_BYTES = 1024;

/** The shortcuts an expression may be, each with the expression it stands for. */
export const SHORTCUTS: Readonly<Record<string, string>> = {
    '@hourly': '0 * * * *',
    '@daily': '0 0 * * *',
    '@weekly': '0 0 * * 0',
    '@monthly': '0 0 1 * *',
};

/** How many years ahead a next minute is looked for: the calendar repeats every 400. */
const HORIZON_YEARS = 400;

/** The bytes `text` has as UTF-8. */
export function bytesOf(text: string): number {
    return utf8(text).length;
}

/**
 * `text` without the spaces and tabs at its edges, a character at a time from each end, where a
 * pattern anchored at the end would be tried again from every character of a long run of them.
 */
function unpadded(text: string): string {
    let start = 0;
    while (/[ \t]/.test(text.charAt(start))) {
        start += 1;
    }
    let end = text.length;
    while (/[ \t]/.test(text.charAt(end - 1))) {
        end -= 1;
    }
    return text.slice(start, end);
}

/**
 * A schedule, as the minutes, hours, days of the month, months and days of the week it fires in,
 * read as the Rust crate `lunarlight-schedule` reads it.
 *
 * Each field takes numbers, `*`, ranges `a-b`, steps `/n` after `*`, a range or a number, and lists
 * joined by `,`; Sunday is both `0` and `7`. Where both the day of the month and the day of the
 * week are narrowed, either is enough, and a field that starts with `*` is not narrowed, as Vixie
 * cron reads it. Anything a dialect adds on top is refused with its reason.
 */
export class Cron {
    readonly #fields: Readonly<Record<Field, ReadonlySet<number>>>;
    readonly #eitherDay: boolean;

    private constructor(fields: Readonly<Record<Field, ReadonlySet<number>>>, eitherDay: boolean) {
        this.#fields = fields;
        this.#eitherDay = eitherDay;
    }

    /**
     * The schedule `text` names: five fields, or one of {@link SHORTCUTS}, with spaces and tabs
     * around and between them.
     *
     * @throws {ScheduleError} why it is no schedule.
     */
    static parse(text: string): Cron {
        if (bytesOf(text) > MOST_BYTES) {
            throw new ScheduleError('too_long');
        }
        let trimmed = unpadded(text);
        if (trimmed.startsWith('@')) {
            trimmed = SHORTCUTS[trimmed] ?? '';
            if (trimmed === '') {
                throw new ScheduleError('shortcut');
            }
        }
        const words = trimmed.split(/[ \t]+/).filter((word) => word !== '');
        if (!five(words)) {
            throw new ScheduleError('fields');
        }
        const [minute, hour, day, month, weekdays] = words;
        const fields = {
            minute: fieldValues(minute, 'minute'),
            hour: fieldValues(hour, 'hour'),
            day: fieldValues(day, 'day'),
            month: fieldValues(month, 'month'),
            weekday: fieldValues(weekdays, 'weekday'),
        };
        if (fields.weekday.delete(7)) {
            fields.weekday.add(0);
        }
        const cron = new Cron(fields, !day.startsWith('*') && !weekdays.startsWith('*'));
        if (cron.#never()) {
            throw new ScheduleError('never');
        }
        return cron;
    }

    /** The values `field` holds, from the least, Sunday as 0. */
    values(field: Field): number[] {
        return [...this.#fields[field]].sort((one, other) => one - other);
    }

    /** Whether a day either day field names is enough, which is so where both are narrowed. */
    eitherDay(): boolean {
        return this.#eitherDay;
    }

    /** Whether it fires in the minute `wall` names. */
    names(wall: Wall): boolean {
        return (
            this.#has('minute', wall.minute) &&
            this.#has('hour', wall.hour) &&
            this.#dated(wall.year, wall.month, wall.day)
        );
    }

    /**
     * The first minute it fires in, on a wall clock, from `from` on, or nothing before the end of
     * the year 9999.
     *
     * @internal
     */
    nextWall(from: Wall): Wall | undefined {
        const last = Math.min(from.year + HORIZON_YEARS, LAST_YEAR);
        let { year, month, day, hour, minute } = from;
        while (year <= last) {
            if (!this.#has('month', month)) {
                [year, month, day, hour, minute] = [
                    month === 12 ? year + 1 : year,
                    (month % 12) + 1,
                    1,
                    0,
                    0,
                ];
                continue;
            }
            const time = this.#dated(year, month, day) ? this.#timeFrom(hour, minute) : undefined;
            if (time !== undefined) {
                return { year, month, day, hour: time[0], minute: time[1] };
            }
            [hour, minute] = [0, 0];
            day += 1;
            if (day > daysIn(year, month)) {
                [year, month, day] = [month === 12 ? year + 1 : year, (month % 12) + 1, 1];
            }
        }
        return undefined;
    }

    #has(field: Field, value: number): boolean {
        return this.#fields[field].has(value);
    }

    #dated(year: number, month: number, day: number): boolean {
        const byDay = this.#has('day', day);
        const byWeekday = this.#has('weekday', weekday(year, month, day));
        return (
            (this.#eitherDay ? byDay || byWeekday : byDay && byWeekday) && this.#has('month', month)
        );
    }

    /** The first hour and minute it fires in from `hour`:`minute` on. */
    #timeFrom(hour: number, minute: number): readonly [number, number] | undefined {
        let first = this.#first('hour', hour);
        if (first === hour) {
            const sameHour = this.#first('minute', minute);
            if (sameHour !== undefined) {
                return [hour, sameHour];
            }
            first = this.#first('hour', hour + 1);
        }
        return first === undefined ? undefined : [first, Math.min(...this.#fields.minute)];
    }

    /** The least value of `field` from `from` on. */
    #first(field: Field, from: number): number | undefined {
        for (let value = from; value <= 59; value += 1) {
            if (this.#has(field, value)) {
                return value;
            }
        }
        return undefined;
    }

    /** Whether it names only days its months never have. */
    #never(): boolean {
        if (this.#eitherDay) {
            return false;
        }
        const longest = (month: number): number => (month === 2 ? 29 : daysIn(1, month));
        return !this.values('month').some((month) =>
            this.values('day').some((day) => day <= longest(month)),
        );
    }
}

/** Whether `words` are five. */
function five(
    words: readonly string[],
): words is readonly [string, string, string, string, string] {
    return words.length === 5;
}

/** The values one comma-separated field names. */
function fieldValues(word: string, field: Field): Set<number> {
    const [low, high] = BOUNDS[field];
    const held = new Set<number>();
    for (const part of word.split(',')) {
        for (const value of partValues(part, field, low, high)) {
            held.add(value);
        }
    }
    return held;
}

/** The values one part of a field names: a number, a range or `*`, each with a step or without. */
function partValues(part: string, field: Field, low: number, high: number): number[] {
    refuseWords(part, field);
    const slash = part.indexOf('/');
    const range = slash < 0 ? part : part.slice(0, slash);
    const step = slash < 0 ? undefined : number(part.slice(slash + 1), field);
    if (step !== undefined && (step === 0 || step > high)) {
        throw new ScheduleError('step', field);
    }
    const dash = range.indexOf('-');
    let first: number;
    let last: number;
    if (range === '*') {
        [first, last] = [low, high];
    } else if (dash >= 0) {
        [first, last] = [number(range.slice(0, dash), field), number(range.slice(dash + 1), field)];
    } else {
        first = number(range, field);
        last = step === undefined ? first : high;
    }
    if (first < low || first > high || last < low || last > high) {
        throw new ScheduleError('out_of_bounds', field);
    }
    if (first > last) {
        throw new ScheduleError('backwards', field);
    }
    const values: number[] = [];
    for (let value = first; value <= last; value += step ?? 1) {
        values.push(value);
    }
    return values;
}

/** Refuses `L`, `W`, `LW`, `#` and `?` as another dialect's, and any other word as a name. */
function refuseWords(part: string, field: Field): void {
    if (/[#?]/.test(part)) {
        throw new ScheduleError('special', field);
    }
    const word = /[A-Za-z]+/.exec(part)?.[0];
    if (word !== undefined) {
        throw new ScheduleError(
            ['l', 'w', 'lw'].includes(word.toLowerCase()) ? 'special' : 'name',
            field,
        );
    }
}

/** The number `digits` writes, ASCII digits alone; one too large for any field reads as past all. */
function number(digits: string, field: Field): number {
    if (!/^[0-9]+$/.test(digits)) {
        throw new ScheduleError('value', field);
    }
    const trimmed = digits.replace(/^0+/, '');
    return trimmed.length > 9 ? Number.MAX_SAFE_INTEGER : Number(trimmed);
}
