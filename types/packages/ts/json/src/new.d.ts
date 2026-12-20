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
export type Held = {
    readonly kind: 'null';
} | {
    readonly kind: 'bool';
    readonly value: boolean;
} | {
    readonly kind: 'number' | 'string' | 'raw';
    readonly text: string;
} | {
    readonly kind: 'array';
    readonly items: readonly NewValue[];
} | {
    readonly kind: 'object';
    readonly members: readonly (readonly [string, NewValue])[];
};
/**
 * A value a caller writes as JSON: `null`, a bool, a number spelled as it is to be written, a
 * string, an array, an object whose members keep their order and a key given twice, or a value
 * written as JSON already. Its JSON and what Node's inspector prints show its kind alone: it may be
 * a credential on its way into a file.
 */
export declare class NewValue {
    #private;
    private constructor();
    /**
     * What `value` holds, for an edit that writes it in a document's own style.
     *
     * @internal
     */
    static held(value: NewValue): Held;
    /** `null`. */
    static null(): NewValue;
    /** `true` or `false`. */
    static bool(value: boolean): NewValue;
    /** A number, as it is to be written: `-0`, `12`, `1.50`, `6.02e23`. */
    static number(written: string): NewValue;
    /** A string, as it reads. */
    static string(text: string): NewValue;
    /** An array of these. */
    static array(items: readonly NewValue[]): NewValue;
    /** An array of the strings `texts`, in their order, as the Rust crate's `New::strings` is. */
    static strings(texts: readonly string[]): NewValue;
    /** An object of these, its members in this order; a key given twice is written twice. */
    static object(members: readonly (readonly [string, NewValue])[]): NewValue;
    /** A value written as JSON already, put in as it is. */
    static raw(text: string): NewValue;
    /**
     * The value written as compact JSON, as `JSON.stringify` writes it: on one line with no space,
     * an object's members in the order given, and strings as `quoted` writes them. A number
     * and a raw value are written as they are given, unread.
     *
     * The values are walked with a list of their own, and not by a call for each, so that an array
     * nested as deep as memory holds is written, as the crate writes it, and no depth reaches the
     * stack.
     */
    compact(): string;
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
    indented(indent?: Indent, lineEnd?: LineEnd): string;
    /** Its kind alone. */
    toJSON(): {
        readonly kind: string;
    };
}
