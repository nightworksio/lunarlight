// A `VEVENT`: something that happens at a time, read into its parts and written from them.

import { upper } from '@nightworksio/lunarlight-shared';

import { ALARM, Alarm } from './alarm.ts';
import { IcalError } from './error.ts';
import { Rule } from './rule.ts';
import { Component, Property } from './tree.ts';
import { Duration, Period, When, readValue, readWhen, whenProperty, writtenUtc } from './value.ts';

/** A time an event happens at beside those its rules name, `RDATE`: a start, or a period of its own. */
export type Rdate = When | Period;

/**
 * Which times of a recurring event an override replaces: `THIS`, the one its `RECURRENCE-ID` names,
 * or `THISANDFUTURE`, that one and every later one, each moved as far as it moves its own.
 */
export type Range = 'THIS' | 'THISANDFUTURE';

/** Whether an event is sure to happen, as `STATUS` says, by the word RFC 5545 writes it as. */
export type Status = 'TENTATIVE' | 'CONFIRMED' | 'CANCELLED';

/** Every status, in the order RFC 5545 lists them. */
export const STATUSES: readonly Status[] = ['TENTATIVE', 'CONFIRMED', 'CANCELLED'];

/** Whether an event takes the time it is at, as `TRANSP` says, by the word RFC 5545 writes it as. */
export type Transparency = 'OPAQUE' | 'TRANSPARENT';

/** Both, in the order RFC 5545 lists them. */
export const TRANSPARENCIES: readonly Transparency[] = ['OPAQUE', 'TRANSPARENT'];

/** The name of an event's component. */
export const EVENT = 'VEVENT';

/** The properties whose text it holds: its identity, what it says, and its page. */
const TEXTS: ReadonlySet<string> = new Set(['UID', 'SUMMARY', 'DESCRIPTION', 'LOCATION', 'URL']);

/** The parts of an event. */
interface Parts {
    readonly texts: Readonly<Record<string, string>>;
    readonly stamp?: Date | undefined;
    readonly sequence?: number | undefined;
    readonly start?: When | undefined;
    readonly end?: When | undefined;
    readonly duration?: Duration | undefined;
    readonly status?: Status | undefined;
    readonly transparency?: Transparency | undefined;
    readonly rules?: readonly Rule[] | undefined;
    readonly rdates?: readonly Rdate[] | undefined;
    readonly exdates?: readonly When[] | undefined;
    readonly recurrenceId?: readonly [When, Range] | undefined;
    readonly extra: readonly Property[];
    readonly alarms?: readonly Alarm[] | undefined;
    readonly components: readonly Component[];
    readonly line?: number | undefined;
}

/** The word of `all` that `value` is, in any case. */
function worded<T extends string>(all: readonly T[], value: string): T | undefined {
    return all.find((word) => word === upper(value));
}

/** The version a `SEQUENCE` writes: an optional `+` and digits, at most what a Rust `u32` holds. */
function sequenceOf(value: string): number | undefined {
    // No digits are no number, and digits past a double's are past the most either way.
    const sequence = Number(/^\+?(\d+)$/u.exec(value)?.[1]);
    return sequence <= 4_294_967_295 ? sequence : undefined;
}

/**
 * An event: its identity, its times, what it says, and everything else it holds.
 *
 * The properties an event is typed by are read into its parts, and every other one is kept in
 * {@link Event.extra} as it is written, in order. Its alarms are read into {@link Event.alarms},
 * and every other component it holds is kept in {@link Event.components}. A typed property that
 * cannot be read, a `STATUS` of a word RFC 5545 does not name or a second `SUMMARY`, is kept as
 * written rather than lost; only the times an event is placed by, and when its alarms fire, are
 * refused where they cannot be read. Its parts are held in a private field, so neither a log of
 * one nor `JSON.stringify` shows what it says.
 */
export class Event {
    readonly #parts: Parts;

    private constructor(parts: Parts) {
        this.#parts = parts;
    }

    /**
     * An event to be written: `uid`, the identity it keeps through every change, which is unique in
     * the world, such as `<id>@<host>`, so that a calendar that reads it again updates it rather
     * than adding one; and `stamp`, the moment it is written, its `DTSTAMP`.
     */
    static new(uid: string, stamp: Date): Event {
        return new Event({ texts: { UID: uid }, stamp, extra: [], components: [] });
    }

    /** The same event with `changes` to its parts. */
    #with(changes: Partial<Parts>): Event {
        return new Event({ ...this.#parts, ...changes });
    }

    /**
     * The same event, raised to version `sequence`: a change sent as a file raises it, so that a
     * calendar replaces the event it holds.
     */
    withSequence(sequence: number): Event {
        return this.#with({ sequence });
    }

    /** The same event, starting at `start`. */
    withStart(start: When): Event {
        return this.#with({ start });
    }

    /**
     * The same event, ending at `end`, before which it lasts; for an event of whole days, the day
     * after its last. An event ends by an end or by a duration, so it has no duration.
     */
    withEnd(end: When): Event {
        return this.#with({ end, duration: undefined });
    }

    /**
     * The same event, lasting `duration` from its start. An event ends by an end or by a duration,
     * so it has no end.
     */
    withDuration(duration: Duration): Event {
        return this.#with({ duration, end: undefined });
    }

    /** The same event with the title `summary`. */
    withSummary(summary: string): Event {
        return this.#with({ texts: { ...this.#parts.texts, SUMMARY: summary } });
    }

    /** The same event with the text `description`. */
    withDescription(description: string): Event {
        return this.#with({ texts: { ...this.#parts.texts, DESCRIPTION: description } });
    }

    /** The same event at the place `location`. */
    withLocation(location: string): Event {
        return this.#with({ texts: { ...this.#parts.texts, LOCATION: location } });
    }

    /** The same event with the page `url` of what it stands for. */
    withUrl(url: string): Event {
        return this.#with({ texts: { ...this.#parts.texts, URL: url } });
    }

    /** The same event with the status `status`. */
    withStatus(status: Status): Event {
        return this.#with({ status });
    }

    /** The same event, taking its time or leaving it free. */
    withTransparency(transparency: Transparency): Event {
        return this.#with({ transparency });
    }

    /** The same event, repeating as `rule` says as well as by any rule it has. */
    withRule(rule: Rule): Event {
        return this.#with({ rules: [...this.rules(), rule] });
    }

    /** The same event, happening at `rdate` as well. */
    withRdate(rdate: Rdate): Event {
        return this.#with({ rdates: [...this.rdates(), rdate] });
    }

    /** The same event, not happening at `exdate`, which its rules or its `RDATE`s name. */
    withExdate(exdate: When): Event {
        return this.#with({ exdates: [...this.exdates(), exdate] });
    }

    /** The same event as an override of the time `recurrenceId` of the event with its `UID`. */
    withRecurrenceId(recurrenceId: When, range: Range = 'THIS'): Event {
        return this.#with({ recurrenceId: [recurrenceId, range] });
    }

    /** The same event with `property` after its other properties, written after the ones it is typed by. */
    withProperty(property: Property): Event {
        return this.#with({ extra: [...this.#parts.extra, property] });
    }

    /** The same event with `alarm` after the alarms it has. */
    withAlarm(alarm: Alarm): Event {
        return this.#with({ alarms: [...this.alarms(), alarm] });
    }

    /** The same event holding `component` after the components it holds: one it is not typed by. */
    withComponent(component: Component): Event {
        return this.#with({ components: [...this.#parts.components, component] });
    }

    /**
     * The event `component` holds, which is a `VEVENT`.
     *
     * @throws {IcalError} `value` where a `DTSTART`, a `DTEND` or a `DURATION` cannot be read or is
     *   given twice, and `end_and_duration` where it has both of the last two, each on the line of
     *   the property; after those, as {@link Alarm.read} for the first alarm that cannot be read
     */
    static read(component: Component): Event {
        const reading = new Reading();
        for (const property of component.properties()) {
            reading.take(property);
        }
        const { start, end, duration, rules, rdates, exdates, recurrenceId } = reading;
        const unfit = unfitRecurrence(start, rules, rdates, exdates, recurrenceId?.[0]);
        if (unfit !== undefined) {
            throw new IcalError('value', component.find(unfit)?.place());
        }
        if (end !== undefined && duration !== undefined) {
            // The latest of them, where the second of the two is said.
            const [latest] = [...component.findAll('DTEND'), ...component.findAll('DURATION')]
                .map((property) => property.place())
                .filter((place) => place !== undefined)
                .toSorted((a, b) => b.offset - a.offset);
            throw new IcalError('end_and_duration', latest);
        }
        return new Event({
            texts: reading.texts,
            stamp: reading.stamp,
            sequence: reading.sequence,
            start,
            end,
            duration,
            status: reading.status,
            transparency: reading.transparency,
            rules,
            rdates,
            exdates,
            recurrenceId,
            extra: reading.extra,
            alarms: component
                .components()
                .filter((held) => held.name() === ALARM)
                .map((held) => Alarm.read(held)),
            components: component.components().filter((held) => held.name() !== ALARM),
            line: component.line(),
        });
    }

    /**
     * The component that writes it: its identity, its times and what it says first, in that order,
     * then every other property, its alarms, and every other component it holds.
     *
     * @throws {IcalError} `recurrence` where it has a rule but no start, or a rule, an `RDATE`, an
     *   `EXDATE` or a `RECURRENCE-ID` not of its start's kind, which {@link Event.read} refuses; and
     *   `year` where a time, its alarms' among them, is outside the years 0 to 9999
     */
    toComponent(): Component {
        const { start, recurrenceId } = this.#parts;
        if (
            unfitRecurrence(
                start,
                this.rules(),
                this.rdates(),
                this.exdates(),
                recurrenceId?.[0],
            ) !== undefined
        ) {
            throw new IcalError('recurrence');
        }
        return new Component(
            EVENT,
            [...this.#heading(), ...this.#timing(), ...this.#saying(), ...this.#parts.extra],
            [...this.alarms().map((alarm) => alarm.toComponent()), ...this.#parts.components],
        );
    }

    /** The properties that name it: `UID`, `SEQUENCE`, `DTSTAMP` and `RECURRENCE-ID`. */
    #heading(): Property[] {
        const { texts, stamp, sequence, recurrenceId } = this.#parts;
        const properties: Property[] = [];
        if (texts['UID'] !== undefined) {
            properties.push(Property.text('UID', texts['UID']));
        }
        if (sequence !== undefined) {
            properties.push(Property.raw('SEQUENCE', String(sequence)));
        }
        if (stamp !== undefined) {
            properties.push(Property.raw('DTSTAMP', writtenUtc(stamp) ?? yearRefused()));
        }
        if (recurrenceId !== undefined) {
            const property = whenProperty(recurrenceId[0], 'RECURRENCE-ID') ?? yearRefused();
            properties.push(
                recurrenceId[1] === 'THISANDFUTURE'
                    ? property.withParam('RANGE', ['THISANDFUTURE'])
                    : property,
            );
        }
        return properties;
    }

    /**
     * The properties that time it: `DTSTART`, `DTEND`, `DURATION`, and its `RRULE`s, `RDATE`s and
     * `EXDATE`s.
     */
    #timing(): Property[] {
        const { start, end, duration } = this.#parts;
        const properties: Property[] = [];
        for (const [name, when] of [
            ['DTSTART', start],
            ['DTEND', end],
        ] as const) {
            if (when !== undefined) {
                properties.push(whenProperty(when, name) ?? yearRefused());
            }
        }
        if (duration !== undefined) {
            properties.push(Property.raw('DURATION', duration.toString()));
        }
        for (const rule of this.rules()) {
            properties.push(Property.raw('RRULE', rule.toString()));
        }
        for (const rdate of this.rdates()) {
            properties.push(rdateProperty(rdate));
        }
        for (const exdate of this.exdates()) {
            properties.push(whenProperty(exdate, 'EXDATE') ?? yearRefused());
        }
        return properties;
    }

    /** The properties that say what it is: `SUMMARY`, `DESCRIPTION`, `LOCATION`, `URL`, `STATUS`, `TRANSP`. */
    #saying(): Property[] {
        const { texts, status, transparency } = this.#parts;
        const properties: Property[] = [];
        for (const name of ['SUMMARY', 'DESCRIPTION', 'LOCATION']) {
            const text = texts[name];
            if (text !== undefined) {
                properties.push(Property.text(name, text));
            }
        }
        if (texts['URL'] !== undefined) {
            properties.push(Property.raw('URL', texts['URL']));
        }
        if (status !== undefined) {
            properties.push(Property.raw('STATUS', status));
        }
        if (transparency !== undefined) {
            properties.push(Property.raw('TRANSP', transparency));
        }
        return properties;
    }

    /** Its identity, `UID`, unique in the world. */
    uid(): string | undefined {
        return this.#parts.texts['UID'];
    }

    /** The moment it was written, `DTSTAMP`, where it is one in UTC. */
    stamp(): Date | undefined {
        return this.#parts.stamp;
    }

    /** Its version, `SEQUENCE`. */
    sequence(): number | undefined {
        return this.#parts.sequence;
    }

    /** When it starts, `DTSTART`. */
    start(): When | undefined {
        return this.#parts.start;
    }

    /** When it ends, `DTEND`, before which it lasts. */
    end(): When | undefined {
        return this.#parts.end;
    }

    /** How long it lasts from its start, `DURATION`. */
    duration(): Duration | undefined {
        return this.#parts.duration;
    }

    /** Its title, `SUMMARY`. */
    summary(): string | undefined {
        return this.#parts.texts['SUMMARY'];
    }

    /** Its text, `DESCRIPTION`. */
    description(): string | undefined {
        return this.#parts.texts['DESCRIPTION'];
    }

    /** Its place, `LOCATION`. */
    location(): string | undefined {
        return this.#parts.texts['LOCATION'];
    }

    /** The page of what it stands for, `URL`. */
    url(): string | undefined {
        return this.#parts.texts['URL'];
    }

    /** Whether it is sure to happen, `STATUS`. */
    status(): Status | undefined {
        return this.#parts.status;
    }

    /** Whether it takes its time, `TRANSP`. */
    transparency(): Transparency | undefined {
        return this.#parts.transparency;
    }

    /** The rules it repeats by, `RRULE`, in order. */
    rules(): readonly Rule[] {
        return this.#parts.rules ?? [];
    }

    /** The times it happens at beside its rules', `RDATE`, in order. */
    rdates(): readonly Rdate[] {
        return this.#parts.rdates ?? [];
    }

    /** The times its rules and `RDATE`s name that it does not happen at, `EXDATE`, in order. */
    exdates(): readonly When[] {
        return this.#parts.exdates ?? [];
    }

    /** Which time of a recurring event it replaces, `RECURRENCE-ID`, and whether the later ones too. */
    recurrenceId(): readonly [When, Range] | undefined {
        return this.#parts.recurrenceId;
    }

    /** Every property it is not typed by, and every typed one that could not be read, as written, in order. */
    extra(): readonly Property[] {
        return this.#parts.extra;
    }

    /** Its alarms, `VALARM`, in order. */
    alarms(): readonly Alarm[] {
        return this.#parts.alarms ?? [];
    }

    /** The components it holds but its alarms, in order. */
    components(): readonly Component[] {
        return this.#parts.components;
    }

    /** The line its `BEGIN` was read from; nothing for one that was made. */
    line(): number | undefined {
        return this.#parts.line;
    }
}

/**
 * The name of the first of the properties an event recurs by that is not of its start's kind, a day
 * or a date-time, as RFC 5545 asks: a day it is not on, or a time on a day that has none, would be a
 * guess. A rule needs a start, and a rule of a day's event names no time of day. Reading and writing
 * ask the same, so an event written is one read.
 */
function unfitRecurrence(
    start: When | undefined,
    rules: readonly Rule[],
    rdates: readonly Rdate[],
    exdates: readonly When[],
    recurrenceId: When | undefined,
): string | undefined {
    const date = start === undefined ? undefined : start.form === 'date';
    const ruleFits = (rule: Rule): boolean =>
        date === false ||
        (date === true &&
            !rule.withinADay() &&
            [...rule.hours, ...rule.minutes, ...rule.seconds].length === 0);
    const fits = (when: When): boolean => date === undefined || (when.form === 'date') === date;
    if (!rules.every(ruleFits)) {
        return 'RRULE';
    }
    if (!rdates.every((rdate) => (rdate instanceof When ? fits(rdate) : date === false))) {
        return 'RDATE';
    }
    if (!exdates.every(fits)) {
        return 'EXDATE';
    }
    if (recurrenceId !== undefined && !fits(recurrenceId)) {
        return 'RECURRENCE-ID';
    }
    return undefined;
}

/** Refuses a time to be written outside the years 0 to 9999. */
function yearRefused(): never {
    throw new IcalError('year');
}

/** Refuses `property` as a value that cannot be read, on its first line. */
function refusedAt(property: Property): never {
    throw new IcalError('value', property.place());
}

/** The `RDATE` that writes `rdate`: a time, or a period with the zone of its start. */
function rdateProperty(rdate: Rdate): Property {
    if (rdate instanceof When) {
        return whenProperty(rdate, 'RDATE') ?? yearRefused();
    }
    const property = Property.raw('RDATE', rdate.written() ?? yearRefused()).withParam('VALUE', [
        'PERIOD',
    ]);
    const zone = rdate.start.zone();
    return zone === undefined ? property : property.withParam('TZID', [zone]);
}

/**
 * The value `read` finds in `property` where none was `held` for its name before; refused where one
 * was, before it is read, or where it cannot be read.
 */
function only<T>(
    property: Property,
    held: T | undefined,
    read: (property: Property) => T | undefined,
): T {
    const value = held === undefined ? read(property) : undefined;
    return value ?? refusedAt(property);
}

/** The rule an `RRULE` `property` writes; refused where it cannot be read. */
function ruleOf(property: Property): Rule {
    try {
        return Rule.parse(property.value());
    } catch {
        return refusedAt(property);
    }
}

/**
 * The time a `RECURRENCE-ID` `property` names and the range it replaces, where none was `held`
 * before; refused where one was or where its `RANGE` is neither none nor `THISANDFUTURE`.
 */
function recurrenceOf(property: Property, held: [When, Range] | undefined): [When, Range] {
    const said = property.findParam('RANGE')?.value();
    const range = said === undefined ? undefined : upper(said);
    if (held !== undefined || (range !== undefined && range !== 'THISANDFUTURE')) {
        refusedAt(property);
    }
    return [
        readWhen(property) ?? refusedAt(property),
        range === undefined ? 'THIS' : 'THISANDFUTURE',
    ];
}

/**
 * An event's parts as its properties are read, one at a time in the order they are written: each
 * property it is typed by read into its part, and every other one kept as it is.
 */
class Reading {
    readonly texts: Record<string, string> = {};
    readonly extra: Property[] = [];
    stamp: Date | undefined;
    sequence: number | undefined;
    start: When | undefined;
    end: When | undefined;
    duration: Duration | undefined;
    status: Status | undefined;
    transparency: Transparency | undefined;
    readonly rules: Rule[] = [];
    readonly rdates: Rdate[] = [];
    readonly exdates: When[] = [];
    recurrenceId: [When, Range] | undefined;

    /**
     * Reads `property` into the part it types, or keeps it among the rest.
     *
     * @throws {IcalError} `value` where it times the event and cannot be read or is given twice
     */
    take(property: Property): void {
        if (!this.#timed(property) && !this.#said(property)) {
            this.extra.push(property);
        }
    }

    /** Reads `property` where it times the event, and answers whether it does. */
    #timed(property: Property): boolean {
        const name = property.name();
        if (name === 'DTSTART') {
            this.start = only(property, this.start, readWhen);
        } else if (name === 'DTEND') {
            this.end = only(property, this.end, readWhen);
        } else if (name === 'DURATION') {
            this.duration = only(property, this.duration, (held) => Duration.parse(held.value()));
        } else if (name === 'RRULE') {
            this.rules.push(ruleOf(property));
        } else if (name === 'RDATE' || name === 'EXDATE') {
            this.#dated(property, name);
        } else if (name === 'RECURRENCE-ID') {
            this.recurrenceId = recurrenceOf(property, this.recurrenceId);
        } else {
            return false;
        }
        return true;
    }

    /** Reads each time an `RDATE` or an `EXDATE` `property` lists. */
    #dated(property: Property, name: 'RDATE' | 'EXDATE'): void {
        const kind = property.findParam('VALUE')?.value();
        const zone = property.findParam('TZID')?.value();
        const periods = kind !== undefined && upper(kind) === 'PERIOD';
        for (const value of property.value().split(',')) {
            if (name === 'EXDATE') {
                this.exdates.push(readValue(value, kind, zone) ?? refusedAt(property));
            } else {
                const rdate = periods ? Period.read(value, zone) : readValue(value, kind, zone);
                this.rdates.push(rdate ?? refusedAt(property));
            }
        }
    }

    /**
     * Reads `property` where it says what the event is, the first of its name that can be read, and
     * answers whether it does.
     */
    #said(property: Property): boolean {
        const name = property.name();
        if (TEXTS.has(name)) {
            if (this.texts[name] !== undefined) {
                return false;
            }
            this.texts[name] = name === 'URL' ? property.value() : property.asText();
            return true;
        }
        if (name === 'DTSTAMP' && this.stamp === undefined) {
            this.stamp = readWhen(property)?.moment();
            return this.stamp !== undefined;
        }
        if (name === 'SEQUENCE' && this.sequence === undefined) {
            this.sequence = sequenceOf(property.value());
            return this.sequence !== undefined;
        }
        if (name === 'STATUS' && this.status === undefined) {
            this.status = worded(STATUSES, property.value());
            return this.status !== undefined;
        }
        if (name === 'TRANSP' && this.transparency === undefined) {
            this.transparency = worded(TRANSPARENCIES, property.value());
            return this.transparency !== undefined;
        }
        return false;
    }
}
