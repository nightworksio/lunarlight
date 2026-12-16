// Why a glob is refused, why a path does not stay below its root, or why a glob cannot write a path
// back, by the name each kind has in every language, and the words the Rust crate says it in.

import { numbered } from '@nightworksio/lunarlight-bytes';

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

/** What each kind not said with a number says, in the order the Rust crate declares them. */
const WORDS: Readonly<Record<Exclude<Kind, Measured | 'unknown_form'>, string>> = {
    absolute: 'it starts at the root of a file system, not below it',
    parent: 'a segment of it is `..`, which climbs out of its root',
    backslash: 'it holds a `\\`, which one file system reads as a separator and another does not',
    unclosed: 'a class of it opens with `[` and never closes',
    backward: 'a range of a class of it ends below where it starts, and holds nothing',
    unfilled: 'a `?`, a class or a word of the glob has no text to be written back with',
    slash: 'a text given a wildcard within a segment holds a `/`',
    untaken: 'a text given a wildcard of the glob is not one it takes',
};

/**
 * What a kind said with a length says, of `length` and `most`, each with the words that agree with
 * it: `1 byte`, `2 bytes`, and `at most 1 is read`.
 */
function measured(kind: Measured, length: number, most: number): string {
    const are = most === 1 ? 'is' : 'are';
    return kind === 'too_long'
        ? `the glob is ${numbered(length, 'byte', 'bytes')} long, and at most ${String(most)} ${are} read`
        : `a text given a slot is ${numbered(length, 'byte', 'bytes')} long, and a slot takes at most ${String(most)}`;
}

/**
 * Why a glob is refused, why a path does not stay below its root, or why a glob cannot write a path
 * back. It holds a number at most and nothing of the text, so it may be printed anywhere.
 */
export class GlobError extends Error {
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

    /** @internal */
    constructor(kind: Exclude<Kind, Measured | 'unknown_form'>);
    /** @internal */
    constructor(kind: 'unknown_form', at: number);
    /** @internal */
    constructor(kind: Measured, length: number, most: number);
    constructor(kind: Kind, first?: number, most?: number) {
        let said: string;
        if (kind === 'too_long' || kind === 'slot_too_long') {
            said = measured(kind, Number(first), Number(most));
        } else if (kind === 'unknown_form') {
            const at = String(first);
            said = `a slot of it at byte ${at} is written with a form other than \`word\``;
        } else {
            said = WORDS[kind];
        }
        super(said);
        this.kind = kind;
        this.length = kind === 'unknown_form' ? undefined : first;
        this.most = most;
        this.at = kind === 'unknown_form' ? first : undefined;
    }
}
