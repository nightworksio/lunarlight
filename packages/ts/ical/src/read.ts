// A file read into components, within its limits, as the Rust crate reads one.
//
// A line ends at `\r\n`, `\n` or a lone `\r`, and one that starts with a space or a tab continues
// the one before it. Lines are joined before they are read as UTF-8, because some writers fold in
// the middle of a character. Each content line is read as RFC 5545's grammar writes it: a name of
// letters, digits and `-`, parameters each with one or more values, quoted or not, and a value, no
// control character but the tab in any of them. Each limit is held as the file is read.

import { joined, textOf, trimmed, upper, utf8 } from '@nightworksio/lunarlight-shared';
import { Place } from '@nightworksio/lunarlight-lines';

import { IcalError } from './error.ts';
import type { Limits } from './limits.ts';
import { controlled, paramRead } from './text.ts';
import { Component, Param, Property } from './tree.ts';

/** The name every component outside every other has. */
export const CALENDAR = 'VCALENDAR';

/** A name: letters, digits and `-`, at least one. */
const NAME = /^[A-Za-z0-9-]+$/u;

/** Whether `name` is a name RFC 5545 writes: letters, digits and `-`, at least one. */
export function isName(name: string): boolean {
    return NAME.test(name);
}

/** The name at the place a text is read from. */
const NEXT_NAME = /[A-Za-z0-9-]+/uy;

/** The characters an unquoted value of a parameter may hold, from the place a text is read from. */
const UNQUOTED = /[^;:,"]*/uy;

/** A space and a tab, the bytes a fold starts with. */
const BLANKS = new Set([0x20, 0x09]);

/**
 * `text` as bytes of UTF-8, each half of a character, which no UTF-8 holds, written as a byte that
 * is no UTF-8 either, so that the line it is on is refused as `not_text` as Rust refuses a byte
 * that is none.
 */
export function bytesOf(text: string): Uint8Array {
    const pieces = text.split(/([\uD800-\uDFFF])/u);
    return joined(
        pieces.map((piece, index) => (index % 2 === 1 ? Uint8Array.of(0xff) : utf8(piece))),
    );
}

/** A component begun and not yet ended. */
interface Open {
    readonly name: string;
    readonly place: Place;
    readonly properties: Property[];
    readonly components: Component[];
}

/**
 * The lines of `bytes` as they are written, each without its end: `\r\n`, `\n`, or a `\r` alone,
 * each with the byte it starts at. What follows the last line end is a line too, which is empty
 * where the file ends with one, and an empty line holds nothing.
 */
function* physical(bytes: Uint8Array): Generator<readonly [number, Uint8Array]> {
    let start = 0;
    for (const [at, byte] of bytes.entries()) {
        if (byte === 0x0a && bytes[at - 1] === 0x0d) {
            // The `\n` of a `\r\n` ends no line of its own: the `\r` ended it.
            start = at + 1;
        } else if (byte === 0x0d || byte === 0x0a) {
            yield [start, bytes.subarray(start, at)];
            start = at + 1;
        }
    }
    yield [start, bytes.subarray(start)];
}

/** The components read so far, and what has been counted. */
class Tree {
    readonly #limits: Limits;
    readonly open: Open[] = [];
    readonly done: Component[] = [];
    #components = 0;
    #properties = 0;
    #params = 0;

    constructor(limits: Limits) {
        this.#limits = limits;
    }

    /** Reads one content line into the tree. */
    line(bytes: Uint8Array, place: Place): void {
        const text = textOf(bytes);
        if (text === undefined) {
            throw new IcalError('not_text', place);
        }
        const property = this.#property(text, place);
        switch (property.name()) {
            case 'BEGIN':
                this.#begin(property.value(), place);
                break;
            case 'END':
                this.#end(property.value(), place);
                break;
            default:
                this.#add(property, place);
        }
    }

    /** Adds `property` to the last component begun. */
    #add(property: Property, place: Place): void {
        const last = this.open.at(-1);
        if (last === undefined) {
            throw new IcalError('outside', place);
        }
        this.#properties += 1;
        if (this.#properties > this.#limits.mostProperties()) {
            throw new IcalError('too_many_properties', place, this.#limits.mostProperties());
        }
        last.properties.push(property);
    }

    /** Begins the component `value` names. */
    #begin(value: string, place: Place): void {
        const name = componentName(value, place);
        if (this.open.length === 0 && name !== CALENDAR) {
            throw new IcalError('not_calendar', place);
        }
        if (this.open.length >= this.#limits.mostDepth()) {
            throw new IcalError('too_deep', place, this.#limits.mostDepth());
        }
        this.#components += 1;
        if (this.#components > this.#limits.mostComponents()) {
            throw new IcalError('too_many_components', place, this.#limits.mostComponents());
        }
        this.open.push({ name, place, properties: [], components: [] });
    }

    /** Ends the component `value` names, which is the last begun. */
    #end(value: string, place: Place): void {
        const name = componentName(value, place);
        const ended = this.open.pop();
        if (ended?.name !== name) {
            throw new IcalError('mismatched', place);
        }
        const component = new Component(
            ended.name,
            ended.properties,
            ended.components,
            ended.place,
        );
        const parent = this.open.at(-1);
        if (parent === undefined) {
            this.done.push(component);
        } else {
            parent.components.push(component);
        }
    }

    /** The property `text` writes, its parameter values counted. */
    #property(text: string, place: Place): Property {
        const syntax = (): never => {
            throw new IcalError('syntax', place);
        };
        const line = new Line(text);
        const name = line.name() ?? syntax();
        const params: Param[] = [];
        while (line.eat(';')) {
            const paramName = line.name() ?? syntax();
            if (!line.eat('=')) {
                syntax();
            }
            const values: string[] = [];
            do {
                values.push(paramRead(line.paramValue() ?? syntax()));
                this.#params += 1;
                if (this.#params > this.#limits.mostParams()) {
                    throw new IcalError('too_many_params', place, this.#limits.mostParams());
                }
            } while (line.eat(','));
            params.push(new Param(upper(paramName), values));
        }
        if (!line.eat(':')) {
            syntax();
        }
        const value = line.rest();
        if (controlled(value)) {
            syntax();
        }
        return new Property(upper(name), params, value, place);
    }
}

/**
 * The name of the component a `BEGIN` or an `END` names, in upper case. Blanks around it are passed
 * over, as a writer that leaves one after it means nothing by it.
 */
function componentName(value: string, place: Place): string {
    const name = trimmed(value, ' \t');
    if (!NAME.test(name)) {
        throw new IcalError('syntax', place);
    }
    return upper(name);
}

/**
 * A content line read from the left, by the place the next part starts at. What is left of it is
 * never cut off into a text of its own before its value is read, as a line may hold as many
 * parameter values as it has characters.
 */
class Line {
    readonly #text: string;
    #at = 0;

    constructor(text: string) {
        this.#text = text;
    }

    /** What is left of the line. */
    rest(): string {
        return this.#text.slice(this.#at);
    }

    /** Takes `mark`, one character, where it is next, and says whether it was. */
    eat(mark: string): boolean {
        const next = this.#text.startsWith(mark, this.#at);
        if (next) {
            this.#at += 1;
        }
        return next;
    }

    /** Takes a name, letters, digits and `-`, at least one. */
    name(): string | undefined {
        NEXT_NAME.lastIndex = this.#at;
        const name = NEXT_NAME.exec(this.#text)?.[0];
        this.#at += name?.length ?? 0;
        return name;
    }

    /** Takes a parameter's value, quoted or not, without its quotes. */
    paramValue(): string | undefined {
        const quoted = this.eat('"');
        const from = this.#at;
        let end: number;
        if (quoted) {
            end = this.#text.indexOf('"', from);
            if (end < 0) {
                return undefined;
            }
            this.#at = end + 1;
        } else {
            // It matches at every place, if only none, and ends where it is left.
            UNQUOTED.lastIndex = from;
            UNQUOTED.test(this.#text);
            end = UNQUOTED.lastIndex;
            // A quote within it is refused before it is counted, as it would be refused after.
            if (this.#text.startsWith('"', end)) {
                return undefined;
            }
            this.#at = end;
        }
        const value = this.#text.slice(from, end);
        return controlled(value) ? undefined : value;
    }
}

/** A content line as its physical lines are read: those so far, their bytes, and where it starts. */
interface Held {
    readonly parts: Uint8Array[];
    size: number;
    readonly place: Place;
}

/**
 * Adds `line`, at `place`, which starts with a blank, to the content line `held` as its
 * continuation, the blank dropped. A line of blanks alone where none is held is passed over, and
 * any other such line is refused.
 *
 * @throws {IcalError} `syntax` where none is held, and `line_too_long` past `most` bytes
 */
function continued(held: Held | undefined, line: Uint8Array, place: Place, most: number): void {
    if (held === undefined) {
        if (line.every((byte) => BLANKS.has(byte))) {
            return;
        }
        throw new IcalError('syntax', place);
    }
    if (held.size + line.length - 1 > most) {
        throw new IcalError('line_too_long', held.place, most);
    }
    held.parts.push(line.subarray(1));
    held.size += line.length - 1;
}

/**
 * The components outside every other that `bytes` holds, each a `VCALENDAR`, read within `limits`.
 *
 * @throws {IcalError} which limit the file passed or what in it is not RFC 5545, and on which line
 */
export function components(bytes: Uint8Array, limits: Limits): Component[] {
    if (bytes.length > limits.mostBytes()) {
        throw new IcalError('too_large', undefined, limits.mostBytes());
    }
    const most = limits.mostLineBytes();
    const tree = new Tree(limits);
    // A byte order mark is passed over, and counted among the bytes before a line all the same.
    const marked = bytes[0] === 0xef && bytes[1] === 0xbb && bytes[2] === 0xbf ? 3 : 0;
    let held: Held | undefined;
    let number = 0;
    const flush = (): void => {
        if (held !== undefined) {
            tree.line(joined(held.parts), held.place);
        }
        held = undefined;
    };
    for (const [start, line] of physical(bytes.subarray(marked))) {
        number += 1;
        const place = new Place(marked + start, number);
        const first = line[0];
        if (first === undefined) {
            flush();
        } else if (BLANKS.has(first)) {
            continued(held, line, place, most);
        } else {
            flush();
            if (line.length > most) {
                throw new IcalError('line_too_long', place, most);
            }
            held = { parts: [line], size: line.length, place };
        }
    }
    flush();
    const open = tree.open.at(-1);
    if (open !== undefined) {
        throw new IcalError('unclosed', open.place);
    }
    if (tree.done.length === 0) {
        throw new IcalError('empty');
    }
    return tree.done;
}
