// The instants a calendar's alarms fire at within a window, as the Rust crate fires them. Instants
// are seconds from 1970 here, and wall clocks the same as if they were UTC's.

import type { Alarm } from './alarm.ts';
import type { Event } from './event.ts';
import { type Occurrence, Window, expand } from './expand.ts';
import type { Component } from './tree.ts';
import { Duration } from './value.ts';
import { DAY } from './walk.ts';
import { UTC, type Zone } from './zone.ts';

/** The most firings one answer lists; past them it is cut short. */
export const MOST_FIRINGS = 10_000;

/**
 * Three days, in seconds: past the most two offsets of a zone can differ by, so that a length of
 * days counted on a zone's clock is never further from the same length in seconds.
 */
const SLACK = 3 * DAY;

/** The first and the last instant the Rust crate's `jiff` holds, in seconds from 1970. */
const FIRST_INSTANT = -377_705_023_201;
const LAST_INSTANT = 253_402_207_200;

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

/** The instants a calendar's alarms fire at within a window, in order, and whether a bound cut it. */
export interface Alarms {
    readonly fired: readonly Firing[];
    readonly cutShort: boolean;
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
    const sign = length.negative ? -1 : 1;
    const days = length.days * times * sign;
    // A wall clock a zone has none for is no number, and no instant is read from it.
    const moved = days === 0 ? base : zone.instant(Number(zone.wall(base)) + days * DAY);
    const at = moved === undefined ? Number.NaN : moved + length.seconds * times * sign;
    return at >= FIRST_INSTANT && at <= LAST_INSTANT ? at : undefined;
}

/** The firings found so far, at most one past {@link MOST_FIRINGS}. */
class Found {
    readonly #from: number;
    readonly #until: number;
    readonly fired: [number, Firing][] = [];

    constructor(window: Window) {
        this.#from = window.from.getTime() / 1000;
        this.#until = window.until.getTime() / 1000;
    }

    /**
     * Each time `alarm`, the `index`th of `event`, fires within the window, from `first` on and
     * every repeat after it, on `zone`'s clock; the repeats before the window are counted past.
     */
    repeats(
        event: Event,
        occurrence: Occurrence | undefined,
        [index, alarm]: readonly [number, Alarm],
        first: number,
        zone: Zone,
    ): void {
        const [count, every] = alarm.repeat() ?? [0, new Duration(false, 0, 0)];
        const step = secondsOf(every);
        const behind = this.#from - first;
        let skipped = 0;
        if (step !== 0) {
            // Seconds are exact; days on a clock are a day give or take its changes.
            skipped =
                every.days === 0 ? Math.ceil(behind / step) : Math.floor((behind - SLACK) / step);
        }
        for (let repeat = Math.max(skipped, 0); repeat <= count; repeat += 1) {
            if (this.fired.length > MOST_FIRINGS) {
                return;
            }
            const at = shifted(zone, first, every, repeat);
            if (at === undefined || at >= this.#until) {
                return;
            }
            if (at >= this.#from) {
                const moment = new Date(at * 1000);
                this.fired.push([at, { at: moment, event, occurrence, alarm, index, repeat }]);
            } else if (step === 0) {
                // Every repeat is at the same instant, before the window.
                return;
            }
        }
    }
}

/**
 * The instants the alarms of the events `calendar` holds fire at within `window`: the events are
 * expanded in the window widened by the furthest any alarm reaches either way, and three days more,
 * and each firing is kept where it is in the window. A cancelled event's alarms do not fire.
 */
export function fired(
    calendar: Component,
    events: readonly Event[],
    window: Window,
    lookup: (name: string) => string | undefined,
): Alarms {
    let [back, ahead] = [0, 0];
    for (const alarm of events.flatMap((event) => event.alarms())) {
        const trigger = alarm.trigger();
        if ('offset' in trigger) {
            const offset = secondsOf(trigger.offset);
            const [count, every] = alarm.repeat() ?? [0, new Duration(false, 0, 0)];
            back = Math.max(back, offset + count * secondsOf(every));
            ahead = Math.max(ahead, -offset);
        }
    }
    const [from, until] = [window.from.getTime() / 1000, window.until.getTime() / 1000];
    const widened = new Window(
        new Date(Math.max(from - back - SLACK, FIRST_INSTANT) * 1000),
        new Date(Math.min(until + ahead + SLACK, LAST_INSTANT) * 1000),
        window.floating,
    );
    const expansion = expand(calendar, widened, lookup);
    const found = new Found(window);
    for (const occurrence of expansion.occurrences) {
        const event = occurrence.event;
        if (event.status() === 'CANCELLED') {
            continue;
        }
        event.alarms().forEach((alarm, index) => {
            const trigger = alarm.trigger();
            if ('offset' in trigger) {
                const base = trigger.related === 'END' ? occurrence.ends : occurrence.starts;
                const zone = occurrence.zone();
                const first = shifted(zone, base.getTime() / 1000, trigger.offset, 1);
                if (first !== undefined) {
                    found.repeats(event, occurrence, [index, alarm], first, zone);
                }
            }
        });
    }
    for (const event of events.filter((each) => each.status() !== 'CANCELLED')) {
        event.alarms().forEach((alarm, index) => {
            const trigger = alarm.trigger();
            if ('at' in trigger) {
                found.repeats(event, undefined, [index, alarm], trigger.at.getTime() / 1000, UTC);
            }
        });
    }
    const all = found.fired
        .map((each, order) => [each, order] as const)
        .sort((a, b) => a[0][0] - b[0][0] || a[1] - b[1])
        .map(([each]) => each[1]);
    return {
        fired: all.slice(0, MOST_FIRINGS),
        cutShort: expansion.cutShort || all.length > MOST_FIRINGS,
    };
}
