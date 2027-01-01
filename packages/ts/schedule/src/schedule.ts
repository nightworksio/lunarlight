// When a schedule fires, read on the wall clock of a zone.

import type { Clock } from '@nightworksio/lunarlight-clock';

import { fromSeconds, seconds } from './calendar.ts';
import type { Cron } from './cron.ts';
import { formatter, instant, wallOf } from './zone.ts';

/**
 * A {@link Cron} read in a zone, by its name in the IANA time zone database: the instants it fires
 * at.
 *
 * The zone is carried with the expression, so nothing can ask when a job runs without saying whose
 * clock it runs by. A minute the clocks skip fires at the instant they jump, once however many such
 * minutes the expression names, and a minute they repeat fires the first time it is reached, as the
 * Rust crate answers both.
 */
export class Schedule {
    readonly cron: Cron;
    readonly zone: string;

    /** `cron` read on `zone`'s wall clock. It throws the `RangeError` of a zone `Intl` does not know. */
    constructor(cron: Cron, zone: string) {
        formatter(zone);
        this.cron = cron;
        this.zone = zone;
    }

    /** The first instant it fires at after `after`, or nothing before the end of the year 9999. */
    nextAfter(after: Date): Date | undefined {
        let from = wallOf(this.zone, after);
        while (from !== undefined) {
            const wall = this.cron.nextWall(from);
            if (wall === undefined) {
                return undefined;
            }
            const at = instant(this.zone, wall, 'jump');
            // A minute reached no later than `after` is passed over: the one `after` falls in, and a
            // minute the clocks repeat, which is reached first before `after` where `after` is in
            // its second pass, and does not fire again. So is one that begins at no instant: the one
            // the first instant there is falls in, and each past the last, which are fewer than the
            // minutes of two days.
            if (at !== undefined && at * 1000 > after.getTime()) {
                return new Date(at * 1000);
            }
            from = fromSeconds(seconds(wall) + 60);
        }
        return undefined;
    }

    /** The first instant it fires at after `clock`'s now. */
    next(clock: Clock): Date | undefined {
        return this.nextAfter(clock.now());
    }

    /**
     * Every instant it fires at after `after`, in order. It ends only at the end of the year 9999,
     * so a caller bounds it.
     */
    *fires(after: Date): Generator<Date, void, undefined> {
        for (let at = this.nextAfter(after); at !== undefined; at = this.nextAfter(at)) {
            yield at;
        }
    }
}
