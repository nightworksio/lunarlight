// Writing messages for a locale.
import { Tag } from '@nightworksio/lunarlight-locale';
import { wellFormed } from '@nightworksio/lunarlight-shared';

import { MOST_CALLS } from './bounds.ts';
import { nfc } from './chars.ts';
import type { MessageError } from './error.ts';
import {
    Bridge,
    type FormatFunction,
    type Functions,
    type Held,
    type MessageFunction,
    type Value,
    given,
    named,
} from './function.ts';
import { type Message, treeOf } from './message.ts';
import { type FormattedPart, MOST_BYTES, Writing } from './writing.ts';

/** How a {@link Formatter} writes. */
export interface FormatterOptions {
    /**
     * Whether the characters are written that keep the direction of a value from moving the text
     * around it. Where it is not given they are, in MF2 and not in MF1. A page has its own way: the
     * `dir` of an element.
     */
    readonly isolate?: boolean;
    /** The application's own functions, by their names. */
    readonly functions?: Functions;
}

/** A message that was written: its text, its parts and what was wrong. */
export class Formatted {
    readonly #text: string;
    readonly #parts: readonly (string | FormattedPart)[];
    readonly #errors: readonly MessageError[];

    /** @internal */
    constructor(writing: Writing) {
        this.#text = writing.text;
        this.#parts = writing.parts;
        this.#errors = writing.errors;
    }

    /**
     * Its parts. Text is a string, and every other part an object with one of `value`, `isolate`,
     * `fallback`, `open`, `close` and `standalone`, and where there are any its `id`, `direction`
     * and `options`.
     */
    parts(): (string | FormattedPart)[] {
        return [...this.#parts];
    }

    /** What was wrong, each its kind and its place. */
    errors(): MessageError[] {
        return [...this.#errors];
    }

    /** Its text: all its parts together. A markup is no text, and a value there is none of is its source in braces. */
    toString(): string {
        return this.#text;
    }
}

/**
 * Writes messages for a locale.
 *
 * There is always an answer: what could not be written has its source in the place of it, in
 * braces, and what was wrong is in its errors.
 *
 * A number and a list are written as the locale writes them, from the data of ICU4X that the Rust
 * crate writes them with, and a date by the runtime's `Intl.DateTimeFormat`, whose release of CLDR
 * can write one otherwise. {@link Formatter.localizes} says so.
 */
export class Formatter {
    /** How many bytes of values are written before the rest are left out. A short message can use a long value very often. */
    static readonly MOST_BYTES: number = MOST_BYTES;

    /**
     * How many times one message calls the application's functions, to format a value or to select
     * by one: a call past it is not made, and is a `too_many_calls` error.
     */
    static readonly MOST_CALLS: number = MOST_CALLS;

    readonly #tag: Tag;
    readonly #isolate: boolean | undefined;
    readonly #functions: ReadonlyMap<string, MessageFunction | FormatFunction>;

    /**
     * A formatter for `locale`.
     *
     * @throws TagError where `locale` is no language tag
     * @throws TypeError where a function is neither a function nor an object with `format` and
     *     `select`
     */
    constructor(locale: string, { isolate, functions = {} }: FormatterOptions = {}) {
        this.#tag = Tag.parse(locale);
        this.#isolate = isolate;
        this.#functions = named(functions);
    }

    /**
     * Whether a number, a list and a date are written as the locale writes them, as the Rust crate
     * writes them with its features `numbers`, `lists` and `dates`. They are.
     */
    static localizes(): boolean {
        return true;
    }

    /**
     * `message`, written with `values`, by name.
     *
     * @throws TypeError|RangeError where a value is none a message takes
     * @throws whatever the functions threw, once the message is written
     */
    format(message: Message, values: Readonly<Record<string, Value>> = {}): Formatted {
        const named = new Map<string, Held>();
        for (const [name, value] of Object.entries(values)) {
            named.set(nfc(wellFormed(name)), given(value));
        }
        const bridge = new Bridge(this.#functions);
        const writing = Writing.format(treeOf(message), this.#tag, named, this.#isolate, bridge);
        if (bridge.thrown !== undefined) {
            throw bridge.thrown.error;
        }
        return new Formatted(writing);
    }
}
