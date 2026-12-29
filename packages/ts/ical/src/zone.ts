// The zone a `TZID` names: the file's own `VTIMEZONE` where it defines the name, else the zone the
// caller's lookup answers for it, as the Rust crate reads it. Wall clocks are seconds from 1970 as
// if they were UTC's, and instants seconds from 1970.

import { EARLIEST_TIMESTAMP, LATEST_TIMESTAMP, upper } from '@nightworksio/lunarlight-bytes';
import { fromSeconds, instant, seconds, wallOf } from '@nightworksio/lunarlight-schedule';

import { IcalError } from './error.ts';
import { Rule } from './rule.ts';
import type { Component, Property } from './tree.ts';
import { Period, held, readValue, readWhen, wallSeconds } from './value.ts';
import { type Budget, DAY, walk } from './walk.ts';

/** The name of a zone's component. */
export const TIME_ZONE = 'VTIMEZONE';

/** Three days, in seconds: past any offset, and past the most two offsets differ by, the longest skip. */
const THREE_DAYS = 3 * DAY;

/**
 * How far apart a zone of the database is read where `Intl` answers its offset and not the instants
 * it changes at, in seconds: closer than any two changes of a zone, so no offset is in force
 * between two readings and missed.
 */
export const STEP: number = 6 * 3600;

/** An instant a defined zone's offset changes at, with the offsets before and after, in seconds. */
interface Transition {
    readonly at: number;
    readonly from: number;
    readonly to: number;
}

/** A zone a time is read in. */
export interface Zone {
    /** The instant the wall clock `wall` stands for: shifted in a gap, the first in a fold. */
    instant(wall: number): number | undefined;
    /** The wall clock the instant `at` is on. */
    wall(at: number): number | undefined;
    /**
     * The least and the greatest offset in force from three days before the instant `at` to three
     * days after it. A wall clock is read with the offset in force at its instant, or where the
     * clocks skip it, with the one just before, at most a skip earlier: so one whose instant is `at`
     * or later is no earlier than `at` with the least, and one whose instant is `at` or earlier no
     * later than `at` with the greatest. No offset or skip is as long as three days.
     */
    offsets(at: number): readonly [number, number];
}

/** The least and the greatest of `offsets`, of which there is at least one. */
function bounds(offsets: readonly number[]): readonly [number, number] {
    return [Math.min(...offsets), Math.max(...offsets)];
}

/** A zone of the IANA database, by its name, read through `Intl` with `schedule`'s arithmetic. */
export class Database implements Zone {
    readonly #name: string;

    constructor(name: string) {
        this.#name = name;
    }

    instant(wall: number): number | undefined {
        const parts = fromSeconds(wall);
        const at = parts === undefined ? undefined : instant(this.#name, parts, 'shift');
        return at === undefined ? undefined : held(at);
    }

    wall(at: number): number | undefined {
        const parts = wallOf(this.#name, new Date(at * 1000));
        return parts === undefined ? undefined : seconds(parts);
    }

    /**
     * Read every {@link STEP} from three days before `at` to three days after it, and at the end:
     * the crate reads the offset at the start and after each change up to the end, and `Intl`
     * answers no changes, so every offset in force between them is found by reading closer than
     * any two changes are. Two changes within the six days, as a zone that puts its clocks forward
     * and back again within them would make, give the offset between them too. An instant past
     * those there are is read at the nearest that is, as the crate reads it.
     */
    offsets(at: number): readonly [number, number] {
        const clamped = (instant: number): number =>
            Math.min(Math.max(instant, EARLIEST_TIMESTAMP), LATEST_TIMESTAMP);
        const [early, late] = [clamped(at - THREE_DAYS), clamped(at + THREE_DAYS)];
        const read: number[] = [];
        for (let instant = early; ; instant += STEP) {
            // The last is read at the end, wherever the steps fall.
            const step = Math.min(instant, late);
            read.push(this.#offset(step));
            if (step === late) {
                return bounds(read);
            }
        }
    }

    /** The offset in force at `at`, an instant of the years read in. */
    #offset(at: number): number {
        // Each such instant is on a wall clock of the years read in.
        return Number(this.wall(at)) - at;
    }
}

/** UTC, whose clock is its instants, read without `Intl`. */
export const UTC: Zone = { instant: held, wall: (at) => at, offsets: () => [0, 0] };

/** The zone of the IANA database `name` names: UTC at once, any other through `Intl`. */
export function database(name: string): Zone {
    return name === 'UTC' ? UTC : new Database(name);
}

/** A zone a `VTIMEZONE` defines: each change of offset, sorted, of which there is at least one. */
class Defined implements Zone {
    readonly #transitions: readonly [Transition, ...Transition[]];

    constructor(transitions: readonly [Transition, ...Transition[]]) {
        this.#transitions = transitions;
    }

    /** The offset at the instant `at`; before the first change, the offset it is from. */
    #offset(at: number): number {
        let offset = this.#transitions[0].from;
        for (const transition of this.#transitions) {
            if (transition.at > at) {
                break;
            }
            offset = transition.to;
        }
        return offset;
    }

    instant(wall: number): number | undefined {
        // Each change's offset is in force from it to the next change, and the first one's offset
        // before it until it. The clock is read with each offset, and holds for an instant in the
        // time that offset is in force; one that holds for none is in a gap, where one change's
        // clocks before and after it both pass it by. Each change is looked at once.
        const [first] = this.#transitions;
        const spans: readonly Transition[] = [
            { at: Number.NEGATIVE_INFINITY, from: first.from, to: first.from },
            ...this.#transitions,
        ];
        const found: number[] = [];
        let gap: Transition | undefined;
        for (const [index, change] of spans.entries()) {
            const at = wall - change.to;
            const after = at >= change.at;
            if (after && at < (spans[index + 1]?.at ?? Number.POSITIVE_INFINITY)) {
                found.push(at);
            }
            if (!after && wall - change.from >= change.at) {
                gap ??= change;
            }
        }
        if (found.length > 0) {
            return held(Math.min(...found));
        }
        return gap === undefined ? undefined : held(wall - gap.from);
    }

    wall(at: number): number {
        return at + this.#offset(at);
    }

    offsets(at: number): readonly [number, number] {
        const [early, late] = [at - THREE_DAYS, at + THREE_DAYS];
        const near = this.#transitions
            .filter((transition) => transition.at > early && transition.at <= late)
            .flatMap((transition) => [transition.from, transition.to]);
        return bounds([this.#offset(early), ...near]);
    }
}

/** An offset from UTC as a `VTIMEZONE` writes one, `+0100` or `+053045`, in seconds; nothing where it is not. */
export function offsetOf(value: string): number | undefined {
    const found = /^([+-])(\d{2})(\d{2})(\d{2})?$/u.exec(value);
    if (found === null) {
        return undefined;
    }
    const [hours, minutes, secondsOf] = [Number(found[2]), Number(found[3]), Number(found[4] ?? 0)];
    if (hours > 23 || minutes > 59 || secondsOf > 59) {
        return undefined;
    }
    const total = hours * 3600 + minutes * 60 + secondsOf;
    if (found[1] === '-' && total === 0) {
        return undefined;
    }
    return found[1] === '-' ? -total : total;
}

/** The zones a calendar's `TZID`s name, each read once. */
export class Zones {
    readonly #defined = new Map<string, Component>();
    readonly #lookup: (name: string) => string | undefined;
    readonly #days: readonly [number, number];
    readonly #read = new Map<string, Zone>();
    cutShort = false;

    /**
     * The zones of `calendar`, `lookup`'s for any it does not define, a defined zone's changes found
     * from the day `first` to the day `last` (from 1970).
     */
    constructor(
        calendar: Component,
        lookup: (name: string) => string | undefined,
        first: number,
        last: number,
    ) {
        for (const component of calendar.components()) {
            const name = component.find('TZID');
            if (
                component.name() === TIME_ZONE &&
                name !== undefined &&
                !this.#defined.has(name.asText())
            ) {
                this.#defined.set(name.asText(), component);
            }
        }
        this.#lookup = lookup;
        this.#days = [first, last];
    }

    /**
     * The zone `name` names, or nothing where neither the file nor the caller knows it, the walks
     * of a defined zone's rules taken from `budget`, which the expansion's own walks share.
     *
     * @throws {IcalError} `value` where the file defines it and its definition cannot be read
     */
    get(name: string, budget: Budget): Zone | undefined {
        let zone = this.#read.get(name);
        if (zone === undefined) {
            const component = this.#defined.get(name);
            const known = component === undefined ? this.#lookup(name) : undefined;
            if (component !== undefined) {
                zone = new Defined(this.#transitions(component, budget));
            } else if (known !== undefined) {
                zone = database(known);
            } else {
                return undefined;
            }
            this.#read.set(name, zone);
        }
        return zone;
    }

    /** The changes of offset `component` defines, sorted, each instant once: at least one. */
    #transitions(component: Component, budget: Budget): [Transition, ...Transition[]] {
        const transitions: Transition[] = [];
        for (const observance of component.components()) {
            if (observance.name() === 'STANDARD' || observance.name() === 'DAYLIGHT') {
                transitions.push(...this.#observed(observance, budget));
            }
        }
        if (transitions.length === 0) {
            throw new IcalError('value', component.line());
        }
        transitions.sort((a, b) => a.at - b.at || a.from - b.from || a.to - b.to);
        // The first has none before it, and is kept.
        return transitions.filter((each, at) => transitions[at - 1]?.at !== each.at) as [
            Transition,
            ...Transition[],
        ];
    }

    /**
     * The changes the observance `observance` names: at its `DTSTART`, at each of its `RDATE`s, and
     * at each time its `RRULE`s walk to within the years asked for.
     */
    #observed(observance: Component, budget: Budget): Transition[] {
        const refused = (property?: Property): never => {
            throw new IcalError('value', property?.line() ?? observance.line());
        };
        const start = observance.find('DTSTART') ?? refused();
        const fromProperty = observance.find('TZOFFSETFROM') ?? refused();
        const toProperty = observance.find('TZOFFSETTO') ?? refused();
        const from = offsetOf(fromProperty.value()) ?? refused(fromProperty);
        const to = offsetOf(toProperty.value()) ?? refused(toProperty);
        const begins = readWhen(start);
        const first = begins?.form === 'floating' ? wallSeconds(begins) : refused(start);
        const onset = (wall: number): Transition => ({ at: wall - from, from, to });
        const transitions = [onset(first), ...rdated(observance, from, to, refused)];
        for (const property of observance.findAll('RRULE')) {
            let rule: Rule;
            try {
                rule = Rule.parse(property.value());
            } catch {
                return refused(property);
            }
            const until = rule.until;
            const pastUntil = (wall: number): boolean =>
                until !== undefined &&
                (until.form === 'utc' ? wall - from : wall) > wallSeconds(until);
            const ends = {
                // From a year before the first day, so that the offset in force on it is among
                // them. A rule of a count may have ended long before, and its last change is the
                // one in force, so each of its changes is named.
                from: rule.count === undefined ? (this.#days[0] - 366) * DAY : undefined,
                last: (this.#days[1] + 1) * DAY - 1,
                pastUntil,
            };
            const walked = walk(rule, first, ends, budget);
            this.cutShort ||= walked.cutShort;
            transitions.push(...walked.times.map(onset));
        }
        return transitions;
    }
}

/**
 * The changes from `from` to `to` that the `RDATE`s of `observance` name: a time on the wall clock
 * before the change, or one in UTC, each refused by `refused` where it is neither.
 */
function rdated(
    observance: Component,
    from: number,
    to: number,
    refused: (property: Property) => never,
): Transition[] {
    const transitions: Transition[] = [];
    for (const property of observance.findAll('RDATE')) {
        const kind = property.findParam('VALUE')?.value();
        for (const value of property.value().split(',')) {
            const when =
                kind !== undefined && upper(kind) === 'PERIOD'
                    ? Period.read(value)?.start
                    : readValue(value, kind);
            if (when?.form === 'floating') {
                transitions.push({ at: wallSeconds(when) - from, from, to });
            } else if (when?.form === 'utc') {
                transitions.push({ at: wallSeconds(when), from, to });
            } else {
                refused(property);
            }
        }
    }
    return transitions;
}
