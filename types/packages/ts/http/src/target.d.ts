import { RefusedAt } from '../../bytes/src/index.ts';
/** Which rule of the normal form a target breaks, by its name in every language. */
export type TargetKind = 'too_long' | 'not_origin' | 'segment' | 'character' | 'escape' | 'control' | 'needless_escape' | 'text' | 'trimmed' | 'encoded_name';
/** Why a target is not in the normal form, and where: never the target, as a query may carry a token. */
export declare class TargetError extends RefusedAt<TargetKind> {
    readonly name = "TargetError";
    /** @internal */
    constructor(kind: TargetKind, at: number);
}
/** A request's target, held to the normal form, as its bytes arrived. */
export declare class Target {
    #private;
    /** The most bytes of a target read where the caller sets no other bound, as RFC 9112 asks. */
    static readonly MOST_BYTES = 8000;
    private constructor();
    /**
     * `raw` read as a request's target, within `most` bytes: a {@link TargetError} naming the first
     * rule of the normal form it breaks, in the order {@link TargetKind} lists them, and the first
     * byte that breaks it. Every byte before that byte is ASCII, so its place is its byte.
     */
    static read(raw: string, most?: number): Target;
    /** The target, as its bytes arrived. */
    asStr(): string;
    /** The path, everything before the first `?`, as it arrived. */
    path(): string;
    /** The query, everything after the first `?`, as it arrived; nothing where there is no `?`. */
    query(): string | undefined;
    /** Each segment of the path after its leading `/`, decoded once: a `%2F` stays inside its segment. */
    segments(): string[];
    /**
     * The query's parameters in the order they came, each its name and its value where it carries
     * an `=`, as they arrived; an empty one is left out.
     */
    pairs(): (readonly [string, string | undefined])[];
}
