// A wall-clock time in a zone as the one instant it stands for, and an instant as the time it
// falls in, read through `Intl`'s time zone database.
//
// Twice a year in many zones a wall clock does not name one instant. A time the clocks repeat
// happens the first time it is reached, whoever asks. A time the clocks skip is read as a `Gap`
// says. The conversion is left to the zone's rules as the time zone database writes them, never to
// arithmetic on an offset, which would be an hour wrong for half of every year.

import {
    EARLIEST_TIMESTAMP,
    LATEST_TIMESTAMP,
    secondInDate,
    smallest,
} from '@nightworksio/lunarlight-shared';

import { FIRST_YEAR, LAST_YEAR, type Wall, fromSeconds, real, seconds } from './calendar.ts';

/**
 * What a wall-clock time the clocks skip stands for, as the Rust crate's `Gap` names it:
 *
 * - `jump`, the instant the clocks jump over it, once however many skipped times are asked for: a
 *   job set for half past two on the night the clocks go from two to three runs at three. Every
 *   schedule and window of this package reads its times so.
 * - `shift`, the time read with the offset from before the gap, so it moves on by the gap's length:
 *   half past two is half past three. RFC 5545 places a calendar's times so (its section 3.3.5).
 */
export type Gap = 'jump' | 'shift';

/** A day, in seconds: past any zone's offset, and the reach either side the offsets are read at. */
const DAY = 86_400;

/**
 * A formatter for each zone, as making one costs more than using it. It is kept under the zone's
 * own name as `Intl` gives it, not as it was spelled: `Intl` takes a zone in any case, and a name
 * from a request would otherwise keep a formatter for every spelling. So the map holds no more than
 * the zones there are.
 */
const FORMATTERS = new Map<string, Intl.DateTimeFormat>();

/**
 * The formatter that writes an instant on `zone`'s wall clock, to the second.
 *
 * @throws {RangeError} where `Intl` does not know the zone.
 */
export function formatter(zone: string): Intl.DateTimeFormat {
    const known = FORMATTERS.get(zone);
    if (known !== undefined) {
        return known;
    }
    const made = new Intl.DateTimeFormat('en-US', {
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
    const named = made.resolvedOptions().timeZone;
    const kept = FORMATTERS.get(named) ?? made;
    FORMATTERS.set(named, kept);
    return kept;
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

/** The second `at` falls in on `zone`'s wall clock, or nothing outside the years it is read in. */
export function wallOf(zone: string, at: Date): Wall | undefined {
    return fromSeconds(local(zone, secondInDate(at)));
}

/**
 * The instant `wall` stands for in `zone`, in seconds from 1970, a time the clocks skip read as
 * `gap` says, or nothing outside what `jiff` holds.
 *
 * @throws {RangeError} where `wall` is no time the calendar has, as its year aside, and where `Intl`
 * does not know the zone.
 */
export function instant(zone: string, wall: Wall, gap: Gap): number | undefined {
    if (wall.year < FIRST_YEAR || wall.year > LAST_YEAR) {
        return undefined;
    }
    if (!real(wall)) {
        const written = [wall.year, wall.month, wall.day, wall.hour, wall.minute, wall.second ?? 0];
        throw new RangeError(`${written.map(String).join(' ')} is no time on a wall clock`);
    }
    const clock = seconds(wall);
    const before = offset(zone, clock - DAY);
    const after = offset(zone, clock + DAY);
    const candidates = [clock - before, clock - after].filter(
        (candidate) => offset(zone, candidate) === clock - candidate,
    );
    const found =
        candidates.length > 0
            ? smallest(candidates)
            : skipped(zone, clock, jump(zone, clock - after, clock - before, after), gap);
    return found >= EARLIEST_TIMESTAMP && found <= LATEST_TIMESTAMP ? found : undefined;
}

/**
 * What the skipped wall clock `clock` stands for, the clocks jumping over it at `jumped`: the jump,
 * or the clock read with the offset from the second before it.
 */
function skipped(zone: string, clock: number, jumped: number, gap: Gap): number {
    return gap === 'jump' ? jumped : clock - offset(zone, jumped - 1);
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
