// The times a calendar's events happen within a window, as the Rust crate expands them: each
// recurrence on the wall clock of its start, its exceptions and overrides applied, within a bound
// of work. Instants are seconds from 1970 here, and wall clocks the same as if they were UTC's.

import { IcalError } from './error.ts';
import { EVENT, Event, type Rdate } from './event.ts';
import type { Rule } from './rule.ts';
import type { Component } from './tree.ts';
import { Duration, When, wallParts, wallSeconds } from './value.ts';
import { DAY, walk } from './walk.ts';
import { UTC, type Zone, Zones, database, held } from './zone.ts';

/** The most occurrences one expansion answers; past them it is cut short. */
export const MOST_OCCURRENCES = 10_000;

/**
 * The stretch of time occurrences are asked for, from `from` up to but not including `until`, and
 * the zone a day and a time with none are read in, by its IANA name: UTC unless it is given.
 */
export class Window {
    readonly from: Date;
    readonly until: Date;
    readonly floating: string;

    constructor(from: Date, until: Date, floating = 'UTC') {
        this.from = from;
        this.until = until;
        this.floating = floating;
    }

    /** Whether something from `start` to `end`, in seconds, is in it at all. */
    holds(start: number, end: number): boolean {
        const [from, until] = [this.from.getTime() / 1000, this.until.getTime() / 1000];
        return start < until && (end > from || (end === start && start >= from));
    }
}

/** A time an event happens: when it starts and ends, in the form of its event's start. */
export class Occurrence {
    /** The event it is of: the recurring one, or the override that replaces this time of it. */
    readonly event: Event;
    /** When it starts, on its zone's clock as it is: a time the clocks skip moved on by the gap. */
    readonly start: When;
    /** When it ends, in the same form, before which it lasts. */
    readonly end: When;
    /** The instant it starts. */
    readonly starts: Date;
    /** The instant it ends. */
    readonly ends: Date;
    /** Which time of a recurring event it is; nothing for one that does not recur. */
    readonly recurrenceId: When | undefined;
    readonly #zone: Zone;

    /** @internal */
    constructor(
        event: Event,
        [start, end]: readonly [When, When],
        [starts, ends]: readonly [number, number],
        recurrenceId: When | undefined,
        zone: Zone,
    ) {
        this.event = event;
        this.start = start;
        this.end = end;
        this.starts = new Date(starts * 1000);
        this.ends = new Date(ends * 1000);
        this.recurrenceId = recurrenceId;
        this.#zone = zone;
    }

    /**
     * The zone its times are read in, whose clock an alarm's length of days is counted on.
     *
     * @internal
     */
    zone(): Zone {
        return this.#zone;
    }
}

/** The occurrences within a window, in the order they start, and whether a bound cut them short. */
export interface Expansion {
    readonly occurrences: readonly Occurrence[];
    readonly cutShort: boolean;
}

/** How long each time of an event lasts: days on the wall clock then seconds, or exact seconds. */
type Length = { readonly days: number; readonly seconds: number } | { readonly exact: number };

/** The most whole days a length may take. */
function daysOf(length: Length): number {
    const [days, seconds] = 'exact' in length ? [0, length.exact] : [length.days, length.seconds];
    return days + Math.ceil(seconds / DAY) + 1;
}

/** A length as `duration` writes it, either way. */
function nominal(duration: Duration): Length {
    const sign = duration.negative ? -1 : 1;
    return { days: sign * duration.days, seconds: sign * duration.seconds };
}

/** The zone a time is read by, and the form it is written in. */
interface Frame {
    readonly zone: Zone;
    readonly name: string | undefined;
    readonly date: boolean;
    readonly utc: boolean;
}

/** `at` as `frame` writes a time, or nothing outside the years a time holds. */
function form(frame: Frame, at: number): When | undefined {
    try {
        if (frame.utc) {
            return When.utc(new Date(at * 1000));
        }
        const wall = frame.zone.wall(at);
        if (wall === undefined) {
            return undefined;
        }
        const [year, month, day, hour, minute, second] = wallParts(wall);
        if (frame.date) {
            return When.date(year, month, day);
        }
        return frame.name === undefined
            ? When.floating(year, month, day, hour, minute, second)
            : When.zoned(year, month, day, hour, minute, second, frame.name);
    } catch {
        return undefined;
    }
}

/** An override of a time and every later one: the time, how far it moves them, for how long, how, as which event. */
type Future = readonly [number, number, Length, Frame, Event];

/** An expansion under way. */
class Expanding {
    readonly #window: Window;
    readonly #zones: Zones;
    readonly #floating: Zone;
    readonly found: [number, number, Occurrence][] = [];
    cutShort = false;

    constructor(window: Window, zones: Zones) {
        this.#window = window;
        this.#zones = zones;
        this.#floating = database(window.floating);
    }

    /** The zone `name` names, refused on the line of `component` that names it. */
    #zone(component: Component, name: string): Zone {
        const zone = this.#zones.get(name);
        if (zone === undefined) {
            const line = component
                .properties()
                .find((property) => property.findParam('TZID')?.value() === name)
                ?.line();
            throw new IcalError('zone', line);
        }
        return zone;
    }

    /** The frame `start` is read in. */
    frame(component: Component, start: When): Frame {
        const name = start.zone();
        if (start.form === 'zoned' && name !== undefined) {
            return { zone: this.#zone(component, name), name, date: false, utc: false };
        }
        const utc = start.form === 'utc';
        return {
            zone: utc ? UTC : this.#floating,
            name: undefined,
            date: start.form === 'date',
            utc,
        };
    }

    /** The instant `when` stands for, a time with no zone read by `frame`. */
    place(component: Component, when: When, frame: Frame): number | undefined {
        const name = when.zone();
        if (when.form === 'utc') {
            return held(wallSeconds(when));
        }
        if (when.form === 'zoned' && name !== undefined) {
            return this.#zone(component, name).instant(wallSeconds(when));
        }
        return frame.zone.instant(wallSeconds(when));
    }

    /** How long each time of `event` lasts, never less than nothing. */
    length(component: Component, event: Event, frame: Frame): Length {
        const start = event.start();
        const end = event.end();
        const duration = event.duration();
        let length: Length = { exact: 0 };
        if (start !== undefined && end !== undefined && start.form === 'date') {
            length = {
                days: Math.floor((wallSeconds(end) - wallSeconds(start)) / DAY),
                seconds: 0,
            };
        } else if (start !== undefined && end !== undefined) {
            const [starts, ends] = [
                this.place(component, start, frame),
                this.place(component, end, frame),
            ];
            length = { exact: starts === undefined || ends === undefined ? 0 : ends - starts };
        } else if (start !== undefined && duration !== undefined) {
            length = nominal(duration);
        } else if (start?.form === 'date') {
            length = { days: 1, seconds: 0 };
        }
        return 'exact' in length
            ? { exact: Math.max(0, length.exact) }
            : { days: Math.max(0, length.days), seconds: Math.max(0, length.seconds) };
    }

    /** The occurrence of `event` from `starts` lasting `length` in `frame`, the time `id` of its recurrence. */
    static occurrence(
        event: Event,
        frame: Frame,
        starts: number,
        length: Length,
        id?: When,
    ): [number, number, Occurrence] | undefined {
        let ends: number | undefined = undefined;
        if ('exact' in length) {
            ends = held(starts + length.exact);
        } else {
            const wall = frame.zone.wall(starts);
            const later =
                wall === undefined ? undefined : frame.zone.instant(wall + length.days * DAY);
            ends = later === undefined ? undefined : held(later + length.seconds);
        }
        const start = form(frame, starts);
        const end = ends === undefined ? undefined : form(frame, ends);
        return start === undefined || end === undefined || ends === undefined
            ? undefined
            : [starts, ends, new Occurrence(event, [start, end], [starts, ends], id, frame.zone)];
    }

    /** Answers `occurrence` where it is in the window. */
    keep(occurrence: [number, number, Occurrence] | undefined): void {
        if (occurrence !== undefined && this.#window.holds(occurrence[0], occurrence[1])) {
            this.found.push(occurrence);
        }
    }

    /** The one time of an event that does not recur, or of an override. */
    single(component: Component, event: Event, master?: Frame): void {
        const id = event.recurrenceId()?.[0];
        const start = event.start() ?? id;
        if (start === undefined) {
            return;
        }
        const frame = this.frame(component, start);
        const length = this.length(component, event, frame);
        const readBy = master ?? frame;
        const starts = this.place(component, start, readBy);
        if (starts === undefined) {
            return;
        }
        const idAt = id === undefined ? undefined : this.place(component, id, readBy);
        const idForm = idAt === undefined ? undefined : form(readBy, idAt);
        this.keep(Expanding.occurrence(event, frame, starts, length, idForm));
    }

    /** Answers each override, and says the times it replaces and those it moves with the later ones. */
    #overrides(
        overrides: readonly (readonly [Component, Event])[],
        frame: Frame,
    ): [number[], Future[]] {
        const replaced: number[] = [];
        const futures: Future[] = [];
        for (const [component, each] of overrides) {
            const [id, range] = each.recurrenceId() ?? [undefined, undefined];
            const at = id === undefined ? undefined : this.place(component, id, frame);
            if (id === undefined || at === undefined) {
                continue;
            }
            replaced.push(at);
            if (range === 'THISANDFUTURE') {
                const start = each.start() ?? id;
                const own = this.frame(component, start);
                const starts = this.place(component, start, own);
                futures.push([
                    at,
                    starts === undefined ? 0 : starts - at,
                    this.length(component, each, own),
                    own,
                    each,
                ]);
            }
            this.single(component, each, frame);
        }
        return [replaced, futures];
    }

    /** Every time of a recurring `event` in the window, less its exceptions, its overrides applied. */
    recurring(
        component: Component,
        event: Event,
        overrides: readonly (readonly [Component, Event])[],
    ): void {
        const start = event.start();
        if (start === undefined) {
            return;
        }
        if (event.rules().length === 0 && event.rdates().length === 0) {
            for (const [each, override] of overrides) {
                this.single(each, override);
            }
            this.single(component, event);
            return;
        }
        const frame = this.frame(component, start);
        const length = this.length(component, event, frame);
        const [replaced, futures] = this.#overrides(overrides, frame);
        futures.sort((a, b) => a[0] - b[0]);
        const byDays = (at: Date): number => Math.floor(at.getTime() / 1000 / DAY);
        const longest = Math.max(daysOf(length), ...futures.map((future) => daysOf(future[2])));
        const later = Math.max(0, ...futures.map((future) => future[1]));
        const earlier = Math.min(0, ...futures.map((future) => future[1]));
        const lastDay = byDays(this.#window.until) + 3 - Math.floor(earlier / DAY);
        const skipTo = byDays(this.#window.from) - 3 - longest - Math.ceil(later / DAY);
        const times: [number, Length | undefined][] = [];
        const first = this.place(component, start, frame);
        if (first !== undefined) {
            times.push([first, undefined]);
        }
        for (const rule of event.rules()) {
            for (const wall of this.#walk(
                component,
                rule,
                wallSeconds(start),
                frame,
                skipTo,
                lastDay,
            )) {
                const at = frame.zone.instant(wall);
                if (at !== undefined) {
                    times.push([at, undefined]);
                }
            }
        }
        for (const rdate of event.rdates()) {
            const at = this.place(component, rdate instanceof When ? rdate : rdate.start, frame);
            if (at !== undefined) {
                times.push([at, this.#own(component, rdate, at, frame)]);
            }
        }
        const excluded = new Set(
            event.exdates().map((exdate) => this.place(component, exdate, frame)),
        );
        times.sort((a, b) => a[0] - b[0]);
        for (const [at, own] of times.filter(
            (each, index) => index === 0 || times[index - 1]?.[0] !== each[0],
        )) {
            if (excluded.has(at) || replaced.includes(at)) {
                continue;
            }
            const id = form(frame, at);
            const mover = futures.filter((future) => future[0] < at).at(-1);
            if (mover === undefined) {
                this.keep(Expanding.occurrence(event, frame, at, own ?? length, id));
                continue;
            }
            // A time moved past the instants there are is none.
            const moved = held(at + mover[1]);
            if (moved !== undefined) {
                this.keep(Expanding.occurrence(mover[4], mover[3], moved, mover[2], id));
            }
        }
    }

    /** The length of its own an `RDATE` period gives the time at `at`. */
    #own(component: Component, rdate: Rdate, at: number, frame: Frame): Length | undefined {
        if (rdate instanceof When) {
            return undefined;
        }
        if (rdate.end !== undefined) {
            const end = this.place(component, rdate.end, frame);
            return end === undefined ? undefined : { exact: Math.max(0, end - at) };
        }
        return rdate.duration === undefined ? undefined : nominal(rdate.duration);
    }

    /** The wall clocks `rule` names from `start`. */
    #walk(
        component: Component,
        rule: Rule,
        start: number,
        frame: Frame,
        skipTo: number,
        lastDay: number,
    ): number[] {
        const until = rule.until;
        const untilAt = until?.form === 'utc' ? this.place(component, until, frame) : undefined;
        const untilWall = until === undefined ? undefined : wallSeconds(until);
        const pastUntil = (wall: number): boolean => {
            if (untilAt !== undefined) {
                const at = frame.zone.instant(wall);
                return at !== undefined && at > untilAt;
            }
            if (untilWall === undefined) {
                return false;
            }
            return until?.form === 'date'
                ? Math.floor(wall / DAY) > Math.floor(untilWall / DAY)
                : wall > untilWall;
        };
        const walked = walk(rule, start, { lastDay, skipTo, pastUntil });
        this.cutShort ||= walked.cutShort;
        return walked.times;
    }
}

/** The occurrences of the events `calendar` holds within `window`. */
export function expand(
    calendar: Component,
    window: Window,
    lookup: (name: string) => string | undefined,
): Expansion {
    const events: [Component, Event][] = calendar
        .components()
        .filter((component) => component.name() === EVENT)
        .map((component) => [component, Event.read(component)]);
    const byDays = (at: Date): number => Math.floor(at.getTime() / 1000 / DAY);
    const starts = events.flatMap(([, event]) => {
        const start = event.start();
        return start === undefined ? [] : [Math.floor(wallSeconds(start) / DAY)];
    });
    const earliest = Math.min(byDays(window.from), ...starts) - 2;
    const zones = new Zones(calendar, lookup, earliest, byDays(window.until) + 3);
    const expanding = new Expanding(window, zones);
    events.forEach(([component, event], index) => {
        if (event.recurrenceId() !== undefined) {
            const master = events.some(
                ([, each]) => each.recurrenceId() === undefined && each.uid() === event.uid(),
            );
            if (!master) {
                expanding.single(component, event);
            }
            return;
        }
        const overrides = events.filter(
            ([, each], other) =>
                other !== index && each.recurrenceId() !== undefined && each.uid() === event.uid(),
        );
        expanding.recurring(component, event, overrides);
    });
    const found = expanding.found
        .map((each, order) => [each, order] as const)
        .sort((a, b) => a[0][0] - b[0][0] || a[1] - b[1])
        .map(([each]) => each[2]);
    const cutShort = expanding.cutShort || zones.cutShort || found.length > MOST_OCCURRENCES;
    return { occurrences: found.slice(0, MOST_OCCURRENCES), cutShort };
}
