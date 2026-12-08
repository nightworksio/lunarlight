// Why a key could not be read.

/** Why a key could not be read, by its name in every language. */
export type Reason = 'armour' | 'encoding' | 'json' | 'unsupported' | 'invalid' | 'too_large';

/** What each reason means, as the end of a sentence. */
const SAYS: Readonly<Record<Reason, string>> = {
    armour: 'it is not one PEM block of a key, with nothing around it but whitespace',
    encoding: 'its bytes are not written as the structure of a key is',
    json: 'it is not a JWK of a key type with every member that type needs',
    unsupported: 'it is of an algorithm, a curve or a type that is not read here',
    invalid: 'a value in it has a length or a size that no key of its type has',
    too_large: 'it is larger than a key is read',
};

/**
 * A key that could not be read: why, and the name of the secret it was read from, where it has
 * one. It never quotes the key. A key that cannot be read is a value that is wrong, so it is a
 * `TypeError`.
 */
export class KeyError extends TypeError {
    override readonly name = 'KeyError';
    /** Why the key could not be read. */
    readonly kind: Reason;
    /** The name of the secret the key was read from, where it has one. */
    readonly secretName: string | undefined;

    constructor(kind: Reason, secretName?: string) {
        super(`${theKey(secretName)} cannot be read: ${SAYS[kind]}`);
        this.kind = kind;
        this.secretName = secretName;
    }

    /** The same error, naming the secret the key was read from. */
    named(secretName: string | undefined): KeyError {
        return new KeyError(this.kind, secretName);
    }
}

/** Runs `read`, naming any key it refuses after the secret `name`. */
export function naming<T>(name: string | undefined, read: () => T): T {
    try {
        return read();
    } catch (error) {
        throw error instanceof KeyError ? error.named(name) : error;
    }
}

/** The key as a message names it: by the secret it was read from, where that has a name. */
function theKey(secretName: string | undefined): string {
    return secretName === undefined ? 'the key' : `the key ${secretName}`;
}
