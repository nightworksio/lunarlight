// Why a glob is refused, or why a path does not stay below its root, by the name each kind has in
// every language, and the words the Rust crate says it in.

/** Why a glob is refused, or why a path does not stay below its root. */
export type Kind = 'too_long' | 'absolute' | 'parent' | 'backslash' | 'unclosed' | 'backward';

/** What each kind but `too_long` says, in the order the Rust crate declares them. */
const WORDS: Readonly<Record<Exclude<Kind, 'too_long'>, string>> = {
    absolute: 'it starts at the root of a file system, not below it',
    parent: 'a segment of it is `..`, which climbs out of its root',
    backslash: 'it holds a `\\`, which one file system reads as a separator and another does not',
    unclosed: 'a class of it opens with `[` and never closes',
    backward: 'a range of a class of it ends below where it starts, and holds nothing',
};

/**
 * Why a glob is refused, or why a path does not stay below its root. It holds a number at most and
 * nothing of the text, so it may be printed anywhere.
 */
export class GlobError extends Error {
    override readonly name = 'GlobError';
    /** The kind, the same in every language: what a caller matches on, and a vector expects. */
    readonly kind: Kind;
    /** Of a glob that is `too_long`, how long it is in bytes of UTF-8; otherwise `undefined`. */
    readonly length: number | undefined;
    /** Of a glob that is `too_long`, the most bytes that are read; otherwise `undefined`. */
    readonly most: number | undefined;

    /** @internal */
    constructor(kind: Exclude<Kind, 'too_long'>);
    /** @internal */
    constructor(kind: 'too_long', length: number, most: number);
    constructor(kind: Kind, length?: number, most?: number) {
        super(
            kind === 'too_long'
                ? `the glob is ${String(length)} bytes long, and at most ${String(most)} are read`
                : WORDS[kind],
        );
        this.kind = kind;
        this.length = length;
        this.most = most;
    }
}
