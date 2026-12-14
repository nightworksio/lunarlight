// A file read into components, within its limits, as the Rust crate reads one.
//
// A line ends at `\r\n`, `\n` or a lone `\r`, and one that starts with a space or a tab continues
// the one before it. Lines are joined before they are read as UTF-8, because some writers fold in
// the middle of a character. Each content line is read as RFC 5545's grammar writes it: a name of
// letters, digits and `-`, parameters each with one or more values, quoted or not, and a value, no
// control character but the tab in any of them. Each limit is held as the file is read.

import { cut, joined, textOf, trimmed, upper, utf8 } from '@nightworksio/lunarlight-bytes';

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

/** The name at the start of a text. */
const LEADING_NAME = /^[A-Za-z0-9-]+/u;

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
    readonly line: number;
    readonly properties: Property[];
    readonly components: Component[];
}

/**
 * The lines of `bytes` as they are written, each without its end: `\r\n`, `\n`, or a `\r` alone.
 * What follows the last line end is a line too, which is empty where the file ends with one, and an
 * empty line holds nothing.
 */
function* physical(bytes: Uint8Array): Generator<Uint8Array> {
    let start = 0;
    for (const [at, byte] of bytes.entries()) {
        if (byte === 0x0a && bytes[at - 1] === 0x0d) {
            // The `\n` of a `\r\n` ends no line of its own: the `\r` ended it.
            start = at + 1;
        } else if (byte === 0x0d || byte === 0x0a) {
            yield bytes.subarray(start, at);
            start = at + 1;
        }
    }
    yield bytes.subarray(start);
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
    line(bytes: Uint8Array, number: number): void {
        const text = textOf(bytes);
        if (text === undefined) {
            throw new IcalError('not_text', number);
        }
        const property = this.#property(text, number);
        switch (property.name()) {
            case 'BEGIN':
                this.#begin(property.value(), number);
                break;
            case 'END':
                this.#end(property.value(), number);
                break;
            default:
                this.#add(property, number);
        }
    }

    /** Adds `property` to the last component begun. */
    #add(property: Property, number: number): void {
        const last = this.open.at(-1);
        if (last === undefined) {
            throw new IcalError('outside', number);
        }
        this.#properties += 1;
        if (this.#properties > this.#limits.mostProperties()) {
            throw new IcalError('too_many_properties', number, this.#limits.mostProperties());
        }
        last.properties.push(property);
    }

    /** Begins the component `value` names. */
    #begin(value: string, number: number): void {
        const name = componentName(value, number);
        if (this.open.length === 0 && name !== CALENDAR) {
            throw new IcalError('not_calendar', number);
        }
        if (this.open.length >= this.#limits.mostDepth()) {
            throw new IcalError('too_deep', number, this.#limits.mostDepth());
        }
        this.#components += 1;
        if (this.#components > this.#limits.mostComponents()) {
            throw new IcalError('too_many_components', number, this.#limits.mostComponents());
        }
        this.open.push({ name, line: number, properties: [], components: [] });
    }

    /** Ends the component `value` names, which is the last begun. */
    #end(value: string, number: number): void {
        const name = componentName(value, number);
        const ended = this.open.pop();
        if (ended?.name !== name) {
            throw new IcalError('mismatched', number);
        }
        const component = new Component(ended.name, ended.properties, ended.components, ended.line);
        const parent = this.open.at(-1);
        if (parent === undefined) {
            this.done.push(component);
        } else {
            parent.components.push(component);
        }
    }

    /** The property `text` writes, its parameter values counted. */
    #property(text: string, number: number): Property {
        const syntax = (): never => {
            throw new IcalError('syntax', number);
        };
        let rest = text;
        const name = LEADING_NAME.exec(rest)?.[0] ?? syntax();
        rest = rest.slice(name.length);
        const params: Param[] = [];
        while (rest.startsWith(';')) {
            const paramName = LEADING_NAME.exec(rest.slice(1))?.[0] ?? syntax();
            rest = rest.slice(1 + paramName.length);
            if (!rest.startsWith('=')) {
                syntax();
            }
            rest = rest.slice(1);
            const values: string[] = [];
            let more = true;
            while (more) {
                const [value, after] = paramValue(rest) ?? syntax();
                values.push(paramRead(value));
                this.#params += 1;
                if (this.#params > this.#limits.mostParams()) {
                    throw new IcalError('too_many_params', number, this.#limits.mostParams());
                }
                more = after.startsWith(',');
                rest = more ? after.slice(1) : after;
            }
            params.push(new Param(upper(paramName), values));
        }
        if (!rest.startsWith(':')) {
            syntax();
        }
        const value = rest.slice(1);
        if (controlled(value)) {
            syntax();
        }
        return new Property(upper(name), params, value, number);
    }
}

/**
 * The name of the component a `BEGIN` or an `END` names, in upper case. Blanks around it are passed
 * over, as a writer that leaves one after it means nothing by it.
 */
function componentName(value: string, number: number): string {
    const name = trimmed(value, ' \t');
    if (!NAME.test(name)) {
        throw new IcalError('syntax', number);
    }
    return upper(name);
}

/** A parameter's value at the start of `rest`, quoted or not, without its quotes, and what follows it. */
function paramValue(rest: string): readonly [string, string] | undefined {
    let value: string;
    let after: string;
    if (rest.startsWith('"')) {
        const quoted = cut(rest.slice(1), '"');
        if (quoted === undefined) {
            return undefined;
        }
        [value, after] = quoted;
    } else {
        // A value unquoted runs to the first character that ends one, or to the end of the line:
        // the first run of others, which is at the start, if only of none.
        after = rest.replace(/[^;:,"]*/u, '');
        // A quote within it is refused before it is counted, as it would be refused after.
        if (after.startsWith('"')) {
            return undefined;
        }
        value = rest.slice(0, rest.length - after.length);
    }
    return controlled(value) ? undefined : [value, after];
}

/** A content line as its physical lines are read: those so far, their bytes, and its first line's number. */
interface Held {
    readonly parts: Uint8Array[];
    size: number;
    readonly line: number;
}

/**
 * Adds `line`, numbered `number`, which starts with a blank, to the content line `held` as its
 * continuation, the blank dropped. A line of blanks alone where none is held is passed over, and
 * any other such line is refused.
 *
 * @throws {IcalError} `syntax` where none is held, and `line_too_long` past `most` bytes
 */
function continued(held: Held | undefined, line: Uint8Array, number: number, most: number): void {
    if (held === undefined) {
        if (line.every((byte) => BLANKS.has(byte))) {
            return;
        }
        throw new IcalError('syntax', number);
    }
    if (held.size + line.length - 1 > most) {
        throw new IcalError('line_too_long', held.line, most);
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
    const marked = bytes[0] === 0xef && bytes[1] === 0xbb && bytes[2] === 0xbf;
    let held: Held | undefined;
    let number = 0;
    const flush = (): void => {
        if (held !== undefined) {
            tree.line(joined(held.parts), held.line);
        }
        held = undefined;
    };
    for (const line of physical(marked ? bytes.subarray(3) : bytes)) {
        number += 1;
        const first = line[0];
        if (first === undefined) {
            flush();
        } else if (BLANKS.has(first)) {
            continued(held, line, number, most);
        } else {
            flush();
            if (line.length > most) {
                throw new IcalError('line_too_long', number, most);
            }
            held = { parts: [line], size: line.length, line: number };
        }
    }
    flush();
    const open = tree.open.at(-1);
    if (open !== undefined) {
        throw new IcalError('unclosed', open.line);
    }
    if (tree.done.length === 0) {
        throw new IcalError('empty');
    }
    return tree.done;
}
