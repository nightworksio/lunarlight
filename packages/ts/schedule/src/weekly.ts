// Quiet hours kept on chosen days of the week, joined into one window.
//
// A window is the union of parts, each on a set of days: the hours of a day, or the whole of it.
// Each part's run on each of its days is minutes of a week from Monday's midnight, and the runs that
// touch or overlap are one. Each joined run is placed in the zone day by day as a `Quiet` places its
// stretch, and the stretches of two runs that the clocks bring together, where the minutes between
// them are skipped, are one too.

import { cut, itemAt, longerThan, lower, trimmed } from '@nightworksio/lunarlight-shared';
import { weekday } from '@nightworksio/lunarlight-calendar';
import type { Clock } from '@nightworksio/lunarlight-clock';

import { type Wall, at, dayOf, fromSeconds, seconds } from './calendar.ts';
import { MOST_BYTES, ScheduleError } from './error.ts';
import { DAY, Stretch, clock, hours } from './quiet.ts';
import { formatter, instant, wallOf } from './zone.ts';

/** The minutes in a week. */
const WEEK = 7 * DAY;

/** The days, from Monday, as a part names them. */
const NAMES = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];

/**
 * How many days before the one an instant falls on a stretch that holds it may start, as the
 * crate's `tables.json` holds it: two weeks. The parts hold the wall clock for less than a week
 * without a break, so the stretch of it that holds the instant, or comes next, starts within a week
 * before it. Where the clocks skip the minutes between that stretch and the one before, the two are
 * one, which starts within the week before that: the same stretch a week earlier is the earliest it
 * can take in, as taking in an earlier one would need the same minutes of the week skipped twice, a
 * week apart, and no zone of the time zone database does that.
 */
export const DAYS_BEFORE = 14;

/**
 * How many days after the one an instant falls on the stretch after it is looked for, as the
 * crate's `tables.json` holds it: two weeks. The next stretch ends within a week of the instant, or
 * of the day after where the clocks went back across midnight. Where the clocks skip that stretch
 * whole, or skip the minutes between it and the one after, the next ends within a week of it. No
 * zone of the time zone database skips or repeats more than a day, and in none do two changes of
 * its clocks fall close enough together for a third week to be needed.
 */
export const DAYS_AFTER = 14;

/** The day `name` names, from Monday as 0. */
function offset(name: string): number {
    const day = NAMES.findIndex((known) => lower(known) === lower(name));
    if (day < 0) {
        throw new ScheduleError('days');
    }
    return day;
}

/** The day of the week of `wall`, from Monday as 0. */
function fromMonday(wall: Wall): number {
    return weekday(dayOf(wall.year, wall.month, wall.day));
}

/** The bit of `day`, a day of the week with Sunday as 0. */
function bit(day: number): number {
    if (!Number.isInteger(day) || day < 0 || day > 6) {
        throw new RangeError(`${String(day)} is no day of the week`);
    }
    return 1 << ((day + 6) % 7);
}

/**
 * A set of the days of the week, as the Rust crate's `Days`: written as English's three-letter
 * names, `Mon` to `Sun`, in any case, each alone or as a range from one to another, joined by `,`.
 * A range may run past Sunday, as a week does: `Fri-Mon` is Friday to Monday.
 */
export class Days {
    /** Every day of the week. */
    static readonly EVERY: Days = new Days(0b111_1111);
    /** No day. */
    static readonly NONE: Days = new Days(0);

    /** A bit for each day, Monday's the lowest. */
    private readonly bits: number;

    private constructor(bits: number) {
        this.bits = bits;
    }

    /**
     * The days `text` names.
     *
     * @throws {ScheduleError} `days` where it is not names of days, alone or as ranges, joined by
     * `,`.
     */
    static parse(text: string): Days {
        let bits = 0;
        for (const item of text.split(',')) {
            const [from, to] = cut(item, '-') ?? [item, item];
            const first = offset(from);
            const last = offset(to);
            for (let day = first; ; day = (day + 1) % 7) {
                bits |= 1 << day;
                if (day === last) {
                    break;
                }
            }
        }
        return new Days(bits);
    }

    /**
     * The set of `days`, each a day of the week with Sunday as 0, as `Date#getDay` counts them.
     *
     * @throws {RangeError} for a number that is no day of the week.
     */
    static of(days: Iterable<number>): Days {
        let bits = 0;
        for (const day of days) {
            bits |= bit(day);
        }
        return new Days(bits);
    }

    /**
     * Whether `day`, with Sunday as 0, is among them.
     *
     * @throws {RangeError} for a number that is no day of the week.
     */
    holds(day: number): boolean {
        return (this.bits & bit(day)) !== 0;
    }

    /** Whether there is no day among them. */
    isEmpty(): boolean {
        return this.bits === 0;
    }

    /**
     * The days from Monday, each run of two or more as a range: `Mon-Fri`, `Mon,Wed-Thu`. A set
     * read from `Fri-Mon` is written `Mon,Fri-Sun`, which reads as the same days.
     */
    toString(): string {
        const runs: [number, number][] = [];
        for (let day = 0; day < 7; day += 1) {
            const last = runs.at(-1);
            if (!this.holds((day + 1) % 7)) {
                continue;
            }
            if (last !== undefined && last[1] + 1 === day) {
                last[1] = day;
            } else {
                runs.push([day, day]);
            }
        }
        return runs
            .map(([first, last]) =>
                first === last ? NAMES[first] : `${NAMES[first]}-${NAMES[last]}`,
            )
            .join(',');
    }
}

/** One part of a {@link Weekly} window: the hours of a day, or the whole of it, on each of a set of days. */
export class Part {
    /** The days it is kept on. */
    readonly days: Days;
    /** When it starts and ends, in minutes from midnight, or nothing for the whole day. */
    readonly hours: readonly [number, number] | undefined;

    private constructor(days: Days, hours: readonly [number, number] | undefined) {
        this.days = days;
        this.hours = hours;
    }

    /**
     * The part `text` describes: days, as {@link Days.parse} reads them, and after spaces or tabs a
     * window as {@link Quiet} reads one, or no window for the whole of each day.
     *
     * @throws {ScheduleError} why it is no part.
     */
    static parse(text: string): Part {
        if (longerThan(text, MOST_BYTES)) {
            throw new ScheduleError('too_long');
        }
        const part = trimmed(text, ' \t');
        const blank = /[ \t]/.exec(part);
        if (blank === null) {
            return Part.whole(Days.parse(part));
        }
        const days = Days.parse(part.slice(0, blank.index));
        const [from, to] = hours(part.slice(blank.index + 1));
        return Part.between(days, from, to);
    }

    /**
     * The whole of each of `days`, from its midnight to the next.
     *
     * @throws {ScheduleError} `days` where there are none.
     */
    static whole(days: Days): Part {
        if (days.isEmpty()) {
            throw new ScheduleError('days');
        }
        return new Part(days, undefined);
    }

    /**
     * From `from` to `to`, in minutes from midnight, on each of `days`, into the next day where `to`
     * is before `from`.
     *
     * @throws {ScheduleError} `days` where there are no days, `time` where a time is no minute of a
     * day, and `no_width` where the two are the same.
     */
    static between(days: Days, from: number, to: number): Part {
        if (days.isEmpty()) {
            throw new ScheduleError('days');
        }
        if (![from, to].every((time) => Number.isInteger(time) && time >= 0 && time < DAY)) {
            throw new ScheduleError('time');
        }
        if (from === to) {
            throw new ScheduleError('no_width');
        }
        return new Part(days, [from, to]);
    }

    /** The part as it is read: its days, and its window where it has one. */
    toString(): string {
        const window =
            this.hours === undefined ? '' : ` ${clock(this.hours[0])}-${clock(this.hours[1])}`;
        return `${this.days.toString()}${window}`;
    }
}

/** One run of a window's part on the wall clock: the minute of the week it starts at, and how long it lasts. */
interface Run {
    readonly start: number;
    readonly length: number;
}

/**
 * Quiet hours on chosen days of the week, read in a zone, as the Rust crate's `Weekly`: the union
 * of its parts. `Mon-Fri 22:00-07:00; Sat-Sun` is one stretch from Friday at 22:00 to Monday's
 * midnight. A part that crosses midnight belongs to the day it starts on.
 */
export class Weekly {
    /** The parts, as they were given. */
    readonly parts: readonly Part[];
    /** The zone the days and times of day are read in. */
    readonly zone: string;
    /** The runs of the parts, by the minute of the week each starts at. */
    private readonly runs: readonly Run[];

    private constructor(parts: readonly Part[], zone: string, runs: readonly Run[]) {
        this.parts = parts;
        this.zone = zone;
        this.runs = runs;
    }

    /**
     * The window of `parts`, joined, read in `zone`. No part is no window: it holds no instant.
     *
     * @throws {ScheduleError} `always` where the parts hold every minute of the week, and the
     * `RangeError` of a zone `Intl` does not know.
     */
    static of(parts: Iterable<Part>, zone: string): Weekly {
        formatter(zone);
        const given = [...parts];
        return new Weekly(given, zone, runs(given));
    }

    /**
     * The window `text` describes: parts, as {@link Part.parse} reads each, joined by `;`.
     *
     * @throws {ScheduleError} why the first part that is none is none, `always` as {@link Weekly.of}
     * says, and `too_long` past {@link MOST_BYTES}.
     */
    static parse(text: string, zone: string): Weekly {
        if (longerThan(text, MOST_BYTES)) {
            throw new ScheduleError('too_long');
        }
        return Weekly.of(
            text.split(';').map((part) => Part.parse(part)),
            zone,
        );
    }

    /**
     * The first stretch of the window that ends after `after`: the one `after` is inside, or else
     * the next. Nothing where there is none before the end of the year 9999, or where the window has
     * no part. A stretch runs over as many parts as touch or overlap, and over a gap the clocks skip
     * between two of them; one that falls wholly in a gap is passed over.
     */
    stretch(after: Date): Stretch | undefined {
        const today = wallOf(this.zone, after);
        if (today === undefined) {
            return undefined;
        }
        const midnight = seconds(at(today, 0));
        let joined: Stretch | undefined;
        for (let count = -DAYS_BEFORE; count <= DAYS_AFTER; count += 1) {
            const day = fromSeconds(midnight + count * 86_400);
            const found = day === undefined ? [] : this.runsOn(day).map((run) => this.on(day, run));
            for (const next of found) {
                if (next !== undefined) {
                    joined = joinedWith(joined, next, after);
                }
            }
        }
        return joined !== undefined && endsAfter(joined, after) ? joined : undefined;
    }

    /** Whether `moment` is inside the window. */
    holds(moment: Date): boolean {
        return this.stretch(moment)?.holds(moment) === true;
    }

    /** Whether `clock`'s now is inside the window. */
    holdsNow(clock: Clock): boolean {
        return this.holds(clock.now());
    }

    /** Where `moment` is inside the window, when that stretch of it ends. */
    ends(moment: Date): Date | undefined {
        const stretch = this.stretch(moment);
        return stretch?.holds(moment) === true ? stretch.end : undefined;
    }

    /** The window as it is read: its parts, joined by `; `. */
    toString(): string {
        return this.parts.map(String).join('; ');
    }

    /** The runs that start on `day`, in order. */
    private runsOn(day: Wall): Run[] {
        const from = fromMonday(day) * DAY;
        return this.runs.filter((run) => run.start >= from && run.start < from + DAY);
    }

    /** The stretch of `run` that starts on `day`. */
    private on(day: Wall, run: Run): Stretch | undefined {
        const start = at(day, run.start % DAY);
        const end = fromSeconds(seconds(start) + run.length * 60);
        const first = instant(this.zone, start, 'jump');
        const last = end === undefined ? undefined : instant(this.zone, end, 'jump');
        return first === undefined || last === undefined
            ? undefined
            : new Stretch(new Date(first * 1000), new Date(last * 1000));
    }
}

/** Each minute of the week `part` starts at, from Monday's midnight, with the minute it ends at. */
function spans(part: Part): [number, number][] {
    const [from, length] =
        part.hours === undefined
            ? [0, DAY]
            : [part.hours[0], (part.hours[1] + DAY - part.hours[0]) % DAY];
    // Each day of the week, from Monday, whose weekday is counted from Sunday.
    return [0, 1, 2, 3, 4, 5, 6]
        .filter((day) => part.days.holds((day + 1) % 7))
        .map((day): [number, number] => [day * DAY + from, day * DAY + from + length]);
}

/**
 * The stretch `joined`, the one so far, once `next`, which starts no earlier, is read: the two as
 * one where `next` starts before `joined` ends, and otherwise `next`, unless `joined` ends after
 * `after`. A stretch that ends after `after` is kept once one starts after it, as every stretch
 * from there starts later still.
 */
function joinedWith(joined: Stretch | undefined, next: Stretch, after: Date): Stretch {
    if (joined !== undefined && next.start.getTime() <= joined.end.getTime()) {
        const end = Math.max(joined.end.getTime(), next.end.getTime());
        return new Stretch(joined.start, new Date(end));
    }
    return joined === undefined || !endsAfter(joined, after) ? next : joined;
}

/** Whether `stretch` is a stretch of time, and ends after `after`. */
function endsAfter(stretch: Stretch, after: Date): boolean {
    return stretch.start < stretch.end && stretch.end.getTime() > after.getTime();
}

/**
 * The runs of `parts` on the wall clock, from the first start of the week on, those that touch or
 * overlap joined, as the crate joins them: a text may name one run hundreds of times, and each is
 * placed through `Intl` on each day it starts on.
 *
 * @throws {ScheduleError} `always` where they hold every minute of the week.
 */
function runs(parts: readonly Part[]): Run[] {
    const sorted = parts.flatMap(spans).sort(([one], [other]) => one - other);
    const joined: [number, number][] = [];
    for (const [start, end] of sorted) {
        const last = joined.at(-1);
        if (last !== undefined && start <= last[1]) {
            last[1] = Math.max(last[1], end);
        } else {
            joined.push([start, end]);
        }
    }
    // The week is a circle: a run that goes on past Sunday's midnight takes in the runs it reaches
    // at the start of the next week.
    const last = joined.at(-1);
    while (last !== undefined && joined.length > 1) {
        const first = itemAt(joined, 0);
        if (last[1] < first[0] + WEEK) {
            break;
        }
        last[1] = Math.max(last[1], first[1] + WEEK);
        joined.shift();
    }
    if (joined.some(([start, end]) => end - start >= WEEK)) {
        throw new ScheduleError('always');
    }
    return joined.map(([start, end]) => ({ start, length: end - start }));
}
