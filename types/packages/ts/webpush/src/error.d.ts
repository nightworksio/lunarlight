import { type CryptoError, type KeyError } from '../../crypto/src/index.ts';
import { type Code, type Explain, Problem } from '../../problem/src/index.ts';
/** What went wrong, by the name it has in every language. */
export type Kind = 'endpoint' | 'subscription' | 'keys' | 'topic' | 'ttl' | 'too_long' | 'lifetime' | 'sealing' | 'signing';
/** Every kind, in the order Rust declares them. */
export declare const KINDS: readonly Kind[];
/** What `kind` means, as the crate says it. */
export declare function says(kind: Kind): string;
/**
 * Why a push request was not written: what was wrong, and the refusal of a key or of the
 * implementation of the ports beneath it where that is why. Nothing was sent to the push service.
 *
 * It never holds what was refused: an endpoint and a subscription's keys are a capability to push
 * to one person's browser, so it names what kind of thing was wrong, as the Rust crate's does.
 */
export declare class WebPushError extends Error implements Explain {
    readonly name = "WebPushError";
    /** What went wrong, the same in every language. */
    readonly kind: Kind;
    /** The refusal of a browser's key, where that is why. */
    readonly key: KeyError | undefined;
    /** The refusal of the implementation of the ports, where that is why. */
    readonly crypto: CryptoError | undefined;
    /** @internal */
    constructor(kind: Kind, refusal?: {
        readonly key?: KeyError;
        readonly crypto?: CryptoError;
    });
    explain(code: Code): Problem;
}
