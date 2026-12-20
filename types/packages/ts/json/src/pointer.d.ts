import { RefusedAt } from '../../bytes/src/index.ts';
import type { Document, Node } from './document.ts';
import { Limits } from './parse.ts';
/** What makes a text no JSON Pointer, by its name in every language. */
export type PointerKind = 'too_long' | 'too_deep' | 'rooted' | 'escape';
/** Why a text is no JSON Pointer, and where: never the text, as a key may be a credential. */
export declare class PointerError extends RefusedAt<PointerKind> {
    readonly name = "PointerError";
    /** @internal */
    constructor(kind: PointerKind, at: number);
}
/**
 * A JSON Pointer: the tokens on the way to a value, held as they read once their escapes are
 * undone. The empty pointer names the whole document.
 */
export declare class Pointer {
    #private;
    private constructor();
    /** The pointer to the whole document. */
    static root(): Pointer;
    /**
     * `text` read as a pointer, within `limits`: a {@link PointerError} where it is longer or deeper
     * than they take, does not start with `/`, or holds a `~` followed by neither `0` nor `1`.
     */
    static parse(text: string, limits?: Limits): Pointer;
    /** The pointer one token deeper: `token` is a key or an index, as it reads. */
    child(token: string): Pointer;
    /** The tokens, from the outermost, as they read. */
    tokens(): readonly string[];
    /** Whether it names the whole document. */
    isRoot(): boolean;
    /** The pointer as RFC 6901 writes it, each token escaped. */
    toString(): string;
    /** How many tokens it has, and not what they say. */
    toJSON(): {
        readonly tokens: number;
    };
}
/**
 * The value `pointer` names in `document`, where there is one: each token a key of an object, the
 * last member with it, or an index of an array, `0` or digits that do not start with `0`. Nothing
 * where a token names nothing, `-` among them.
 */
export declare function pointed(document: Document, pointer: Pointer): Node | undefined;
/** The pointer that names `node`, from the root of its document, as its path names it. */
export declare function pointerOf(node: Node): Pointer;
