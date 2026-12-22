/**
 * One change: the bytes `range` of the text, counted in its UTF-8 from 0 and up to but not
 * including the end, replaced by `text`. What Node's inspector and its JSON show is the range and
 * how many bytes replace it, never the text: it may be a credential on its way into a file.
 */
export declare class Replacement {
    readonly range: readonly [number, number];
    readonly text: string;
    /** @internal */
    constructor(range: readonly [number, number], text: string);
    /** Its range, and how many bytes replace it. */
    toJSON(): {
        readonly range: readonly [number, number];
        readonly bytes: number;
    };
}
/**
 * Changes to a text, kept in the order of the bytes they replace, as an editor's buffer or a file
 * written once takes them. Each edit of a document is planned as these, so a caller that keeps its
 * own positions replays them, and {@link apply} makes them.
 */
export declare class Edits {
    #private;
    /**
     * Replaces the bytes from `start` up to `end` with `text`. Two replacements of the same range,
     * or two insertions at one byte, are made in the order they are given.
     */
    replace(start: number, end: number, text: string): void;
    /** Adds every replacement of `other`, each where its range belongs. */
    extend(other: Edits): void;
    /** Each replacement, in the order of the bytes it replaces. */
    replacements(): readonly Replacement[];
    /** Whether there is no change. */
    isEmpty(): boolean;
    /** How many bytes a text of `length` is once the replacements are made. */
    lengthAfter(length: number): number;
    /**
     * `text` with every replacement made.
     *
     * @throws {JsonError} `range` where a replacement is not within the text, does not start and
     * end where a character does, or overlaps the one before it
     */
    apply(text: string): string;
    /**
     * The bytes `bytes` with every replacement made, as {@link apply} makes them.
     *
     * @internal
     */
    applied(bytes: Uint8Array): Uint8Array;
    /** How many replacements there are, and not what they put in. */
    toJSON(): {
        readonly replacements: readonly Replacement[];
    };
}
