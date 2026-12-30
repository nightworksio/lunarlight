// The times a calendar's events happen within a window, as the Rust crate expands them: each
// recurrence on the wall clock of its start, its exceptions and overrides applied, within a bound
// of work. Instants are seconds from 1970 here, and wall clocks the same as if they were UTC's.

import {
    asSecond,
    epochNanos,
    largest,
    nanosAt,
    secondBefore,
    smallest,
} from '@nightworksio/lunarlight-shared';

import { IcalError } from './error.ts';
import { EVENT, Event, type Range, type Rdate } from './event.ts';
import type { Rule } from './rule.ts';
import type { Component } from './tree.ts';
import { Duration, When, held, wallParts, wallSeconds } from './value.ts';
import { Budget, DAY, search, walk } from './walk.ts';
import { UTC, type Zone, Zones, database } from './zone.ts';

/**
 * The most occurrences one expansion answers; past them it is cut short. Those answered are the
 * earliest, and an expansion holds no more than one past them at once.
 */
export const MOST_OCCURRENCES = 10_000;

/**
 * The stretch of time occurrences are asked for, from `from` up to but not including `until`, and
 * the zone a day and a time with none are read in, by its IANA name: UTC unless it is given.
 *
 * Its bounds are held to the nanosecond, as nanoseconds from 1970, as the Rust crate holds them: a
 * bound a part of a millisecond past a second leaves out what is at that second, where a `Date`
 * would cut the part off and keep it. Each is given as a `Date` or as those nanoseconds.
 */
export class Window {
    /** Where it starts, in nanoseconds from 1970. */
    readonly from: bigint;
    /** Where it ends, which is not in it, in nanoseconds from 1970. */
    readonly until: bigint;
    readonly floating: string;

    /** @throws {RangeError} where a bound is an invalid `Date`, which is no instant */
    constructor(from: Date | bigint, until: Date | bigint, floating = 'UTC') {
        this.from = typeof from === 'bigint' ? from : epochNanos(from);
        this.until = typeof until === 'bigint' ? until : epochNanos(until);
        this.floating = floating;
    }

    /**
     * Whether something from `start` to `end`, whole seconds, is in it at all: it starts before the
     * window ends and ends after it starts, or, taking no time, is at the window's start or after.
     *
     * @internal
     */
    holds(start: number, end: number): boolean {
        const [starts, ends] = [nanosAt(start), nanosAt(end)];
        return (
            starts < this.until && (ends > this.from || (ends === starts && starts >= this.from))
        );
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

/** The most two offsets from UTC differ by, in seconds: each is within 26 hours of it, as `jiff` holds them. */
const OFFSETS_APART = 187_198;

/**
 * The most seconds a length may take. A length of days ends on the wall clock that many days on,
 * which the clocks may have moved by as much as two offsets differ.
 */
function longest(length: Length): number {
    if ('exact' in length) {
        return length.exact;
    }
    return length.days === 0 ? length.seconds : length.days * DAY + length.seconds + OFFSETS_APART;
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

/**
 * The instant `at` as `frame` writes a time. An instant is one the crate holds, and an offset is less
 * than a day, so its wall clock in any zone is of the years -9999 to 9999, which a time holds.
 */
function form(frame: Frame, at: number): When {
    if (frame.utc) {
        return When.utc(new Date(at * 1000));
    }
    const [year, month, day, hour, minute, second] = wallParts(Number(frame.zone.wall(at)));
    if (frame.date) {
        return When.date(year, month, day);
    }
    return frame.name === undefined
        ? When.floating(year, month, day, hour, minute, second)
        : When.zoned(year, month, day, hour, minute, second, frame.name);
}

/** An override of a time and every later one: the time, how far it moves them, for how long, how, as which event. */
type Future = readonly [number, number, Length, Frame, Event];

/** An override of a recurring event: its component, the event it is, the time it replaces, and which times from there. */
type Override = readonly [Component, Event, When, Range];

/**
 * The earliest occurrences found, at most one past {@link MOST_OCCURRENCES}, by the instant each
 * starts and then the order each was found in, which is the order of those that start at once.
 */
class Earliest {
    readonly #held: [number, Occurrence][] = [];

    /** How many are held. */
    get size(): number {
        return this.#held.length;
    }

    /** The instant the latest held starts at. */
    latest(): number | undefined {
        return this.#held.at(-1)?.[0];
    }

    /**
     * Holds `occurrence`, starting at `start`, after every one held that starts at or before it, and
     * lets the latest go where that is more than one past the most.
     */
    offer(start: number, occurrence: Occurrence): void {
        const held = this.#held;
        held.splice(
            search(held.length, (place) => Number(held[place]?.[0]) <= start),
            0,
            [start, occurrence],
        );
        if (held.length > MOST_OCCURRENCES + 1) {
            held.pop();
        }
    }

    /** Every one held, earliest first. */
    occurrences(): Occurrence[] {
        return this.#held.map(([, occurrence]) => occurrence);
    }
}

/** An expansion under way. */
class Expanding {
    readonly #window: Window;
    readonly #zones: Zones;
    readonly #floating: Zone;
    /** What the walks of the expansion, its zones' among them, may still do. */
    readonly #budget = new Budget();
    /** The earliest occurrences found, at most one past the most answered. */
    readonly kept = new Earliest();
    cutShort = false;

    constructor(window: Window, zones: Zones) {
        this.#window = window;
        this.#zones = zones;
        this.#floating = database(window.floating);
    }

    /** The zone `name` names, refused at the property of `component` that names it. */
    #zone(component: Component, name: string): Zone {
        const zone = this.#zones.get(name, this.#budget);
        if (zone === undefined) {
            const place = component
                .properties()
                .find((property) => property.findParam('TZID')?.value() === name)
                ?.place();
            throw new IcalError('zone', place);
        }
        return zone;
    }

    /** The frame `start` is read in. */
    frame(component: Component, start: When): Frame {
        // Only a time of a zone names one.
        const name = start.zone();
        if (name !== undefined) {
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
            return wallSeconds(when);
        }
        if (name !== undefined) {
            return this.#zone(component, name).instant(wallSeconds(when));
        }
        return frame.zone.instant(wallSeconds(when));
    }

    /** How long each time of `event` lasts, never less than nothing. */
    length(component: Component, event: Event, frame: Frame): Length {
        const start = event.start();
        if (start === undefined) {
            return { exact: 0 };
        }
        const end = event.end();
        const duration = event.duration();
        let length: Length = { exact: 0 };
        if (end !== undefined && start.form === 'date') {
            length = {
                days: Math.floor((wallSeconds(end) - wallSeconds(start)) / DAY),
                seconds: 0,
            };
        } else if (end !== undefined) {
            const [starts, ends] = [
                this.place(component, start, frame),
                this.place(component, end, frame),
            ];
            length = { exact: starts === undefined || ends === undefined ? 0 : ends - starts };
        } else if (duration !== undefined) {
            length = nominal(duration);
        } else if (start.form === 'date') {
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
            // The instant's wall clock is there, as `form` says.
            const wall = Number(frame.zone.wall(starts));
            const later = frame.zone.instant(wall + length.days * DAY);
            ends = later === undefined ? undefined : held(later + length.seconds);
        }
        if (ends === undefined) {
            return undefined;
        }
        const both: [When, When] = [form(frame, starts), form(frame, ends)];
        return [starts, ends, new Occurrence(event, both, [starts, ends], id, frame.zone)];
    }

    /** Answers `occurrence` where it is in the window and among the earliest found. */
    keep(occurrence: [number, number, Occurrence] | undefined): void {
        if (occurrence !== undefined && this.#window.holds(occurrence[0], occurrence[1])) {
            this.kept.offer(occurrence[0], occurrence[2]);
        }
    }

    /**
     * The instant the latest occurrence held starts at, once one past the most answered are held:
     * one found later is not answered, so no walk need go past it.
     */
    #latestHeld(): number | undefined {
        return this.kept.size > MOST_OCCURRENCES ? this.kept.latest() : undefined;
    }

    /**
     * The one time of an event that does not recur, or of an override, from `start`: its `DTSTART`,
     * or an override's `RECURRENCE-ID` where it has none.
     */
    single(component: Component, event: Event, start: When, master?: Frame): void {
        const id = event.recurrenceId()?.[0];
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

    /**
     * Answers each override, and says the times those of one time replace, and the overrides of this
     * and the future, which replace theirs and move the later ones.
     */
    #overrides(overrides: readonly Override[], frame: Frame): [Set<number>, Future[]] {
        const replaced = new Set<number>();
        const futures: Future[] = [];
        for (const [component, each, id, range] of overrides) {
            const at = this.place(component, id, frame);
            if (at === undefined) {
                continue;
            }
            const start = each.start() ?? id;
            if (range !== 'THISANDFUTURE') {
                replaced.add(at);
            } else {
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
            this.single(component, each, start, frame);
        }
        return [replaced, futures];
    }

    /** Every time of a recurring `event` in the window, less its exceptions, its overrides applied. */
    recurring(component: Component, event: Event, overrides: readonly Override[]): void {
        const start = event.start();
        if (start === undefined) {
            return;
        }
        if (event.rules().length === 0 && event.rdates().length === 0) {
            for (const [each, override, id] of overrides) {
                this.single(each, override, override.start() ?? id);
            }
            this.single(component, event, start);
            return;
        }
        const frame = this.frame(component, start);
        const length = this.length(component, event, frame);
        const [replaced, futures] = this.#overrides(overrides, frame);
        // The sort is stable: overrides of one time stay in the order of the file.
        futures.sort((a, b) => a[0] - b[0]);
        const lasts = largest(
            futures.map((future) => longest(future[2])),
            longest(length),
        );
        const later = largest(
            futures.map((future) => future[1]),
            0,
        );
        const earlier = smallest(
            futures.map((future) => future[1]),
            0,
        );
        // A time matters where it starts before the window ends and ends after it starts: it starts
        // at an instant from the window's start less the longest a time lasts and the furthest an
        // override moves one later, to the last whole second before the window's end less the
        // furthest one moves one earlier. Where one past the most answered are held already, one
        // that starts after the latest of them is not answered, so it ends there instead. On the
        // wall clock it is walked on, that is from the earliest with the least offset near it to
        // the latest with the greatest.
        const earliest = asSecond(this.#window.from) - lasts - later;
        const beforeEnd = secondBefore(this.#window.until);
        const latestHeld = this.#latestHeld();
        const latest =
            (latestHeld === undefined ? beforeEnd : Math.min(beforeEnd, latestHeld)) - earlier;
        const ends = {
            from: earliest + frame.zone.offsets(earliest)[0],
            last: latest + frame.zone.offsets(latest)[1],
        };
        const times = this.#times(component, event, start, frame, ends);
        const excluded = this.#excluded(component, event, frame);
        if (excluded === undefined) {
            return;
        }
        times.sort((a, b) => a[0] - b[0]);
        // The first has none before it, and is kept.
        for (const [at, own] of times.filter((each, index) => times[index - 1]?.[0] !== each[0])) {
            if (excluded.has(at) || replaced.has(at)) {
                continue;
            }
            // The last override of this and the future at or before the time moves it, and the
            // time it names is answered by the override itself: found by halves, as a file may
            // hold tens of thousands.
            const mover =
                futures[search(futures.length, (place) => Number(futures[place]?.[0]) <= at) - 1];
            if (mover?.[0] === at) {
                continue;
            }
            const id = form(frame, at);
            // A time moved past the last instant ends past it too, and is none.
            this.keep(
                mover === undefined
                    ? Expanding.occurrence(event, frame, at, own ?? length, id)
                    : Expanding.occurrence(mover[4], mover[3], at + mover[1], mover[2], id),
            );
        }
    }

    /**
     * The places of the times the `EXDATE`s of `event` exclude, or none where the expansion has cut
     * short: each is a step, and past what the expansion may take, a time one excludes would be
     * answered, so none of this recurrence is.
     */
    #excluded(
        component: Component,
        event: Event,
        frame: Frame,
    ): Set<number | undefined> | undefined {
        const excluded = new Set<number | undefined>();
        for (const exdate of event.exdates()) {
            if (!this.#budget.takes(1)) {
                this.cutShort = true;
                return undefined;
            }
            excluded.add(this.place(component, exdate, frame));
        }
        return excluded;
    }

    /**
     * Every time of the recurring `event`, which starts at `start`, as its rules walk within `ends`
     * and its `RDATE`s name them, each with the length of its own an `RDATE` period gives it, in the
     * order they are found.
     */
    #times(
        component: Component,
        event: Event,
        start: When,
        frame: Frame,
        ends: { readonly from: number; readonly last: number },
    ): [number, Length | undefined][] {
        const times: [number, Length | undefined][] = [];
        const first = this.place(component, start, frame);
        if (first !== undefined) {
            times.push([first, undefined]);
        }
        for (const rule of event.rules()) {
            for (const wall of this.#walk(component, rule, wallSeconds(start), frame, ends)) {
                const at = frame.zone.instant(wall);
                if (at !== undefined) {
                    times.push([at, undefined]);
                }
            }
        }
        for (const rdate of event.rdates()) {
            // Each is a time named, as a rule's are: past what the expansion may name, the rest
            // are not.
            if (!this.#budget.names()) {
                this.cutShort = true;
                break;
            }
            const at = this.place(component, rdate instanceof When ? rdate : rdate.start, frame);
            if (at !== undefined) {
                times.push([at, this.#own(component, rdate, at, frame)]);
            }
        }
        return times;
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
        // A period has its end or its length, and never both.
        const { duration } = rdate as { readonly duration: Duration };
        return nominal(duration);
    }

    /** The wall clocks `rule` names from `start`, from `ends.from` to `ends.last`. */
    #walk(
        component: Component,
        rule: Rule,
        start: number,
        frame: Frame,
        ends: { readonly from: number; readonly last: number },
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
        const walked = walk(rule, start, { ...ends, pastUntil }, this.#budget);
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
    const byDays = (at: bigint): number => Math.floor(asSecond(at) / DAY);
    const starts = events.flatMap(([, event]) => {
        const start = event.start();
        return start === undefined ? [] : [Math.floor(wallSeconds(start) / DAY)];
    });
    const earliest = smallest(starts, byDays(window.from)) - 2;
    const zones = new Zones(calendar, lookup, earliest, byDays(window.until) + 3);
    const expanding = new Expanding(window, zones);
    // Each override by the `UID` it shares with its event, in the order of the file, and each `UID`
    // of an event that is none, so that each is found at once and not by a pass over every event.
    // An event with no `UID` shares it with none: it overrides nothing and nothing overrides it.
    const overridesOf = new Map<string, Override[]>();
    const masters = new Set<string>();
    for (const [component, event] of events) {
        const uid = event.uid();
        const id = event.recurrenceId();
        if (uid === undefined) {
            continue;
        }
        if (id === undefined) {
            masters.add(uid);
        } else {
            const all = overridesOf.get(uid) ?? [];
            all.push([component, event, ...id]);
            overridesOf.set(uid, all);
        }
    }
    for (const [component, event] of events) {
        const uid = event.uid();
        const id = event.recurrenceId();
        if (id !== undefined) {
            // An override is answered with the event it overrides, or on its own where the file
            // has no such event.
            if (uid === undefined || !masters.has(uid)) {
                expanding.single(component, event, event.start() ?? id[0]);
            }
            continue;
        }
        // The event itself, which has no `RECURRENCE-ID`, is none of its overrides. They are
        // answered once, with the first event of their `UID`, so that a file of many events of one
        // `UID` costs each override once and answers none twice.
        const overrides = uid === undefined ? undefined : overridesOf.get(uid);
        if (uid !== undefined) {
            overridesOf.delete(uid);
        }
        expanding.recurring(component, event, overrides ?? []);
    }
    const found = expanding.kept.occurrences();
    const cutShort = expanding.cutShort || zones.cutShort || found.length > MOST_OCCURRENCES;
    return { occurrences: found.slice(0, MOST_OCCURRENCES), cutShort };
}
