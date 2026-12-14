// Why a glob is refused, why a path does not stay below its root, or why a glob cannot write a path
// back, by the name each kind has in every language, and the words the Rust crate says it in.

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
    | 'unfilled'
    | 'slash'
    | 'slot_too_long'
    | 'untaken';

/** The kinds said with a length and a bound. */
type Measured = 'too_long' | 'slot_too_long';

/** What each kind not said with a length says, in the order the Rust crate declares them. */
const WORDS: Readonly<Record<Exclude<Kind, Measured>, string>> = {
    absolute: 'it starts at the root of a file system, not below it',
    parent: 'a segment of it is `..`, which climbs out of its root',
    backslash: 'it holds a `\\`, which one file system reads as a separator and another does not',
    unclosed: 'a class of it opens with `[` and never closes',
    backward: 'a range of a class of it ends below where it starts, and holds nothing',
    unfilled: 'a `?` or a class of the glob has no text to be written back with',
    slash: 'a text given a wildcard within a segment holds a `/`',
    untaken: 'a text given a wildcard of the glob is not one it takes',
};

/** What a kind said with a length says, of `length` and `most`, each written as a number. */
function measured(kind: Measured, length: string, most: string): string {
    return kind === 'too_long'
        ? `the glob is ${length} bytes long, and at most ${most} are read`
        : `a text given a slot is ${length} bytes long, and a slot takes at most ${most}`;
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

    /** @internal */
    constructor(kind: Exclude<Kind, Measured>);
    /** @internal */
    constructor(kind: Measured, length: number, most: number);
    constructor(kind: Kind, length?: number, most?: number) {
        super(
            kind === 'too_long' || kind === 'slot_too_long'
                ? measured(kind, String(length), String(most))
                : WORDS[kind],
        );
        this.kind = kind;
        this.length = length;
        this.most = most;
    }
}
