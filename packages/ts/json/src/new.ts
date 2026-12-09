// A value a caller writes as JSON, as the Rust crate's `New` is, and written as compact JSON as
// `New::compact` writes it.

import { inspectedAs } from '@nightworksio/lunarlight-secret';

import { quoted } from './write.ts';

/** What a {@link NewValue} holds, by its kind. */
type Held =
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
     * an object's members in the order given, and strings as {@link quoted} writes them. A number
     * and a raw value are written as they are given, unread.
     *
     * The values are walked with a list of their own, and not by a call for each, so that an array
     * nested as deep as memory holds is written, as the crate writes it, and no depth reaches the
     * stack.
     */
    compact(): string {
        let written = '';
        // What is still to be written, its next part last: a value, or text written as it is.
        const left: (NewValue | string)[] = [this];
        for (let next = left.pop(); next !== undefined; next = left.pop()) {
            if (typeof next === 'string') {
                written += next;
            } else {
                for (const part of next.#parts().reverse()) {
                    left.push(part);
                }
            }
        }
        return written;
    }

    /** What it is written as, in order: text, and the values it holds, each still to be written. */
    #parts(): (NewValue | string)[] {
        const held = this.#held;
        switch (held.kind) {
            case 'null':
                return ['null'];
            case 'bool':
                return [String(held.value)];
            case 'string':
                return [quoted(held.text)];
            case 'number':
            case 'raw':
                return [held.text];
            case 'array':
                return listed(
                    '[',
                    held.items.map((item) => [item]),
                    ']',
                );
            case 'object':
                return listed(
                    '{',
                    held.members.map(([key, value]) => [`${quoted(key)}:`, value]),
                    '}',
                );
        }
    }

    /** Its kind alone. */
    toJSON(): { readonly kind: string } {
        return { kind: this.#held.kind };
    }
}

inspectedAs(NewValue, 'NewValue', (one) => one.toJSON());

/** `entries` between `open` and `close`, with a comma between each two. */
function listed(
    open: string,
    entries: (NewValue | string)[][],
    close: string,
): (NewValue | string)[] {
    return [open, ...entries.flatMap((entry, at) => (at > 0 ? [',', ...entry] : entry)), close];
}
