import { type Code, type Explain, Problem } from '../../problem/src/index.ts';
/**
 * What went wrong, by the name it has in every language. The first eight are refusals of a
 * presented token, in the order `Keys.read` asks; the rest are the caller's own input and the
 * host's means.
 */
export type Kind = 'malformed' | 'unknown_version' | 'unknown_key' | 'bad_signature' | 'wrong_purpose' | 'not_yet_valid' | 'expired' | 'already_used' | 'bad_key_id' | 'weak_key' | 'wrong_key' | 'bad_purpose' | 'bad_lasts' | 'bad_subject' | 'bad_time' | 'bad_hash' | 'bad_digits' | 'bad_code' | 'bad_kept' | 'bad_secret' | 'bad_step' | 'crypto' | 'unrandom';
/** Every kind, in the order Rust declares them. */
export declare const KINDS: readonly Kind[];
/** What `kind` means, as a sentence without its full stop. */
export declare function says(kind: Kind): string;
/**
 * Whether `kind` refuses a presented token, which its holder is told of, rather than the caller's
 * own input or a means of the host that failed, which is the application's to fix.
 */
export declare function refused(kind: Kind): boolean;
/**
 * Why a token is refused, or could not be made. It never holds the token, nor says which part of
 * a forged one was wrong beyond its kind.
 */
export declare class TokenError extends Error implements Explain {
    readonly name = "TokenError";
    /** What went wrong, the same in every language. */
    readonly kind: Kind;
    /** @internal */
    constructor(kind: Kind, cause?: string);
    explain(code: Code): Problem;
}
