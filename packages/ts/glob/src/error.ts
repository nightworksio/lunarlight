// Why a glob is refused, why a path does not stay below its root, or why a glob cannot write a path
// back, by the name each kind has in every language, and the words the Rust crate says it in.

import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/**
 * Why a glob is refused, why a path does not stay below its root, or why a glob cannot write a path
 * back from what its wildcards took ({@link Glob.fill}).
 */
export type Kind =
    | 'too_long'
    | 'absolute'
    | 'parent'
    | 'backslash'
    | 'unclosed'
    | 'backward'
    | 'unknown_form'
    | 'unfilled'
    | 'slash'
    | 'slot_too_long'
    | 'untaken';

/** The kinds said with a length and a bound. */
type Measured = 'too_long' | 'slot_too_long';

/**
 * What each kind says, in the order the Rust crate declares them, of the numbers it is said with: a
 * length and the most taken, or where a slot is.
 */
const SAID: Readonly<Record<Kind, (first: number, most: number) => Message>> = {
    too_long: messages.kindTooLong,
    absolute: messages.kindAbsolute,
    parent: messages.kindParent,
    backslash: messages.kindBackslash,
    unclosed: messages.kindUnclosed,
    backward: messages.kindBackward,
    unknown_form: messages.kindUnknownForm,
    unfilled: messages.kindUnfilled,
    slash: messages.kindSlash,
    slot_too_long: messages.kindSlotTooLong,
    untaken: messages.kindUntaken,
};

/**
 * Why a glob is refused, why a path does not stay below its root, or why a glob cannot write a path
 * back. It holds a number at most and nothing of the text, so it may be printed anywhere.
 */
export class GlobError extends Error implements Says {
    override readonly name = 'GlobError';
    /** The kind, the same in every language: what a caller matches on, and a vector expects. */
    readonly kind: Kind;
    /**
     * Of a glob that is `too_long`, or a slot's text that is `slot_too_long`, how long it is in
     * bytes of UTF-8; otherwise `undefined`.
     */
    readonly length: number | undefined;
    /** Of `too_long` and `slot_too_long`, the most bytes taken; otherwise `undefined`. */
    readonly most: number | undefined;
    /** Of `unknown_form`, where the slot's `{` is in the glob, in bytes; otherwise `undefined`. */
    readonly at: number | undefined;
    /** What it says, in no language. */
    readonly said: Said;

    /** @internal */
    constructor(kind: Exclude<Kind, Measured | 'unknown_form'>);
    /** @internal */
    constructor(kind: 'unknown_form', at: number);
    /** @internal */
    constructor(kind: Measured, length: number, most: number);
    constructor(kind: Kind, first?: number, most?: number) {
        const message = SAID[kind](first ?? 0, most ?? 0);
        super(message.english);
        this.said = message.said;
        this.kind = kind;
        this.length = kind === 'unknown_form' ? undefined : first;
        this.most = most;
        this.at = kind === 'unknown_form' ? first : undefined;
    }
}
