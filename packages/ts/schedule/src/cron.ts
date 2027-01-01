// A five-field cron expression, or one of the shortcuts that stand for one, and the wall-clock
// minutes it names.

import { cut, longerThan, lower, smallest, trimmed } from '@nightworksio/lunarlight-shared';
import { daysIn } from '@nightworksio/lunarlight-calendar';

import { LAST_YEAR, type Wall, weekday } from './calendar.ts';
import { BOUNDS, type Field, MOST_BYTES, MOST_STEPS, ScheduleError } from './error.ts';

/**
 * The shortcuts an expression may be, each with the expression it stands for: the ones every cron
 * that reads shortcuts reads alike. `@reboot` is not among them, because it names no time.
 */
export const SHORTCUTS: Readonly<Record<string, string>> = {
    '@hourly': '0 * * * *',
    '@daily': '0 0 * * *',
    '@midnight': '0 0 * * *',
    '@weekly': '0 0 * * 0',
    '@monthly': '0 0 1 * *',
    '@yearly': '0 0 1 1 *',
    '@annually': '0 0 1 1 *',
};

/**
 * A schedule, as the minutes, hours, days of the month, months and days of the week it fires in,
 * read as the Rust crate `lunarlight-schedule` reads it.
 *
 * Each field takes numbers, `*`, ranges `a-b`, steps `/n` after `*` or a range, and lists joined by
 * `,`; Sunday is both `0` and `7`. Where both the day of the month and the day of the
 * week are narrowed, either is enough, and a field that starts with `*` is not narrowed, as Vixie
 * cron reads it. A step of a whole hour or day names the first value alone. Anything a dialect adds
 * on top is refused with its reason, and so is a step after a single number, such as `5/15`, which
 * crons read as the one number, as up to the field's end, or not at all.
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
        if (longerThan(text, MOST_BYTES)) {
            throw new ScheduleError('too_long');
        }
        let written = trimmed(text, ' \t');
        if (written.startsWith('@')) {
            written = SHORTCUTS[written] ?? '';
            if (written === '') {
                throw new ScheduleError('shortcut');
            }
        }
        const words = written.split(/[ \t]/).filter((word) => word !== '');
        if (!five(words)) {
            throw new ScheduleError('fields', undefined, words.length);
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
     * the year 9999. It is looked for a day at a time: an expression that is not refused names a
     * day of some month on some day of the week, and the calendar repeats every 400 years, so one
     * is found within them where the calendar does not end first.
     *
     * @internal
     */
    nextWall(from: Wall): Wall | undefined {
        let { year, month, day, hour, minute } = from;
        while (year <= LAST_YEAR) {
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
        return first === undefined ? undefined : [first, smallest(this.#fields.minute)];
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
        // In a leap year each month is as long as it ever is.
        return !this.values('month').some((month) =>
            this.values('day').some((day) => day <= daysIn(2000, month)),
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

/**
 * The values one part of a field names: a number, or a range or `*`, each with a step or without. A
 * step after a single number is refused, as crons read it three ways.
 */
function partValues(part: string, field: Field, low: number, high: number): number[] {
    refuseWords(part, field);
    const [range, stepped] = cut(part, '/') ?? [part];
    let step: number | undefined;
    if (stepped !== undefined) {
        step = number(stepped, field);
        if (step === 0 || step > MOST_STEPS[field]) {
            throw new ScheduleError('step', field);
        }
    }
    const ends = cut(range, '-');
    let first: number;
    let last: number;
    if (range === '*') {
        [first, last] = [low, high];
    } else if (ends !== undefined) {
        [first, last] = [number(ends[0], field), number(ends[1], field)];
    } else {
        first = number(range, field);
        if (step !== undefined) {
            throw new ScheduleError('step', field);
        }
        last = first;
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
        throw new ScheduleError(['l', 'w', 'lw'].includes(lower(word)) ? 'special' : 'name', field);
    }
}

/**
 * The number `digits` writes, ASCII digits alone. One too large for any field is read as near as a
 * double holds it, or as an infinity, either of which is past every field's bounds.
 */
function number(digits: string, field: Field): number {
    if (!/^\d+$/.test(digits)) {
        throw new ScheduleError('value', field);
    }
    return Number(digits);
}
