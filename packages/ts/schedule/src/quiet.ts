// The hours someone does not want to be woken in.

import { byteLength, cut } from '@nightworksio/lunarlight-bytes';
import type { Clock } from '@nightworksio/lunarlight-clock';

import { at, fromSeconds, seconds } from './calendar.ts';
import { MOST_BYTES } from './cron.ts';
import { ScheduleError } from './error.ts';
import { formatter, instant, wallOf } from './zone.ts';

/** The minutes in a day. */
export const DAY = 1440;

/**
 * How many days on from the day an instant falls on a stretch is looked for, as the crate's
 * `tables.json` holds it: two. The next day's stretch ends after the instant, unless the clocks skip
 * it whole, or the instant is in a stretch of the clock lived twice whose first time took the next
 * day's stretch with it; either way the day after that has one. No zone of the time zone database
 * skips or repeats more than a day, as Samoa skipped 30 December 2011 and Alaska lived a day of
 * October 1867 twice, and none changes its clocks twice within six days, so that day is never
 * skipped as well.
 */
export const DAYS_AHEAD = 2;

/** One stretch of a {@link Quiet} window: from its start, which it holds, to its end, which it does not. */
export class Stretch {
    readonly start: Date;
    readonly end: Date;

    constructor(start: Date, end: Date) {
        this.start = start;
        this.end = end;
    }

    /** Whether `moment` is inside it. */
    holds(moment: Date): boolean {
        return this.start.getTime() <= moment.getTime() && moment.getTime() < this.end.getTime();
    }
}

/**
 * A window someone asked not to be disturbed in: from one time of day to another, every day, read
 * in their zone, as the Rust crate reads it.
 *
 * A window whose end is before its start crosses midnight: `22:00-07:00` is late evening and early
 * morning, one stretch and not two. Whether something is urgent enough to go anyway is the
 * caller's answer, so a quiet hour never swallows an emergency.
 */
export class Quiet {
    /** When it starts, in minutes from midnight. */
    readonly from: number;
    /** When it ends, in minutes from midnight. */
    readonly to: number;
    /** The zone the two times of day are read in. */
    readonly zone: string;

    private constructor(from: number, to: number, zone: string) {
        this.from = from;
        this.to = to;
        this.zone = zone;
    }

    /**
     * The window `text` describes, as `HH:MM-HH:MM`, read in `zone`. An hour may be one digit; a
     * minute is two. A window that cannot be read is no window rather than a guess.
     *
     * @throws {ScheduleError} why it is no window.
     */
    static parse(text: string, zone: string): Quiet {
        if (byteLength(text) > MOST_BYTES) {
            throw new ScheduleError('too_long');
        }
        formatter(zone);
        const [from, to] = hours(text);
        return new Quiet(from, to, zone);
    }

    /**
     * The first stretch of the window that ends after `after`: the one `after` is inside, or else
     * the next. Nothing where there is none before the end of the year 9999. A time of day the
     * clocks skip happens at the instant they jump, and one they repeat the first time it is
     * reached; a stretch wholly inside a skipped stretch of the clock is passed over.
     */
    stretch(after: Date): Stretch | undefined {
        const today = wallOf(this.zone, after);
        // The window is as long on the wall clock every day: from its start to its end, past
        // midnight where the end is before the start.
        const length = (this.to + DAY - this.from) % DAY;
        for (let count = -1; today !== undefined && count <= DAYS_AHEAD; count += 1) {
            const day = fromSeconds(seconds(at(today, 0)) + count * 86_400);
            const begins = day === undefined ? undefined : at(day, this.from);
            const ends =
                begins === undefined ? undefined : fromSeconds(seconds(begins) + length * 60);
            const start = begins === undefined ? undefined : instant(this.zone, begins, 'jump');
            const finish = ends === undefined ? undefined : instant(this.zone, ends, 'jump');
            if (
                start !== undefined &&
                finish !== undefined &&
                finish * 1000 > after.getTime() &&
                start < finish
            ) {
                return new Stretch(new Date(start * 1000), new Date(finish * 1000));
            }
        }
        return undefined;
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

    /** The window as it is read, `HH:MM-HH:MM`. */
    toString(): string {
        return `${clock(this.from)}-${clock(this.to)}`;
    }
}

/** `minute` minutes past midnight as a clock shows it, `HH:MM`. */
export function clock(minute: number): string {
    return `${String(Math.floor(minute / 60)).padStart(2, '0')}:${String(minute % 60).padStart(2, '0')}`;
}

/**
 * The two times of day `text` writes as `HH:MM-HH:MM`, in minutes from midnight.
 *
 * @throws {ScheduleError} `window` where it is not two times joined by `-`, `time` where a time has
 * an hour past 23 or a minute past 59, and `no_width` where they are the same minute.
 */
export function hours(text: string): readonly [number, number] {
    const ends = cut(text, '-');
    if (ends === undefined) {
        throw new ScheduleError('window');
    }
    const from = minuteOfDay(ends[0]);
    const to = minuteOfDay(ends[1]);
    if (from === to) {
        throw new ScheduleError('no_width');
    }
    return [from, to];
}

/** The minute of the day `text` names, as `H:MM` or `HH:MM` with spaces and tabs around it. */
function minuteOfDay(text: string): number {
    const time = /^[ \t]*(\d{1,2}):(\d{2})[ \t]*$/.exec(text);
    if (time === null) {
        throw new ScheduleError('window');
    }
    const [hour, minute] = [Number(time[1]), Number(time[2])];
    if (hour > 23 || minute > 59) {
        throw new ScheduleError('time');
    }
    return hour * 60 + minute;
}
