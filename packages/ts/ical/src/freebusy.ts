// A `VFREEBUSY`: the stretches someone is busy or free in, as one calendar answers another that asks
// when to meet, read and written as the Rust crate reads and writes it.

import { dateAt, epochNanos, LATEST_TIMESTAMP, nanosAt } from '@nightworksio/lunarlight-shared';

import { type BusyPeriod, BUSY_TYPES, busyTypeOf, merged } from './busy.ts';
import { IcalError } from './error.ts';
import { Component, Property } from './tree.ts';
import { Period, readWhen, writtenUtc } from './value.ts';
import { DAY } from './walk.ts';
import { listed } from './write.ts';

/** The name of a free/busy component. */
export const FREE_BUSY = 'VFREEBUSY';

/** The moment `property` holds, where no moment was `held` for it before; refused otherwise. */
function onlyMoment(property: Property, held: Date | undefined): Date {
    const moment = momentOf(property);
    if (moment === undefined || held !== undefined) {
        throw new IcalError('value', property.place());
    }
    return moment;
}

/** The stretches a `FREEBUSY` `property` lists, each of the type its `FBTYPE` names. */
function periodsOf(property: Property): BusyPeriod[] {
    const said = property.findParam('FBTYPE')?.value();
    const kind = said === undefined ? 'BUSY' : busyTypeOf(said);
    return property
        .value()
        .split(',')
        .map((value) => {
            const period = periodOf(kind, value);
            if (period === undefined) {
                throw new IcalError('value', property.place());
            }
            return period;
        });
}

/** The moment `property` holds, where it is one in UTC. */
function momentOf(property: Property): Date | undefined {
    return readWhen(property)?.moment();
}

/** The parts of an answer. */
interface Parts {
    readonly uid?: string | undefined;
    readonly stamp?: Date | undefined;
    readonly start?: Date | undefined;
    readonly end?: Date | undefined;
    readonly periods: readonly BusyPeriod[];
    readonly extra: readonly Property[];
    readonly components: readonly Component[];
    readonly line?: number | undefined;
}

/**
 * The stretch of type `kind` a `FREEBUSY` value writes: `start/end` or `start/duration`, each a
 * moment in UTC; nothing where it is not one, or where it ends before it starts.
 */
function periodOf(kind: BusyPeriod['kind'], value: string): BusyPeriod | undefined {
    const period = Period.read(value);
    const from = period?.start.moment();
    if (period === undefined || from === undefined) {
        return undefined;
    }
    const ending = period.end?.moment();
    let until = ending === undefined ? undefined : epochNanos(ending);
    const length = period.duration;
    if (length !== undefined) {
        // A day is 24 hours in UTC, whose clock never changes.
        const seconds = from.getTime() / 1000 + length.days * DAY + length.seconds;
        until = seconds > LATEST_TIMESTAMP ? undefined : nanosAt(seconds);
    }
    const starts = epochNanos(from);
    return until === undefined || until < starts ? undefined : { kind, from: starts, until };
}

/**
 * A free/busy answer: whose and when, the stretch it covers, and each stretch in it that is busy or
 * free.
 *
 * Its times are moments in UTC, as RFC 5545 asks of every one in it, and one that is not is refused.
 * Its stretches are held as one list without overlaps, sorted. Every other property, `ORGANIZER`
 * and `ATTENDEE` among them, is kept in {@link FreeBusy.extra} as it is written. Its parts are held
 * in a private field, so neither a log of one nor `JSON.stringify` shows who it is about.
 */
export class FreeBusy {
    readonly #parts: Parts;

    private constructor(parts: Parts) {
        this.#parts = parts;
    }

    /** An answer to be written: `uid`, unique in the world, and `stamp`, its `DTSTAMP`. */
    static new(uid: string, stamp: Date): FreeBusy {
        return new FreeBusy({ uid, stamp, periods: [], extra: [], components: [] });
    }

    /** The same answer with `changes` to its parts. */
    #with(changes: Partial<Parts>): FreeBusy {
        return new FreeBusy({ ...this.#parts, ...changes });
    }

    /** The same answer, covering the stretch from `start`, its `DTSTART`. */
    withStart(start: Date): FreeBusy {
        return this.#with({ start });
    }

    /** The same answer, covering the stretch up to `end`, its `DTEND`. */
    withEnd(end: Date): FreeBusy {
        return this.#with({ end });
    }

    /**
     * The same answer with `period` among its stretches, merged with one of its type it overlaps or
     * touches, and left out where it takes no time.
     */
    withPeriod(period: BusyPeriod): FreeBusy {
        return this.#with({ periods: merged([...this.#parts.periods, period]) });
    }

    /** The same answer with `property` after its other properties, such as its `ORGANIZER`. */
    withProperty(property: Property): FreeBusy {
        return this.#with({ extra: [...this.#parts.extra, property] });
    }

    /** The same answer holding `component`. */
    withComponent(component: Component): FreeBusy {
        return this.#with({ components: [...this.#parts.components, component] });
    }

    /**
     * The answer `component` holds, which is a `VFREEBUSY`.
     *
     * @throws {IcalError} `value` where a `DTSTART` or a `DTEND` is given twice or is not a moment in
     *   UTC, and where a `FREEBUSY` holds a value that is not a period of moments in UTC, or one that
     *   ends before it starts, each on the line of the property
     */
    static read(component: Component): FreeBusy {
        let uid: string | undefined;
        let stamp: Date | undefined;
        let start: Date | undefined;
        let end: Date | undefined;
        const periods: BusyPeriod[] = [];
        const extra: Property[] = [];
        for (const property of component.properties()) {
            const name = property.name();
            if (name === 'DTSTART') {
                start = onlyMoment(property, start);
            } else if (name === 'DTEND') {
                end = onlyMoment(property, end);
            } else if (name === 'FREEBUSY') {
                for (const period of periodsOf(property)) {
                    periods.push(period);
                }
            } else if (name === 'UID' && uid === undefined) {
                uid = property.asText();
            } else if (name === 'DTSTAMP' && stamp === undefined && momentOf(property)) {
                stamp = momentOf(property);
            } else {
                extra.push(property);
            }
        }
        return new FreeBusy({
            uid,
            stamp,
            start,
            end,
            periods: merged(periods),
            extra,
            components: component.components(),
            line: component.line(),
        });
    }

    /**
     * The component that writes it: `UID`, `DTSTAMP`, `DTSTART` and `DTEND` first, then the
     * `FREEBUSY` of each type of stretch it has, in the order of {@link BUSY_TYPES}, then every
     * other property and every component it holds. A type's stretches are written at most
     * `MOST_VALUES_OF_A_PROPERTY` to a `FREEBUSY`, so that no line passes the one a reader
     * reads.
     *
     * @throws {IcalError} `year` where a time is outside the years 0 to 9999
     */
    toComponent(): Component {
        const moment = (at: Date): string => {
            const written = writtenUtc(at);
            if (written === undefined) {
                throw new IcalError('year');
            }
            return written;
        };
        const { uid, stamp, start, end, periods } = this.#parts;
        const properties = uid === undefined ? [] : [Property.text('UID', uid)];
        for (const [name, at] of [
            ['DTSTAMP', stamp],
            ['DTSTART', start],
            ['DTEND', end],
        ] as const) {
            if (at !== undefined) {
                properties.push(Property.raw(name, moment(at)));
            }
        }
        for (const kind of BUSY_TYPES) {
            const written = periods
                .filter((period) => period.kind === kind)
                .map((period) => `${moment(dateAt(period.from))}/${moment(dateAt(period.until))}`);
            for (const list of listed(written)) {
                properties.push(Property.raw('FREEBUSY', list).withParam('FBTYPE', [kind]));
            }
        }
        return new Component(
            FREE_BUSY,
            [...properties, ...this.#parts.extra],
            this.#parts.components,
        );
    }

    /** Its identity, `UID`. */
    uid(): string | undefined {
        return this.#parts.uid;
    }

    /** The moment it was written, `DTSTAMP`, where it is one in UTC. */
    stamp(): Date | undefined {
        return this.#parts.stamp;
    }

    /** Where the stretch it covers starts, `DTSTART`. */
    start(): Date | undefined {
        return this.#parts.start;
    }

    /** Where the stretch it covers ends, `DTEND`. */
    end(): Date | undefined {
        return this.#parts.end;
    }

    /**
     * Its stretches, `FREEBUSY`, in the order they start, those that start at once in the order of
     * {@link BUSY_TYPES}: of each type, those that overlap or touch merged, none that takes no time.
     */
    periods(): readonly BusyPeriod[] {
        return this.#parts.periods;
    }

    /** Every property it is not typed by, as written, in order. */
    extra(): readonly Property[] {
        return this.#parts.extra;
    }

    /** The components it holds, in order. */
    components(): readonly Component[] {
        return this.#parts.components;
    }

    /** The line its `BEGIN` was read from; nothing for one that was made. */
    line(): number | undefined {
        return this.#parts.line;
    }
}
