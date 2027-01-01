// A `VCALENDAR`: the component a calendar file is, read and written whole.

import { byBytes } from '@nightworksio/lunarlight-shared';

import { type Busy, busy } from './busy.ts';
import { IcalError, whole } from './error.ts';
import type { Event } from './event.ts';
import { type Alarms, fired } from './fired.ts';
import { FREE_BUSY, FreeBusy } from './freebusy.ts';
import { Limits } from './limits.ts';
import { CALENDAR, bytesOf, components } from './read.ts';
import { Component, Property } from './tree.ts';
import { type Expansion, Held, type Window, expand } from './expand.ts';
import { timeZone, yearsNamed } from './vtimezone.ts';
import { written } from './write.ts';
import { TIME_ZONE } from './zone.ts';

/**
 * The events of a calendar: each that can be read, in order, and why each other cannot.
 *
 * A calendar holds the invitations of strangers, and is read again and again, so one event that
 * cannot be read hides no other. A caller that would rather have none than a gap reads them with
 * {@link Events.strict}.
 */
export class Events {
    /** Each event that can be read, in the order of the file. */
    readonly events: readonly Event[];
    /** Why each event that is passed over cannot be read, and on which line, in the order of the file. */
    readonly unread: readonly IcalError[];

    /** @internal */
    constructor(events: readonly Event[], unread: readonly IcalError[]) {
        this.events = events;
        this.unread = unread;
    }

    /**
     * Every event, read strictly: refused where one is passed over.
     *
     * @throws {IcalError} why the first event of the file that cannot be read is not
     */
    strict(): readonly Event[] {
        whole(this.unread);
        return this.events;
    }
}

/** A calendar: its own properties, such as who made it, and the events and other components it holds. */
export class Calendar {
    readonly #component: Component;

    private constructor(component: Component) {
        this.#component = component;
    }

    /**
     * A calendar to be written, made by `product`, its `PRODID`, which RFC 5545 asks to be unique to
     * the product and its maker, such as `-//Example//Shop//EN`. It says it is version 2.0, which
     * every calendar since RFC 2445 is.
     */
    static new(product: string): Calendar {
        return new Calendar(
            new Component(CALENDAR)
                .withProperty(Property.raw('VERSION', '2.0'))
                .withProperty(Property.text('PRODID', product)),
        );
    }

    /**
     * The one calendar `file` holds, read within `limits`: bytes, or a text, each half of a
     * character in which is no text.
     *
     * @throws {IcalError} as {@link Calendar.readAll}, and `several` where the file holds more than
     *   one calendar, on the line the second begins
     */
    static read(file: Uint8Array | string, limits: Limits = new Limits()): Calendar {
        const [first, second] = Calendar.readAll(file, limits);
        if (second !== undefined || first === undefined) {
            throw new IcalError('several', second?.component().place());
        }
        return first;
    }

    /**
     * Every calendar `file` holds, one after another as RFC 5545's stream writes them, read within
     * `limits`.
     *
     * @throws {IcalError} which limit the file passed or what in it is not RFC 5545, and on which line
     */
    static readAll(file: Uint8Array | string, limits: Limits = new Limits()): Calendar[] {
        const bytes = typeof file === 'string' ? bytesOf(file) : file;
        return components(bytes, limits).map((component) => new Calendar(component));
    }

    /** The same calendar with `property` after its own properties, such as `METHOD` or `X-WR-CALNAME`. */
    withProperty(property: Property): Calendar {
        return new Calendar(this.#component.withProperty(property));
    }

    /** The same calendar holding `component` after the components it holds. */
    withComponent(component: Component): Calendar {
        return new Calendar(this.#component.withComponent(component));
    }

    /**
     * The same calendar holding `event` after the components it holds.
     *
     * @throws {IcalError} as {@link Event.toComponent}
     */
    withEvent(event: Event): Calendar {
        return this.withComponent(event.toComponent());
    }

    /**
     * The same calendar holding `freeBusy` after the components it holds.
     *
     * @throws {IcalError} as {@link FreeBusy.toComponent}
     */
    withFreeBusy(freeBusy: FreeBusy): Calendar {
        return this.withComponent(freeBusy.toComponent());
    }

    /** The component it is, its properties and all it holds. */
    component(): Component {
        return this.#component;
    }

    /**
     * The events it holds, each that can be read and why each other, as {@link Event.read} refuses
     * it, is passed over. A `TZID` nobody knows passes none over here, as no time is worked out.
     */
    events(): Events {
        const held = new Held(this.#component);
        return new Events(held.events(), held.unread());
    }

    /**
     * Each free/busy answer it holds, `VFREEBUSY`, in order.
     *
     * @throws {IcalError} as {@link FreeBusy.read}, for the first that cannot be read
     */
    freeBusy(): FreeBusy[] {
        return this.#component
            .components()
            .filter((component) => component.name() === FREE_BUSY)
            .map((component) => FreeBusy.read(component));
    }

    /**
     * The instants its events' alarms fire at within `window`, in order: an alarm set from a time
     * for each time the event happens, as {@link Calendar.occurrences} expands them with `lookup`,
     * and one set at a moment once; each with its repeats. An alarm may fire in the window for a
     * time outside it, and is answered all the same. A cancelled event's alarms do not fire. The
     * work is bounded whatever the file says, and the answer says where a bound cut it short. An
     * event is passed over as {@link Calendar.occurrences} passes one over.
     */
    alarms(window: Window, lookup: (name: string) => string | undefined): Alarms {
        return fired(this.#component, window, lookup);
    }

    /**
     * The stretches its events take within `window`, as {@link Calendar.occurrences} expands them
     * with `lookup`: of each event that is not `TRANSPARENT` and not `CANCELLED`, each time cut to
     * the window, `BUSY-TENTATIVE` where it is `TENTATIVE` and `BUSY` otherwise, those of one type
     * that overlap or touch merged into one.
     *
     * An event is passed over as {@link Calendar.occurrences} passes one over. Nobody knows what
     * time it takes, so {@link Busy.periods} then refuses rather than call it free, and
     * {@link Busy.atLeast} is what is known to be taken.
     */
    busy(window: Window, lookup: (name: string) => string | undefined): Busy {
        return busy(this.occurrences(window, lookup), window);
    }

    /**
     * The times its events happen within `window`, in the order they start: each recurrence
     * expanded on the wall clock of its start, its `EXDATE`s taken out and its overrides put in,
     * each `TZID` read as the calendar's own `VTIMEZONE` defines it, or else as the IANA zone
     * `lookup` answers for the name. The work is bounded whatever the file says, and the answer
     * says where a bound cut it short.
     *
     * An event is passed over, and {@link Expansion.unread} says why, where it cannot be read, as
     * {@link Calendar.events} says; as `zone` where a `TZID` in it names a zone neither the calendar
     * nor `lookup` has, on the line that names it; and as `value` where a `VTIMEZONE` it uses cannot
     * be read.
     */
    occurrences(window: Window, lookup: (name: string) => string | undefined): Expansion {
        return expand(this.#component, window, lookup);
    }

    /**
     * The same calendar with a `VTIMEZONE` for each zone its events' `TZID`s name that it does not
     * define, from the IANA zone `lookup` answers for the name, covering the years the events'
     * times in it are written in; see {@link timeZone}.
     *
     * @throws {IcalError} `zone` where `lookup` does not know a name, `year` where a time is
     *   outside the years 0 to 9999
     */
    withTimeZones(lookup: (name: string) => string | undefined): Calendar {
        const held = this.#component.components();
        const defined = new Set(
            held
                .filter((component) => component.name() === TIME_ZONE)
                .map((component) => component.find('TZID')?.asText()),
        );
        const zones = [...yearsNamed(this.#component)]
            .filter(([name]) => !defined.has(name))
            // In the order of their bytes in UTF-8, as the crate's map of names holds them.
            .sort(([one], [other]) => byBytes(one, other))
            .map(([name, [first, last]]) => {
                const known = lookup(name);
                if (known === undefined) {
                    throw new IcalError('zone');
                }
                return timeZone(name, known, first, last);
            });
        // After the zones it starts with and before all else, as zones are read before the times in them.
        let before = 0;
        while (held[before]?.name() === TIME_ZONE) {
            before++;
        }
        return new Calendar(
            new Component(
                this.#component.name(),
                this.#component.properties(),
                [...held.slice(0, before), ...zones, ...held.slice(before)],
                this.#component.place(),
            ),
        );
    }

    /**
     * The file it is written as: content lines folded at 75 octets of UTF-8, each ended with `\r\n`.
     *
     * @throws {IcalError} `name` where a name is not letters, digits and `-`, and `control` where a
     *   value written as it is holds a control character but the tab
     */
    write(): string {
        return written(this.#component);
    }
}
