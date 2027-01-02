// A `VALARM`: a reminder an event holds, read into its parts and written from them, as the Rust
// crate reads and writes it.

import { upper } from '@nightworksio/lunarlight-shared';

import { IcalError } from './error.ts';
import { Component, Property } from './tree.ts';
import { Duration, number, readValue, writtenUtc } from './value.ts';

/** The name of an alarm's component. */
export const ALARM = 'VALARM';

/**
 * Which end of its event's time an alarm is set from, as `RELATED` says: `START` unless it says
 * otherwise.
 */
export type Related = 'START' | 'END';

/**
 * When an alarm fires, as `TRIGGER` says: a length before (a negative one) or after its event's
 * start or end, the start of each time a recurring event happens, its days days on the clock the
 * event's times are read by; or a moment, the same for every time the event happens.
 */
export type Trigger =
    { readonly offset: Duration; readonly related: Related } | { readonly at: Date };

/** The parts of an alarm. */
interface Parts {
    readonly action: string;
    readonly trigger: Trigger;
    readonly repeat?: readonly [number, Duration] | undefined;
    readonly summary?: string | undefined;
    readonly description?: string | undefined;
    readonly extra: readonly Property[];
    readonly components: readonly Component[];
    readonly line?: number | undefined;
}

/** The length between an alarm's repeats that `property`, its `DURATION`, says: never less than none. */
function everyOf(property: Property): Duration {
    const length = Duration.parse(property.value());
    if (length === undefined || length.negative) {
        throw new IcalError('value', property.place());
    }
    return length;
}

/**
 * An alarm's repeats, as its `REPEAT` and its `DURATION` say them together: both or neither, and a
 * refusal at the other where one is written alone.
 */
function repeated(
    component: Component,
    repeat: number | undefined,
    every: Duration | undefined,
): readonly [number, Duration] | undefined {
    if (repeat !== undefined && every !== undefined) {
        return [repeat, every];
    }
    if (repeat === undefined && every === undefined) {
        return undefined;
    }
    throw new IcalError(
        'value',
        component.find(repeat === undefined ? 'DURATION' : 'REPEAT')?.place(),
    );
}

/**
 * The trigger `property` holds: a length, or with `VALUE=DATE-TIME` a moment in UTC; nothing where
 * it is neither, or where its `RELATED` is not `START` or `END`.
 */
function triggerOf(property: Property): Trigger | undefined {
    const said = property.findParam('RELATED')?.value();
    const related = said === undefined ? 'START' : upper(said);
    if (related !== 'START' && related !== 'END') {
        return undefined;
    }
    const kind = property.findParam('VALUE')?.value();
    if (kind === undefined || upper(kind) === 'DURATION') {
        const offset = Duration.parse(property.value());
        return offset === undefined ? undefined : { offset, related };
    }
    // Every other kind but `DATE` the value's reader refuses, and a day is no moment in UTC, so
    // `DATE-TIME` is the one read here.
    const at = readValue(property.value(), kind)?.moment();
    return at === undefined ? undefined : { at };
}

/**
 * An alarm: what it does, when it fires, how often it fires again, what it says, and everything
 * else it holds.
 *
 * It is read strictly where it says when it fires, as a reminder at a guessed time is one too early
 * or too late: an `ACTION` and a `TRIGGER` it must have, once each, a `TRIGGER` that cannot be read,
 * a `REPEAT` that is not a count and a `DURATION` that is not a length forward are refused, and so
 * is a `REPEAT` without a `DURATION` or the reverse. Every other property is kept in
 * {@link Alarm.extra} as it is written, a second `SUMMARY` or `DESCRIPTION` among them. Its parts
 * are held in a private field, so neither a log of one nor `JSON.stringify` shows what it says.
 */
export class Alarm {
    readonly #parts: Parts;

    private constructor(parts: Parts) {
        this.#parts = parts;
    }

    /**
     * An alarm that does `action` when `trigger` says: the word RFC 5545 writes, such as `DISPLAY`,
     * held in upper case.
     */
    static new(action: string, trigger: Trigger): Alarm {
        return new Alarm({ action: upper(action), trigger, extra: [], components: [] });
    }

    /** The same alarm with `changes` to its parts. */
    #with(changes: Partial<Parts>): Alarm {
        return new Alarm({ ...this.#parts, ...changes });
    }

    /**
     * The same alarm, firing `count` times more after it first fires, `every` apart: its `REPEAT`
     * and `DURATION`. A repeat is later than the one before, so a length back is taken as the same
     * length forward.
     */
    withRepeat(count: number, every: Duration): Alarm {
        return this.#with({ repeat: [count, new Duration(false, every.days, every.seconds)] });
    }

    /** The same alarm with the subject `summary`, which an `EMAIL` sends. */
    withSummary(summary: string): Alarm {
        return this.#with({ summary });
    }

    /** The same alarm with the text `description`, which a `DISPLAY` shows and an `EMAIL` sends. */
    withDescription(description: string): Alarm {
        return this.#with({ description });
    }

    /** The same alarm with `property` after its other properties, such as an `ATTENDEE`. */
    withProperty(property: Property): Alarm {
        return this.#with({ extra: [...this.#parts.extra, property] });
    }

    /** The same alarm holding `component`. */
    withComponent(component: Component): Alarm {
        return this.#with({ components: [...this.#parts.components, component] });
    }

    /**
     * The alarm `component` holds, which is a `VALARM`.
     *
     * @throws {IcalError} `value` where an `ACTION`, a `TRIGGER`, a `REPEAT` or a `DURATION` is
     *   given twice or cannot be read, on its line; where it has no `ACTION` or no `TRIGGER`, on the
     *   line of its `BEGIN`; and where it has a `REPEAT` without a `DURATION` or the reverse, on the
     *   line of the one it has
     */
    static read(component: Component): Alarm {
        let action: string | undefined;
        let trigger: Trigger | undefined;
        let repeat: number | undefined;
        let every: Duration | undefined;
        let summary: string | undefined;
        let description: string | undefined;
        const extra: Property[] = [];
        for (const property of component.properties()) {
            const refused = (): never => {
                throw new IcalError('value', property.place());
            };
            const once = (slot: unknown): void => {
                if (slot !== undefined) {
                    refused();
                }
            };
            const name = property.name();
            if (name === 'ACTION') {
                once(action);
                action = upper(property.value());
            } else if (name === 'TRIGGER') {
                once(trigger);
                trigger = triggerOf(property) ?? refused();
            } else if (name === 'REPEAT') {
                once(repeat);
                repeat = number(property.value()) ?? refused();
            } else if (name === 'DURATION') {
                once(every);
                every = everyOf(property);
            } else if (name === 'SUMMARY' && summary === undefined) {
                summary = property.asText();
            } else if (name === 'DESCRIPTION' && description === undefined) {
                description = property.asText();
            } else {
                extra.push(property);
            }
        }
        if (action === undefined || trigger === undefined) {
            throw new IcalError('value', component.place());
        }
        return new Alarm({
            action,
            trigger,
            repeat: repeated(component, repeat, every),
            summary,
            description,
            extra,
            components: component.components(),
            line: component.line(),
        });
    }

    /**
     * The component that writes it: `ACTION`, `TRIGGER`, `REPEAT` and `DURATION`, `SUMMARY` and
     * `DESCRIPTION` first, in that order, then every other property and every component it holds.
     *
     * @throws {IcalError} `year` where its moment is outside the years 0 to 9999
     */
    toComponent(): Component {
        const { action, trigger, repeat, summary, description } = this.#parts;
        const properties = [Property.raw('ACTION', action)];
        if ('at' in trigger) {
            const at = writtenUtc(trigger.at);
            if (at === undefined) {
                throw new IcalError('year');
            }
            properties.push(Property.raw('TRIGGER', at).withParam('VALUE', ['DATE-TIME']));
        } else {
            const written = Property.raw('TRIGGER', trigger.offset.toString());
            properties.push(
                trigger.related === 'END' ? written.withParam('RELATED', ['END']) : written,
            );
        }
        if (repeat !== undefined) {
            properties.push(
                Property.raw('REPEAT', String(repeat[0])),
                Property.raw('DURATION', repeat[1].toString()),
            );
        }
        if (summary !== undefined) {
            properties.push(Property.text('SUMMARY', summary));
        }
        if (description !== undefined) {
            properties.push(Property.text('DESCRIPTION', description));
        }
        return new Component(ALARM, [...properties, ...this.#parts.extra], this.#parts.components);
    }

    /** What it does, `ACTION`: the word RFC 5545 writes, in upper case. */
    action(): string {
        return this.#parts.action;
    }

    /** When it fires, `TRIGGER`. */
    trigger(): Trigger {
        return this.#parts.trigger;
    }

    /** How many times more it fires after it first does, and how far apart, `REPEAT` and `DURATION`. */
    repeat(): readonly [number, Duration] | undefined {
        return this.#parts.repeat;
    }

    /** Its subject, `SUMMARY`. */
    summary(): string | undefined {
        return this.#parts.summary;
    }

    /** Its text, `DESCRIPTION`. */
    description(): string | undefined {
        return this.#parts.description;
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
