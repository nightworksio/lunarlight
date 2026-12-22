/** Why a key could not be read, by its name in every language. */
export type Reason = 'armour' | 'encoding' | 'json' | 'unsupported' | 'invalid' | 'too_large';
/**
 * A key that could not be read: why, and the name of the secret it was read from, where it has
 * one. It never quotes the key. A key that cannot be read is a value that is wrong, so it is a
 * `TypeError`.
 */
export declare class KeyError extends TypeError {
    readonly name = "KeyError";
    /** Why the key could not be read. */
    readonly kind: Reason;
    /** The name of the secret the key was read from, where it has one. */
    readonly secretName: string | undefined;
    constructor(kind: Reason, secretName?: string);
    /** The same error, naming the secret the key was read from. */
    named(secretName: string | undefined): KeyError;
}
/** Runs `read`, naming any key it refuses after the secret `name`. */
export declare function naming<T>(name: string | undefined, read: () => T): T;
