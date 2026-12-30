// A calendar as RFC 5545 nests it: components that hold properties and further components, and
// properties that hold parameters and a value.
//
// What a file says is held as it is written, a value escaped as it was, so a component that
// nothing here types, a `VTODO` or an `X-` component, is read and written again whole. Names are
// held in upper case, as RFC 5545 reads them in any. Every part is held in a private field, so
// neither a log of one nor `JSON.stringify` shows what a value says.

import { sameAscii, upper } from '@nightworksio/lunarlight-shared';
import type { Place } from '@nightworksio/lunarlight-lines';

import { escaped, unescaped, unescapedList } from './text.ts';

/** A parameter of a property: its name and its values, as RFC 6868 reads them, quotes taken off. */
export class Param {
    readonly #name: string;
    readonly #values: readonly string[];

    /** @internal */
    constructor(name: string, values: readonly string[]) {
        this.#name = name;
        this.#values = values;
    }

    /** Its name, in upper case. */
    name(): string {
        return this.#name;
    }

    /** Its values, in the order they are written. A parameter read has at least one, which may be empty. */
    values(): readonly string[] {
        return this.#values;
    }

    /** Its first value. */
    value(): string {
        return this.#values[0] ?? '';
    }
}

/** A property: its name, its parameters, and its value as it is written. */
export class Property {
    readonly #name: string;
    readonly #params: readonly Param[];
    readonly #value: string;
    readonly #place: Place | undefined;

    /** @internal */
    constructor(name: string, params: readonly Param[], value: string, place?: Place) {
        this.#name = name;
        this.#params = params;
        this.#value = value;
        this.#place = place;
    }

    /**
     * The property `name` with `value` written as it is: a URL, a code such as `PUBLISH`, a
     * recurrence rule, or a value already escaped. Writing refuses one that holds a control
     * character but the tab, as it would end its line early.
     */
    static raw(name: string, value: string): Property {
        return new Property(upper(name), [], value);
    }

    /**
     * The property `name` with the text `text`, escaped as {@link escaped} escapes it, so that it
     * never ends its line.
     */
    static text(name: string, text: string): Property {
        return Property.raw(name, escaped(text));
    }

    /** The property `name` with a list of texts, each escaped, `,` between them, as `CATEGORIES` holds them. */
    static texts(name: string, texts: readonly string[]): Property {
        return Property.raw(name, texts.map(escaped).join(','));
    }

    /**
     * The same property with the parameter `name` and its `values` after the parameters it has. Each
     * value is written as RFC 6868 writes it, and quoted where it must be, so none ends its line or
     * its parameter.
     */
    withParam(name: string, values: readonly string[]): Property {
        return new Property(
            this.#name,
            [...this.#params, new Param(upper(name), [...values])],
            this.#value,
            this.#place,
        );
    }

    /** Its name, in upper case. */
    name(): string {
        return this.#name;
    }

    /** Its parameters, in the order they are written. */
    params(): readonly Param[] {
        return this.#params;
    }

    /** Its first parameter named `name`, in any case. */
    findParam(name: string): Param | undefined {
        return this.#params.find((param) => sameAscii(param.name(), name));
    }

    /** Its value as it is written, escapes and all. */
    value(): string {
        return this.#value;
    }

    /** Its value read as a text, its escapes taken out. */
    asText(): string {
        return unescaped(this.#value);
    }

    /** Its value read as a list of texts, cut at each `,` that is not escaped, each with its escapes taken out. */
    asTexts(): string[] {
        return unescapedList(this.#value);
    }

    /**
     * Where it was read from: the first byte of its content line, and the line that starts on;
     * nothing for one that was made rather than read.
     */
    place(): Place | undefined {
        return this.#place;
    }

    /** The line it was read from, counted from one; nothing for one that was made rather than read. */
    line(): number | undefined {
        return this.#place?.line;
    }
}

/** A component: its name, its properties and the components it holds, each in the order they are written. */
export class Component {
    readonly #name: string;
    readonly #properties: readonly Property[];
    readonly #components: readonly Component[];
    readonly #place: Place | undefined;

    /** An empty component named `name`, such as `VEVENT`; the rest is for a reader. */
    constructor(
        name: string,
        properties: readonly Property[] = [],
        components: readonly Component[] = [],
        place?: Place,
    ) {
        this.#name = upper(name);
        this.#properties = properties;
        this.#components = components;
        this.#place = place;
    }

    /** The same component with `property` after its properties. */
    withProperty(property: Property): Component {
        return new Component(
            this.#name,
            [...this.#properties, property],
            this.#components,
            this.#place,
        );
    }

    /** The same component with `component` after the components it holds. */
    withComponent(component: Component): Component {
        return new Component(
            this.#name,
            this.#properties,
            [...this.#components, component],
            this.#place,
        );
    }

    /** Its name, in upper case. */
    name(): string {
        return this.#name;
    }

    /** Its properties, in the order they are written. */
    properties(): readonly Property[] {
        return this.#properties;
    }

    /** Its first property named `name`, in any case. */
    find(name: string): Property | undefined {
        return this.#properties.find((property) => sameAscii(property.name(), name));
    }

    /** Every property named `name`, in any case, in order. */
    findAll(name: string): Property[] {
        return this.#properties.filter((property) => sameAscii(property.name(), name));
    }

    /** The components it holds, in the order they are written. */
    components(): readonly Component[] {
        return this.#components;
    }

    /**
     * Where its `BEGIN` was read from: the first byte of that content line, and the line it starts
     * on; nothing for one that was made rather than read.
     */
    place(): Place | undefined {
        return this.#place;
    }

    /** The line its `BEGIN` was read from, counted from one; nothing for one that was made rather than read. */
    line(): number | undefined {
        return this.#place?.line;
    }
}
