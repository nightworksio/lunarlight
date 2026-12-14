// A value a caller writes as JSON, as the Rust crate's `New` is, and written as compact JSON as
// `New::compact` writes it, or over lines as `New::indented` does.

import { inspectedAs } from '@nightworksio/lunarlight-secret';

import { Style } from './style.ts';

/**
 * What each level of a value written over lines is indented by, as the Rust crate's `Indent` is:
 * a whole number of spaces, or a tab.
 */
export type Indent = number | 'tab';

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

    /** A number, as it is to be written: `-0`, `12`, `1.50`, `6.02e23`. */
    static number(written: string): NewValue {
        return new NewValue({ kind: 'number', text: written });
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

    /** A value written as JSON already, put in as it is. */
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
        return Style.compact().spell(this, '');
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
     */
    indented(indent: Indent = 2, lineEnd: LineEnd = 'lf'): string {
        const style = Style.indented(indent, lineEnd);
        return style.spell(this, style.lead);
    }

    /** Its kind alone. */
    toJSON(): { readonly kind: string } {
        return { kind: this.#held.kind };
    }
}

inspectedAs(NewValue, 'NewValue', (one) => one.toJSON());
