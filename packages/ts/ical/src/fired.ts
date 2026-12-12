// The instants a calendar's alarms fire at within a window, as the Rust crate fires them. Instants
// are seconds from 1970 here, and wall clocks the same as if they were UTC's.

import { EARLIEST_TIMESTAMP, LATEST_TIMESTAMP } from '@nightworksio/lunarlight-bytes';

import type { Alarm } from './alarm.ts';
import type { Event } from './event.ts';
import { type Occurrence, Window, expand } from './expand.ts';
import { nanosAt, wholeSecondOf } from './instant.ts';
import type { Component } from './tree.ts';
import { Duration, held } from './value.ts';
import { DAY } from './walk.ts';
import { UTC, type Zone } from './zone.ts';

/** The most firings one answer lists; past them it is cut short. */
export const MOST_FIRINGS = 10_000;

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

/** The instants a calendar's alarms fire at within a window, in order, and whether a bound cut it. */
export interface Alarms {
    readonly fired: readonly Firing[];
    readonly cutShort: boolean;
}

/** The repeat of an alarm that says none: it fires once. */
// Stryker disable next-line BooleanLiteral: a length of nothing is never negative.
const ONCE: readonly [number, Duration] = [0, new Duration(false, 0, 0)];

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

/** The firings found so far, at most one past {@link MOST_FIRINGS}. */
class Found {
    readonly #window: Window;
    readonly fired: [number, Firing][] = [];

    constructor(window: Window) {
        this.#window = window;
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
        const [count, every] = alarm.repeat() ?? ONCE;
        const step = secondsOf(every);
        // The whole seconds from the first time it fires to the window.
        const gap = wholeSecondOf(this.#window.from) - first;
        let skipped = 0;
        if (step !== 0) {
            // Seconds are exact, so the first repeat in the window is known; days on a clock are a
            // day give or take its changes, so they are counted from three days before it.
            // Stryker disable next-line ConditionalExpression: counted from three days before, more repeats before the window are walked past, to the same answer.
            skipped = every.days === 0 ? Math.ceil(gap / step) : Math.floor((gap - SLACK) / step);
        }
        for (let repeat = Math.max(skipped, 0); repeat <= count; repeat += 1) {
            if (this.fired.length > MOST_FIRINGS) {
                return;
            }
            const at = shifted(zone, first, every, repeat);
            if (at === undefined || nanosAt(at) >= this.#window.until) {
                return;
            }
            if (nanosAt(at) >= this.#window.from) {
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
            const [count, every] = alarm.repeat() ?? ONCE;
            back = Math.max(back, offset + count * secondsOf(every));
            ahead = Math.max(ahead, -offset);
        }
    }
    // Widened by whole seconds from the whole seconds of each bound, as the crate widens it.
    const [from, until] = [wholeSecondOf(window.from), wholeSecondOf(window.until)];
    const widened = new Window(
        nanosAt(Math.max(from - back - SLACK, EARLIEST_TIMESTAMP)),
        nanosAt(Math.min(until + ahead + SLACK, LATEST_TIMESTAMP)),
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
    // The sort is stable: firings at the same instant stay in the order they were found.
    const all = found.fired.sort((a, b) => a[0] - b[0]).map(([, each]) => each);
    return {
        fired: all.slice(0, MOST_FIRINGS),
        cutShort: expansion.cutShort || all.length > MOST_FIRINGS,
    };
}
