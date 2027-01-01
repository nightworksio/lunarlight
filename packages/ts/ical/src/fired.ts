// The instants a calendar's alarms fire at within a window, as the Rust crate fires them. Instants
// are seconds from 1970 here, and wall clocks the same as if they were UTC's.

import {
    asSecond,
    EARLIEST_TIMESTAMP,
    LATEST_TIMESTAMP,
    nanosAt,
    search,
} from '@nightworksio/lunarlight-shared';

import type { Alarm, Related } from './alarm.ts';
import { type IcalError, whole } from './error.ts';
import type { Event } from './event.ts';
import { Held, type Occurrence, Window, expand } from './expand.ts';
import type { Component } from './tree.ts';
import { Duration, held } from './value.ts';
import { DAY } from './walk.ts';
import { UTC, type Zone } from './zone.ts';

/** The most firings one answer lists, the earliest; past them it is cut short. */
export const MOST_FIRINGS = 10_000;

/**
 * The most instants one answer works out for its alarms, in the window or not, before it is cut
 * short: each alarm of each time of its events, and each repeat of one looked at. Each time may
 * have as many alarms as the file has components, and those that fire outside the window are
 * worked out all the same, so ten thousand times of fifty thousand alarms would be half a billion.
 */
export const MOST_FIRINGS_TRIED = 1_000_000;

/**
 * Three days, in seconds: past the most two offsets of a zone can differ by, so that a length of
 * days counted on a zone's clock is never further from the same length in seconds.
 */
const SLACK = 3 * DAY;

/** An instant an alarm fires at: which alarm of which event, for which time, and which repeat. */
export interface Firing {
    /** The instant it fires at. */
    readonly at: Date;
    /** The event whose alarm it is: the recurring one, or the override of the time it is set from. */
    readonly event: Event;
    /** The time of the event it is set from; nothing for an alarm set at a moment. */
    readonly occurrence: Occurrence | undefined;
    /** The alarm that fires. */
    readonly alarm: Alarm;
    /** Which of the event's alarms it is, from 0. */
    readonly index: number;
    /** Which repeat it is: 0 the first time the alarm fires. */
    readonly repeat: number;
}

/**
 * The instants a calendar's alarms fire at within a window, in order, and whether a bound cut it.
 * The alarms of an event that cannot be read are passed over, and {@link Alarms.unread} says why.
 */
export class Alarms {
    readonly fired: readonly Firing[];
    /**
     * Why each event that is passed over cannot be read, and on which line, in the order of the
     * file. None of its alarms is answered, one set at a moment neither.
     */
    readonly unread: readonly IcalError[];
    readonly cutShort: boolean;

    /** @internal */
    constructor(fired: readonly Firing[], unread: readonly IcalError[], cutShort: boolean) {
        this.fired = fired;
        this.unread = unread;
        this.cutShort = cutShort;
    }

    /**
     * The same, read strictly: refused where an event is passed over.
     *
     * @throws {IcalError} why the first event of the file that cannot be read is not
     */
    strict(): this {
        whole(this.unread);
        return this;
    }
}

/** A length's seconds, its days taken as 24 hours each, signed. */
function secondsOf(length: Duration): number {
    return (length.negative ? -1 : 1) * (length.days * DAY + length.seconds);
}

/**
 * The instant `times` times `length` after `base`: its days on `zone`'s clock and its seconds exact,
 * as RFC 5545 counts a length; nothing outside the instants the crate holds.
 */
function shifted(zone: Zone, base: number, length: Duration, times: number): number | undefined {
    const scale = length.negative ? -times : times;
    const days = length.days * scale;
    // A wall clock a zone has none for is no number, and no instant is read or held from it.
    const moved = days === 0 ? base : zone.instant(Number(zone.wall(base)) + days * DAY);
    return held(Number(moved) + length.seconds * scale);
}

/**
 * The earliest firings found so far, at most one past {@link MOST_FIRINGS}, by the instant each
 * fires at and then the order each was found in, which is the order of those at one instant: the
 * latest is let go once one past the most answered are held, as an expansion holds its
 * occurrences. The package exports it to its tests alone.
 */
export class Found {
    readonly #window: Window;
    /** The firings held, earliest first, each with the instant it fires at. */
    readonly #held: [number, Firing][] = [];
    /** How many instants were asked for: those worked out, and one past the most of them. */
    #tried = 0;
    /** Whether {@link MOST_FIRINGS_TRIED} were, after which none is. */
    spent = false;

    constructor(window: Window) {
        this.#window = window;
    }

    /** How many instants were asked for, so that a test can tell where the asking stopped. */
    get tried(): number {
        return this.#tried;
    }

    /** The firings held, earliest first. */
    get fired(): Firing[] {
        return this.#held.map(([, firing]) => firing);
    }

    /**
     * Counts one more instant to work out and says whether to: not past the most that are worked
     * out, which cuts the answer short. One asked for past them is counted too, so that the count
     * says where the asking stopped.
     */
    tries(): boolean {
        this.#tried += 1;
        if (this.#tried > MOST_FIRINGS_TRIED) {
            this.spent = true;
            return false;
        }
        return true;
    }

    /**
     * Each time `alarm`, the `index`th of `event`, fires within the window, from `first` on and
     * every repeat after it, on `zone`'s clock; the repeats before the window are counted past.
     * Repeats a length of seconds apart, or none, are each no earlier than the one before, so once
     * one is let go as no earlier than the latest held, so is every one after it, and none is
     * worked out.
     */
    repeats(
        event: Event,
        occurrence: Occurrence | undefined,
        [index, alarm]: readonly [number, Alarm],
        first: number,
        zone: Zone,
    ): void {
        const firing = { event, occurrence, alarm, index };
        const repeat = alarm.repeat();
        if (repeat === undefined) {
            if (this.tries()) {
                this.#keep(first, { ...firing, repeat: 0 });
            }
            return;
        }
        const [count, every] = repeat;
        const step = secondsOf(every);
        // The whole seconds from the first time it fires to the window.
        const gap = asSecond(this.#window.from) - first;
        let skipped = 0;
        if (step !== 0) {
            // Seconds are exact, so the first repeat in the window is known; days on a clock are a
            // day give or take its changes, so they are counted from three days before it.
            skipped = every.days === 0 ? Math.ceil(gap / step) : Math.floor((gap - SLACK) / step);
        }
        for (let each = Math.max(skipped, 0); each <= count; each += 1) {
            if (!this.tries()) {
                return;
            }
            const where = this.#keep(shifted(zone, first, every, each), {
                ...firing,
                repeat: each,
            });
            // Where every repeat is at the same instant, one before the window is all of them.
            if (
                where === 'past' ||
                (where === 'before' && step === 0) ||
                (where === 'after' && every.days === 0)
            ) {
                return;
            }
        }
    }

    /**
     * Holds the firing at `at` where it is in the window and among the earliest found, and says
     * where it is: `before` the window, `in` it, `past` its end, which every later one is too, or
     * `after` the latest held once one past the most are held, so that it is let go at once.
     */
    #keep(at: number | undefined, firing: Omit<Firing, 'at'>): 'before' | 'in' | 'past' | 'after' {
        if (at === undefined) {
            return 'past';
        }
        const nanos = nanosAt(at);
        if (nanos >= this.#window.until) {
            return 'past';
        }
        if (nanos < this.#window.from) {
            return 'before';
        }
        const held = this.#held;
        if (held.length > MOST_FIRINGS && at >= Number(held.at(-1)?.[0])) {
            return 'after';
        }
        // After every one held at or before it, so that those at one instant stay in the order
        // they were found in.
        const place = search(held.length, (each) => Number(held[each]?.[0]) <= at);
        held.splice(place, 0, [at, { ...firing, at: new Date(at * 1000) }]);
        if (held.length > MOST_FIRINGS + 1) {
            held.pop();
        }
        return 'in';
    }
}

/**
 * The instants the alarms of the events `calendar` holds fire at within `window`: the events are
 * expanded in the window widened by the furthest any alarm reaches either way, and three days more,
 * and each firing is kept where it is in the window. A cancelled event's alarms do not fire. They
 * are kept in `found`, which a test gives to read how many instants were asked for.
 */
export function fired(
    calendar: Component,
    window: Window,
    lookup: (name: string) => string | undefined,
    found: Found = new Found(window),
): Alarms {
    const events = new Held(calendar);
    const [back, ahead] = reaches(events.events());
    // Widened by whole seconds from the whole seconds of each bound, as the crate widens it.
    const [from, until] = [asSecond(window.from), asSecond(window.until)];
    const widened = new Window(
        nanosAt(Math.max(from - back - SLACK, EARLIEST_TIMESTAMP)),
        nanosAt(Math.min(until + ahead + SLACK, LATEST_TIMESTAMP)),
        window.floating,
    );
    const expansion = expand(calendar, widened, lookup, events);
    const apart = new Apart();
    for (const occurrence of expansion.occurrences) {
        const { event } = occurrence;
        if (event.status() !== 'CANCELLED' && !relative(occurrence, apart.of(event)[0], found)) {
            break;
        }
    }
    // An alarm at an instant fires from it alone, whatever the times of its event, so these are as
    // many as the alarms in the file, and only the repeats each looks at are tried.
    for (const event of events.events().filter((each) => each.status() !== 'CANCELLED')) {
        for (const [index, alarm, at] of apart.of(event)[1]) {
            found.repeats(event, undefined, [index, alarm], at, UTC);
        }
    }
    const all = found.fired;
    return new Alarms(
        all.slice(0, MOST_FIRINGS),
        expansion.unread,
        expansion.cutShort || all.length > MOST_FIRINGS || found.spent,
    );
}

/**
 * How far the alarms of `events` reach from the time each is relative to, in seconds: `back` to the
 * earliest an alarm fires before it, its repeats with it, and `ahead` to the latest one fires after
 * it.
 */
function reaches(events: readonly Event[]): [back: number, ahead: number] {
    let [back, ahead] = [0, 0];
    for (const alarm of events.flatMap((event) => event.alarms())) {
        const trigger = alarm.trigger();
        if ('offset' in trigger) {
            const offset = secondsOf(trigger.offset);
            const repeat = alarm.repeat();
            const reach = repeat === undefined ? 0 : repeat[0] * secondsOf(repeat[1]);
            back = Math.max(back, offset + reach);
            ahead = Math.max(ahead, -offset);
        }
    }
    return [back, ahead];
}

/** An alarm set from a time of its event: which of the event's it is, how far, and from which end. */
type FromTime = readonly [index: number, alarm: Alarm, offset: Duration, related: Related];

/** An alarm set at an instant: which of its event's it is, and the instant, in seconds from 1970. */
type AtMoment = readonly [index: number, alarm: Alarm, at: number];

/**
 * Each event's alarms, those set from a time of it apart from those set at an instant, taken apart
 * once for all the times of the event.
 *
 * An event may have ten thousand times and as many alarms as its file has components, and one set at
 * an instant fires whatever the times are. So each time looks at the first alone: to pass the others
 * over at each time would be work the instants tried do not count.
 */
class Apart {
    readonly #of = new Map<Event, readonly [readonly FromTime[], readonly AtMoment[]]>();

    /** The alarms of `event` set from a time of it, and those set at an instant. */
    of(event: Event): readonly [readonly FromTime[], readonly AtMoment[]] {
        let apart = this.#of.get(event);
        if (apart === undefined) {
            const fromTime: FromTime[] = [];
            const atMoment: AtMoment[] = [];
            for (const [index, alarm] of event.alarms().entries()) {
                const trigger = alarm.trigger();
                if ('offset' in trigger) {
                    fromTime.push([index, alarm, trigger.offset, trigger.related]);
                } else {
                    atMoment.push([index, alarm, trigger.at.getTime() / 1000]);
                }
            }
            apart = [fromTime, atMoment];
            this.#of.set(event, apart);
        }
        return apart;
    }
}

/**
 * Keeps in `found` the firings of `alarms`, those of the event of `occurrence` set from its start or
 * its end, and says whether `found` may try more: once it may not, no later occurrence is tried
 * either.
 */
function relative(occurrence: Occurrence, alarms: readonly FromTime[], found: Found): boolean {
    for (const [index, alarm, offset, related] of alarms) {
        if (!found.tries()) {
            return false;
        }
        const base = related === 'END' ? occurrence.ends : occurrence.starts;
        const zone = occurrence.zone();
        const first = shifted(zone, base.getTime() / 1000, offset, 1);
        if (first !== undefined) {
            found.repeats(occurrence.event, occurrence, [index, alarm], first, zone);
        }
    }
    return true;
}
