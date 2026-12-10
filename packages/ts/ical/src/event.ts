// A `VEVENT`: something that happens at a time, read into its parts and written from them.

import { upper } from '@nightworksio/lunarlight-bytes';

import { IcalError } from './error.ts';
import { Component, Property } from './tree.ts';
import { Duration, type When, readWhen, whenProperty, writtenUtc } from './value.ts';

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
const TEXTS = ['UID', 'SUMMARY', 'DESCRIPTION', 'LOCATION', 'URL'];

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
    readonly extra: readonly Property[];
    readonly components: readonly Component[];
    readonly line?: number | undefined;
}

/** The word of `all` that `value` is, in any case. */
function worded<T extends string>(all: readonly T[], value: string): T | undefined {
    return all.find((word) => word === upper(value));
}

/** The version a `SEQUENCE` writes: an optional `+` and digits, at most what a Rust `u32` holds. */
function sequenceOf(value: string): number | undefined {
    const found = /^\+?(\d+)$/u.exec(value);
    const digits = (found?.[1] ?? '').replace(/^0+/u, '');
    return found === null || digits.length > 10 || Number(digits) > 4_294_967_295
        ? undefined
        : Number(digits);
}

/**
 * An event: its identity, its times, what it says, and everything else it holds.
 *
 * The properties an event is typed by are read into its parts, and every other one is kept in
 * {@link Event.extra} as it is written, in order, and every component it holds, such as an alarm,
 * in {@link Event.components}. A typed property that cannot be read, a `STATUS` of a word RFC 5545
 * does not name or a second `SUMMARY`, is kept there too, as written, rather than lost; only the
 * times an event is placed by are refused where they cannot be read. Its parts are held in a
 * private field, so neither a log of one nor `JSON.stringify` shows what it says.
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

    /** The same event with `property` after its other properties, written after the ones it is typed by. */
    withProperty(property: Property): Event {
        return this.#with({ extra: [...this.#parts.extra, property] });
    }

    /** The same event holding `component`, such as an alarm. */
    withComponent(component: Component): Event {
        return this.#with({ components: [...this.#parts.components, component] });
    }

    /**
     * The event `component` holds, which is a `VEVENT`.
     *
     * @throws {IcalError} `value` where a `DTSTART`, a `DTEND` or a `DURATION` cannot be read or is
     *   given twice, and `end_and_duration` where it has both of the last two, each on the line of
     *   the property
     */
    static read(component: Component): Event {
        const texts: Record<string, string> = {};
        const extra: Property[] = [];
        let stamp: Date | undefined;
        let sequence: number | undefined;
        let start: When | undefined;
        let end: When | undefined;
        let duration: Duration | undefined;
        let status: Status | undefined;
        let transparency: Transparency | undefined;
        for (const property of component.properties()) {
            const name = property.name();
            const refused = (): never => {
                throw new IcalError('value', property.line());
            };
            let typed = true;
            if (name === 'DTSTART') {
                start = start === undefined ? (readWhen(property) ?? refused()) : refused();
            } else if (name === 'DTEND') {
                end = end === undefined ? (readWhen(property) ?? refused()) : refused();
            } else if (name === 'DURATION') {
                duration =
                    duration === undefined
                        ? (Duration.parse(property.value()) ?? refused())
                        : refused();
            } else if (TEXTS.includes(name) && texts[name] === undefined) {
                texts[name] = name === 'URL' ? property.value() : property.asText();
            } else if (name === 'DTSTAMP' && stamp === undefined) {
                stamp = readWhen(property)?.moment();
                typed = stamp !== undefined;
            } else if (name === 'SEQUENCE' && sequence === undefined) {
                sequence = sequenceOf(property.value());
                typed = sequence !== undefined;
            } else if (name === 'STATUS' && status === undefined) {
                status = worded(STATUSES, property.value());
                typed = status !== undefined;
            } else if (name === 'TRANSP' && transparency === undefined) {
                transparency = worded(TRANSPARENCIES, property.value());
                typed = transparency !== undefined;
            } else {
                typed = false;
            }
            if (!typed) {
                extra.push(property);
            }
        }
        if (end !== undefined && duration !== undefined) {
            const lines = [...component.findAll('DTEND'), ...component.findAll('DURATION')]
                .map((property) => property.line())
                .filter((line) => line !== undefined);
            throw new IcalError(
                'end_and_duration',
                lines.length === 0 ? undefined : Math.max(...lines),
            );
        }
        return new Event({
            texts,
            stamp,
            sequence,
            start,
            end,
            duration,
            status,
            transparency,
            extra,
            components: component.components(),
            line: component.line(),
        });
    }

    /**
     * The component that writes it: its identity, its times and what it says first, in that order,
     * then every other property and every component it holds.
     *
     * @throws {IcalError} `year` where a time is outside the years 0 to 9999
     */
    toComponent(): Component {
        const year = (): never => {
            throw new IcalError('year');
        };
        const { texts, stamp, sequence, start, end, duration, status, transparency } = this.#parts;
        const properties: Property[] = [];
        if (texts['UID'] !== undefined) {
            properties.push(Property.text('UID', texts['UID']));
        }
        if (sequence !== undefined) {
            properties.push(Property.raw('SEQUENCE', String(sequence)));
        }
        if (stamp !== undefined) {
            properties.push(Property.raw('DTSTAMP', writtenUtc(stamp) ?? year()));
        }
        for (const [name, when] of [
            ['DTSTART', start],
            ['DTEND', end],
        ] as const) {
            if (when !== undefined) {
                properties.push(whenProperty(when, name) ?? year());
            }
        }
        if (duration !== undefined) {
            properties.push(Property.raw('DURATION', duration.toString()));
        }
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
        return new Component(EVENT, [...properties, ...this.#parts.extra], this.#parts.components);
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

    /** Every property it is not typed by, and every typed one that could not be read, as written, in order. */
    extra(): readonly Property[] {
        return this.#parts.extra;
    }

    /** The components it holds, such as its alarms, in order. */
    components(): readonly Component[] {
        return this.#parts.components;
    }

    /** The line its `BEGIN` was read from; nothing for one that was made. */
    line(): number | undefined {
        return this.#parts.line;
    }
}
