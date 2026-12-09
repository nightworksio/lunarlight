// A wall-clock minute in a zone as the one instant it stands for, and an instant as the minute it
// falls in, read through `Intl`'s time zone database.

import { FIRST_YEAR, LAST_YEAR, type Wall, fromSeconds, seconds } from './calendar.ts';

/**
 * The first whole minute and the last instant, in seconds from 1970, that the Rust crate's `jiff`
 * holds. Its first instant is a second before that minute, which no wall clock stands for: a wall
 * clock is a whole minute, and no zone's offset then is a whole minute and a second.
 */
const FIRST = -377_705_023_200;
const LAST = 253_402_207_200;

/** A day, in seconds: past any zone's offset, and the reach either side the offsets are read at. */
const DAY = 86_400;

/** A formatter for each zone, as making one costs more than using it. */
const FORMATTERS = new Map<string, Intl.DateTimeFormat>();

/**
 * The formatter that writes an instant on `zone`'s wall clock, to the second.
 *
 * @throws {RangeError} where `Intl` does not know the zone.
 */
export function formatter(zone: string): Intl.DateTimeFormat {
    let made = FORMATTERS.get(zone);
    if (made === undefined) {
        made = new Intl.DateTimeFormat('en-US', {
            timeZone: zone,
            hourCycle: 'h23',
            era: 'short',
            year: 'numeric',
            month: 'numeric',
            day: 'numeric',
            hour: 'numeric',
            minute: 'numeric',
            second: 'numeric',
        });
        FORMATTERS.set(zone, made);
    }
    return made;
}

/** The wall clock of `zone` at the second `instant`, as seconds from 1970 as if it were UTC's. */
function local(zone: string, instant: number): number {
    const parts: Record<string, string> = {};
    for (const { type, value } of formatter(zone).formatToParts(new Date(instant * 1000))) {
        parts[type] = value;
    }
    const written = Number(parts['year']);
    const year = parts['era'] === 'BC' ? 1 - written : written;
    const wall = {
        year,
        month: Number(parts['month']),
        day: Number(parts['day']),
        hour: Number(parts['hour']),
        minute: Number(parts['minute']),
    };
    return seconds(wall) + Number(parts['second']);
}

/** The offset of `zone` at the second `instant`, in seconds. */
function offset(zone: string, instant: number): number {
    return local(zone, instant) - instant;
}

/** The minute `at` falls in on `zone`'s wall clock. */
export function wallOf(zone: string, at: Date): Wall | undefined {
    return fromSeconds(local(zone, Math.floor(at.getTime() / 1000)));
}

/**
 * The instant `wall` stands for in `zone`, in seconds from 1970, or nothing outside what `jiff`
 * holds: a time the clocks skip happens at the instant they jump, and one they repeat the first
 * time it is reached.
 */
export function instant(zone: string, wall: Wall): number | undefined {
    if (wall.year < FIRST_YEAR || wall.year > LAST_YEAR) {
        return undefined;
    }
    const clock = seconds(wall);
    const before = offset(zone, clock - DAY);
    const after = offset(zone, clock + DAY);
    const candidates = [clock - before, clock - after].filter(
        (candidate) => offset(zone, candidate) === clock - candidate,
    );
    const found =
        candidates.length > 0
            ? Math.min(...candidates)
            : jump(zone, clock - after, clock - before, after);
    return found >= FIRST && found <= LAST ? found : undefined;
}

/**
 * The second the clocks jump over a skipped wall clock: the first from `low`, which is before the
 * jump, to `high`, which is after it, at which the offset is `after`.
 */
function jump(zone: string, low: number, high: number, after: number): number {
    let [early, late] = [low, high];
    while (late - early > 1) {
        const middle = Math.floor((early + late) / 2);
        if (offset(zone, middle) === after) {
            late = middle;
        } else {
            early = middle;
        }
    }
    return late;
}
