// A `VCALENDAR`: the component a calendar file is, read and written whole.

import { IcalError } from './error.ts';
import { EVENT, Event } from './event.ts';
import { Limits } from './limits.ts';
import { CALENDAR, bytesOf, components } from './read.ts';
import { Component, Property } from './tree.ts';
import { written } from './write.ts';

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
            throw new IcalError('several', second?.component().line());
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

    /** The component it is, its properties and all it holds. */
    component(): Component {
        return this.#component;
    }

    /**
     * Each event it holds, in order.
     *
     * @throws {IcalError} as {@link Event.read}, for the first event that cannot be read
     */
    events(): Event[] {
        return this.#component
            .components()
            .filter((component) => component.name() === EVENT)
            .map((component) => Event.read(component));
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
