// An instant every so many minutes, whatever a wall clock says.

import { LATEST_TIMESTAMP, secondInDate } from '@nightworksio/lunarlight-bytes';
import type { Clock } from '@nightworksio/lunarlight-clock';

import { ScheduleError } from './error.ts';

/** The most minutes between two instants of an {@link Interval}: those of 365 days. */
export const MOST_MINUTES = 525_600;

/**
 * An instant every so many minutes: each that is a whole number of them after 1 January 1970 at
 * midnight in UTC.
 *
 * The instants are counted from there and not from when a program started, so two processes name the
 * same ones. It is for what a cron expression cannot say, whose steps start over each hour, and it
 * reads no wall clock: a time of day is a `Schedule`'s.
 */
export class Interval {
    /** How many minutes are between two instants. */
    readonly minutes: number;

    /**
     * An instant every `minutes` minutes, a whole number from 1 to {@link MOST_MINUTES}.
     *
     * @throws {ScheduleError} `interval`, where it is none
     */
    constructor(minutes: number) {
        if (!Number.isInteger(minutes) || minutes < 1 || minutes > MOST_MINUTES) {
            throw new ScheduleError('interval');
        }
        this.minutes = minutes;
    }

    /** The first instant after `after`, or nothing past the last the crate holds, in the year 9999. */
    nextAfter(after: Date): Date | undefined {
        const every = this.minutes * 60;
        const next = (Math.floor(secondInDate(after) / every) + 1) * every;
        return next <= LATEST_TIMESTAMP ? new Date(next * 1000) : undefined;
    }

    /** The first instant after `clock`'s now. */
    next(clock: Clock): Date | undefined {
        return this.nextAfter(clock.now());
    }

    /** Every instant after `after`, in order. It ends only in the year 9999, so a caller bounds it. */
    *fires(after: Date): Generator<Date, void, undefined> {
        for (let at = this.nextAfter(after); at !== undefined; at = this.nextAfter(at)) {
            yield at;
        }
    }
}
