import { type Code, type Explain, Problem } from '../../problem/src/index.ts';
/**
 * What went wrong, by the name it has in every language. The first two refuse a request, which its
 * sender is told of; the rest are the caller's own input and the host's source of random bytes.
 */
export type Kind = 'cross_origin' | 'form_token' | 'bad_key' | 'bad_origin' | 'unrandom';
/** Every kind, in the order Rust declares them. */
export declare const KINDS: readonly Kind[];
/** What `kind` means, as a sentence without its full stop. */
export declare function says(kind: Kind): string;
/**
 * Whether `kind` refuses a request, which its sender is told of, rather than the caller's own input
 * or a means of the host that failed, which is the application's to fix.
 */
export declare function refused(kind: Kind): boolean;
/** Why a session's id is not drawn, its key not read, or a request refused. */
export declare class SessionError extends Error implements Explain {
    readonly name = "SessionError";
    /** What went wrong, the same in every language. */
    readonly kind: Kind;
    /** @internal */
    constructor(kind: Kind, cause?: string);
    explain(code: Code): Problem;
}
