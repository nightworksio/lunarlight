// A value a caller writes as JSON, as the Rust crate's `New` is, and written as compact JSON as
// `New::compact` writes it, or over lines as `New::indented` does.

import { inspectedAs } from '@nightworksio/lunarlight-secret';

import { JsonError } from './error.ts';
import { Style } from './style.ts';

/**
 * What each level of a value written over lines is indented by, as the Rust crate's `Indent` is:
 * a whole number of spaces, at most {@link MOST_INDENT}, or a tab.
 */
export type Indent = number | 'tab';

/**
 * The most spaces an {@link Indent} is, as the Rust crate's `MOST_INDENT` is: what a level of a
 * file kept by hand is indented by is two, four or eight, and an indent read from a settings file
 * or an editor's options is refused past it rather than written.
 */
export const MOST_INDENT = 16;

/** A number as JSON spells one, and nothing else. */
const NUMBER = /^-?(?:0|[1-9]\d*)(?:\.\d+)?(?:[eE][+-]?\d+)?$/;

/**
 * `written`, where JSON spells a number so.
 *
 * @throws {JsonError} `spelling` where it does not, on the first line
 * @internal
 */
export function spelled(written: string): string {
    if (!NUMBER.test(written)) {
        throw new JsonError('spelling', 1, 0);
    }
    return written;
}

/**
 * What one level of `indent` is.
 *
 * @throws {JsonError} `too_wide` for more than {@link MOST_INDENT} spaces, as the Rust crate's
 *     `Indent::spaces` refuses them
 * @throws {RangeError} for a number of spaces that is not a whole one from 0
 * @internal
 */
export function step(indent: Indent): string {
    if (indent === 'tab') {
        return '\t';
    }
    if (!Number.isInteger(indent) || indent < 0) {
        throw new RangeError('an indent is a whole number of spaces from 0, or a tab');
    }
    if (indent > MOST_INDENT) {
        throw new JsonError('too_wide', 1, 0, MOST_INDENT);
    }
    return ' '.repeat(indent);
}

/** How each line of a value written over lines ends, as the Rust crate's `LineEnd` says. */
export type LineEnd = 'lf' | 'crlf';

/**
 * What a {@link NewValue} holds, by its kind.
 *
 * @internal
 */
export type Held =
    | { readonly kind: 'null' }
    | { readonly kind: 'bool'; readonly value: boolean }
    | { readonly kind: 'number' | 'string' | 'raw'; readonly text: string }
    | { readonly kind: 'array'; readonly items: readonly NewValue[] }
    | { readonly kind: 'object'; readonly members: readonly (readonly [string, NewValue])[] };

/**
 * A value a caller writes as JSON: `null`, a bool, a number spelled as it is to be written, a
 * string, an array, an object whose members keep their order and a key given twice, or a value
 * written as JSON already. Its JSON and what Node's inspector prints show its kind alone: it may be
 * a credential on its way into a file.
 *
 * A number is read where it is made, so a text handed over as a number is one number and nothing
 * more: none adds members of its own to a document or an envelope.
 */
export class NewValue {
    readonly #held: Held;

    private constructor(held: Held) {
        this.#held = held;
    }

    /**
     * What `value` holds, for an edit that writes it in a document's own style.
     *
     * @internal
     */
    static held(value: NewValue): Held {
        return value.#held;
    }

    /** `null`. */
    static null(): NewValue {
        return new NewValue({ kind: 'null' });
    }

    /** `true` or `false`. */
    static bool(value: boolean): NewValue {
        return new NewValue({ kind: 'bool', value });
    }

    /**
     * A number, as it is to be written: `-0`, `12`, `1.50`, `6.02e23`.
     *
     * @throws {JsonError} `spelling` where JSON does not spell a number so, as the Rust crate's
     *     `New::number` refuses it
     */
    static number(written: string): NewValue {
        return new NewValue({ kind: 'number', text: spelled(written) });
    }

    /** A string, as it reads. */
    static string(text: string): NewValue {
        return new NewValue({ kind: 'string', text });
    }

    /** An array of these. */
    static array(items: readonly NewValue[]): NewValue {
        return new NewValue({ kind: 'array', items: [...items] });
    }

    /** An array of the strings `texts`, in their order, as the Rust crate's `New::strings` is. */
    static strings(texts: readonly string[]): NewValue {
        return NewValue.array(texts.map((text) => NewValue.string(text)));
    }

    /** An object of these, its members in this order; a key given twice is written twice. */
    static object(members: readonly (readonly [string, NewValue])[]): NewValue {
        return new NewValue({ kind: 'object', members: [...members] });
    }

    /**
     * A value written as JSON already, put in as it is, as the Rust crate's `New::Raw` is: it is
     * not read where it is made, so it is for text the caller wrote as JSON itself. An edit reads
     * it before it writes it; {@link compact} and {@link indented} write it unread.
     */
    static raw(text: string): NewValue {
        return new NewValue({ kind: 'raw', text });
    }

    /**
     * The value written as compact JSON, as `JSON.stringify` writes it: on one line with no space,
     * an object's members in the order given, and strings as `quoted` writes them. A number
     * and a raw value are written as they are given, unread.
     *
     * The values are walked with a list of their own, and not by a call for each, so that an array
     * nested as deep as memory holds is written, as the crate writes it, and no depth reaches the
     * stack.
     */
    compact(): string {
        return Style.compact().spell(this);
    }

    /**
     * The value laid out over lines, as the Rust crate's `New::indented` writes it, as most tools
     * write a JSON file and `JSON.stringify(value, null, 2)` writes it: each member and element on
     * a line of its own, ended by `lineEnd` and indented by `indent` for each level, `": "` after
     * each key, `[]` and `{}` for an array and an object with nothing in them, and strings as
     * `quoted` writes them. No line end follows the value, and a number and a raw value are
     * written as they are given, unread.
     *
     * The values are walked with a list of their own, as {@link compact} walks them, so no depth
     * reaches the stack.
     *
     * @throws {JsonError} `too_wide` for an indent of more than {@link MOST_INDENT} spaces
     * @throws {RangeError} for one that is not a whole number of spaces from 0
     */
    indented(indent: Indent = 2, lineEnd: LineEnd = 'lf'): string {
        return Style.indented(indent, lineEnd).spell(this);
    }

    /** Its kind alone. */
    toJSON(): { readonly kind: string } {
        return { kind: this.#held.kind };
    }
}

inspectedAs(NewValue, 'NewValue', (one) => one.toJSON());
